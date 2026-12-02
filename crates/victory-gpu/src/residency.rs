//! Host-memory admission for speculative texture work and reusable upload storage.
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

const MIB: u64 = 1 << 20;
const GIB: u64 = 1 << 30;
static PRESSURED: AtomicBool = AtomicBool::new(false);
static HEADROOM: AtomicU64 = AtomicU64::new(u64::MAX);

fn memory_status() -> Option<MEMORYSTATUSEX> {
    // SAFETY: the API initializes the fields of a correctly sized structure.
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then_some(status)
}

// The texture sweep may run for seconds inside a single submitted frame.
static NEXT_COMMIT_SAMPLE: AtomicU64 = AtomicU64::new(0);
static AVAILABLE_COMMIT: AtomicU64 = AtomicU64::new(u64::MAX);
static RETRY_UPLOAD_AT: AtomicU64 = AtomicU64::new(0);

pub(crate) fn allocation_error(error: &windows::core::Error) {
    if error.code() == windows::Win32::Foundation::E_OUTOFMEMORY {
        RETRY_UPLOAD_AT.fetch_max(crate::host::coarse_ms().saturating_add(500), Ordering::Relaxed);
    }
}

thread_local! {
    static STAGING_DEFERRED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(crate) fn note_staging_deferred() {
    STAGING_DEFERRED.set(true);
}

pub(crate) fn take_staging_deferred() -> bool {
    STAGING_DEFERRED.replace(false)
}

pub(crate) fn upload_refused() -> bool {
    crate::host::coarse_ms() < RETRY_UPLOAD_AT.load(Ordering::Relaxed)
}

fn sample_commit(now: u64) -> u64 {
    let next = NEXT_COMMIT_SAMPLE.load(Ordering::Relaxed);
    if now >= next
        && NEXT_COMMIT_SAMPLE
            .compare_exchange(next, now.saturating_add(32), Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
        && let Some(status) = memory_status()
    {
        AVAILABLE_COMMIT.store(status.ullAvailPageFile, Ordering::Relaxed);
    }
    AVAILABLE_COMMIT.load(Ordering::Relaxed)
}

fn has_upload_reserve(commit: u64, bake: bool) -> bool {
    // Keep a protective floor against Rust/game OOM aborts without starving
    // bindless world textures or one-shot ped decoration bakes when steady-state
    // commit headroom sits in the 1-4 GiB range on 32 GiB hosts.
    commit >= if bake { 256 * MIB } else { 512 * MIB }
}

fn has_growth_reserve(commit: u64, bake: bool) -> bool {
    // Growing a fresh 64 MiB upload block for speculative bindless prefetch
    // requires more headroom than reusing slices already committed inside the
    // staging pool.
    commit >= if bake { 256 * MIB } else { 1024 * MIB }
}

/// Leave commit for game allocations and submissions already in flight while
/// still letting bindless textures and one-shot material bakes upload.
pub(crate) fn admit_texture_pass(bake: bool) -> bool {
    let now = crate::host::coarse_ms();
    if now < RETRY_UPLOAD_AT.load(Ordering::Relaxed) {
        return false;
    }
    has_upload_reserve(sample_commit(now), bake)
}

/// Whether the staging allocator may commit a brand-new OS upload buffer
/// (reusing existing free ranges in already-committed pool blocks stays open
/// whenever `admit_texture_pass` is true).
pub(crate) fn allow_staging_growth(bake: bool) -> bool {
    let now = crate::host::coarse_ms();
    if now < RETRY_UPLOAD_AT.load(Ordering::Relaxed) {
        return false;
    }
    has_growth_reserve(sample_commit(now), bake)
}

pub(crate) fn limited_host_ram() -> bool {
    static LIMITED: OnceLock<bool> = OnceLock::new();
    *LIMITED.get_or_init(|| memory_status().is_some_and(|s| s.ullTotalPhys <= 32 * GIB))
}

fn next_pressure(was: bool, physical: u64, commit: u64) -> bool {
    if was {
        physical < 5 * GIB || commit < 6 * GIB
    } else {
        physical <= 3 * GIB || commit <= 4 * GIB
    }
}

/// Called by the once-per-second submission sweep. A failed sample keeps the last good state.
pub(crate) fn refresh() {
    let Some(status) = memory_status() else { return };
    let (physical, commit) = (status.ullAvailPhys, status.ullAvailPageFile);
    HEADROOM.store(physical.min(commit), Ordering::Relaxed);
    trim::look(physical, status.ullTotalPhys);
    let was = pressured();
    let pressure = next_pressure(was, physical, commit);
    if pressure != was {
        PRESSURED.store(pressure, Ordering::Relaxed);
        if pressure {
            tracing::warn!(
                pid = std::process::id(),
                frame = crate::frame::current(),
                physical_free_mib = physical >> 20,
                available_commit_mib = commit >> 20,
                buffer_mirror_span_mib = crate::shadow::live_span_bytes() >> 20,
                texture_staging_mib = crate::texture::live_staging_bytes() >> 20,
                spare_scratch_mib = crate::host::ALIVE[4].load(Ordering::Relaxed) >> 20,
                game_filled_gpu_texture_mib = crate::resource::KINDS[1].load(Ordering::Relaxed) >> 20,
                "host memory pressure: limiting texture prefetch and idle upload storage"
            );
        } else {
            tracing::info!(physical_free_mib = physical >> 20, available_commit_mib = commit >> 20, "host memory pressure cleared");
        }
    }
}

/// v16: the process's memory it does not touch is handed back to Windows
/// (`VICTORY_TRIM=1`; off unless asked for here). From KyleS98/VIctory-Neo's
/// `residency.rs` (`trim`), shortened.
///
/// When the PC runs short: below `VICTORY_TRIM_MB` MB free (unless given: a
/// tenth of the PC's memory, 3 GiB at least and 8 at most), and for the
/// process's size: over `VICTORY_TRIM_SET_MB` MB in the working set (unless
/// given: two fifths of the PC's memory, 6 GiB at least and 20 at most; `0`:
/// not for its size). What is taken stays valid: a page touched again comes
/// back, without the disk while it is still in memory. Done again no sooner
/// than 30 s later, and 2 minutes later when the last one gave back less than
/// 512 MB or was for the size only.
///
/// Not while the display driver makes pipelines (Neo's finding: emptied in
/// that time, the driver's mapped cache files made the game stand still):
/// only after 10 s without a pipeline waiting when the PC is short (at once
/// below a third of the line), and after 60 s for the size.
mod trim {
    use super::{GIB, MIB};
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

    static BUSY: AtomicBool = AtomicBool::new(false);
    /// When the last one ended (coarse ms; 0: none yet), and what it gave back, bytes.
    static LAST: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
    /// Since when no pipeline has waited to be made (coarse ms; 0: one waits).
    static QUIET_SINCE: AtomicU64 = AtomicU64::new(0);

    /// The two lines on a PC of `total` bytes: free memory under which, and
    /// the process's size over which. `None`: switched off.
    fn asked(total: u64) -> Option<(u64, Option<u64>)> {
        static ASKED: OnceLock<(bool, Option<u64>, Option<u64>)> = OnceLock::new();
        let (on, mb, set) = *ASKED.get_or_init(|| {
            let number = |name: &str| std::env::var(name).ok().and_then(|v| v.trim().parse::<u64>().ok());
            let on = std::env::var_os("VICTORY_TRIM").is_some_and(|v| v == "1");
            let asked = (on, number("VICTORY_TRIM_MB"), number("VICTORY_TRIM_SET_MB"));
            tracing::info!(on, free_line_mb = ?asked.1, size_line_mb = ?asked.2, "handing untouched memory back to Windows (VICTORY_TRIM)");
            asked
        });
        if !on || total == 0 {
            return None;
        }
        let short = mb.map_or((total / 10).clamp(3 * GIB, 8 * GIB), |mb| mb * MIB);
        let size = match set {
            Some(0) => None,
            Some(mb) => Some(mb * MIB),
            None => Some((total / 5 * 2).clamp(6 * GIB, 20 * GIB)),
        };
        Some((short, size))
    }

    fn working_set() -> u64 {
        use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        // SAFETY: plain data, zeroed, then sized.
        let mut c: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
        c.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        // SAFETY: our own process and a sized structure.
        unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
        c.WorkingSetSize as u64
    }

    /// Asked once a second with the PC's free and whole memory.
    pub(super) fn look(physical: u64, total: u64) {
        let Some((line, set)) = asked(total) else { return };
        let now = crate::host::coarse_ms().max(1);
        let quiet = if crate::pipeline::making() > 0 {
            QUIET_SINCE.store(0, Ordering::Relaxed);
            0
        } else {
            let since = QUIET_SINCE.load(Ordering::Relaxed);
            if since == 0 {
                QUIET_SINCE.store(now, Ordering::Relaxed);
                0
            } else {
                now.saturating_sub(since)
            }
        };
        let short = physical < line && (quiet >= 10_000 || physical < line / 3);
        let large = !short && quiet >= 60_000 && set.is_some_and(|set| working_set() >= set);
        if !short && !large {
            return;
        }
        let last = LAST[0].load(Ordering::Relaxed);
        let rest = if LAST[1].load(Ordering::Relaxed) < 512 * MIB || !short { 120_000 } else { 30_000 };
        if (last != 0 && now.saturating_sub(last) < rest) || BUSY.swap(true, Ordering::Relaxed) {
            return;
        }
        let spawned = std::thread::Builder::new().name("victory-trim".into()).spawn(move || {
            use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
            use windows_sys::Win32::System::Threading::GetCurrentProcess;
            let (before, began) = (working_set(), std::time::Instant::now());
            // SAFETY: our own process; the call takes pages out of its working
            // set and changes nothing they hold.
            let ok = unsafe { K32EmptyWorkingSet(GetCurrentProcess()) } != 0;
            let took_ms = began.elapsed().as_millis() as u64;
            let free = super::memory_status().map_or(physical, |s| s.ullAvailPhys);
            tracing::warn!(
                why = if short { "the PC ran short of memory" } else { "the process's size" },
                ok,
                took_ms,
                free_before_mb = physical / MIB,
                free_now_mb = free / MIB,
                working_set_before_mb = before / MIB,
                working_set_now_mb = working_set() / MIB,
                "untouched memory handed back to Windows (VICTORY_TRIM)"
            );
            LAST[1].store(free.saturating_sub(physical), Ordering::Relaxed);
            LAST[0].store(crate::host::coarse_ms().max(1), Ordering::Relaxed);
            BUSY.store(false, Ordering::Relaxed);
        });
        if spawned.is_err() {
            BUSY.store(false, Ordering::Relaxed);
        }
    }
}

pub(crate) fn headroom() -> Option<u64> {
    let bytes = HEADROOM.load(Ordering::Relaxed);
    (bytes != u64::MAX).then_some(bytes)
}

pub(crate) fn pressured() -> bool {
    PRESSURED.load(Ordering::Relaxed)
}

/// Ranges brought in by [`prefetch_cold`], their bytes, and the microseconds
/// it took.
static COLD: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// Brings `[at, at + len)` in from the page file in one go, if part of it is
/// not in memory, before a copy reads it (`VICTORY_PREFETCH_COLD=0`: not).
///
/// A texture that is on the card is read by no one, so on a PC short of
/// memory Windows takes its title memory away within seconds. The next
/// digest or upload then faulted it back a page at a time, each fault a read
/// of the page file on the thread that makes the frame: the same pass that
/// never needs over 250 ms per 5 s standing took 1.0 to 3.8 s per 5 s in
/// play on 16 GB (logs of 2026-11-29). Asked for together, the pages come in
/// large reads issued at once. Only while the PC is short of memory
/// ([`pressured`]), and only for copies of 64 KiB and more: eight pages
/// spread over the range are asked about first, and where all are in memory
/// nothing more is done.
pub(crate) fn prefetch_cold(at: usize, len: usize) {
    use windows_sys::Win32::System::Memory::{PrefetchVirtualMemory, WIN32_MEMORY_RANGE_ENTRY};
    use windows_sys::Win32::System::ProcessStatus::{K32QueryWorkingSetEx, PSAPI_WORKING_SET_EX_INFORMATION};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    const LEAST: usize = 64 << 10;
    const MOST: usize = 16 << 20;
    static ON: OnceLock<bool> = OnceLock::new();
    if len < LEAST || !pressured() || !*ON.get_or_init(|| std::env::var_os("VICTORY_PREFETCH_COLD").is_none_or(|v| v != "0")) {
        return;
    }
    let len = len.min(MOST);
    // SAFETY: plain data.
    let mut info: [PSAPI_WORKING_SET_EX_INFORMATION; 8] = unsafe { std::mem::zeroed() };
    for (i, entry) in info.iter_mut().enumerate() {
        entry.VirtualAddress = ((at + (len - 1) * i / 7) & !0xfff) as *mut _;
    }
    // SAFETY: eight entries of the size given; our own process.
    let asked = unsafe {
        K32QueryWorkingSetEx(GetCurrentProcess(), info.as_mut_ptr().cast(), std::mem::size_of_val(&info) as u32)
    } != 0;
    // Bit 0 of each answer: the page is in the working set.
    // SAFETY: plain data the query filled in.
    if !asked || info.iter().all(|e| unsafe { e.VirtualAttributes.Flags } & 1 != 0) {
        return;
    }
    let started = std::time::Instant::now();
    let range = WIN32_MEMORY_RANGE_ENTRY {
        VirtualAddress: (at & !0xfff) as *mut _,
        NumberOfBytes: (len + (at & 0xfff)).next_multiple_of(4096),
    };
    // SAFETY: advisory: a range that is not committed fails, and is read as
    // before by the copy that follows.
    unsafe { PrefetchVirtualMemory(GetCurrentProcess(), 1, &range, 0) };
    let n = COLD[0].fetch_add(1, Ordering::Relaxed) + 1;
    let bytes = COLD[1].fetch_add(len as u64, Ordering::Relaxed) + len as u64;
    let us = COLD[2].fetch_add(started.elapsed().as_micros() as u64, Ordering::Relaxed)
        + started.elapsed().as_micros() as u64;
    if n.is_power_of_two() {
        tracing::info!(
            ranges = n,
            mb = bytes >> 20,
            ms = us / 1000,
            "cold title memory brought in before it was read (VICTORY_PREFETCH_COLD=0: page by page, as before)"
        );
    }
}

/// True when OS commit headroom is critically low (< 1.5 GiB) or an allocation
/// just failed with `E_OUTOFMEMORY`, requiring emergency throttling.
pub(crate) fn critical_commit() -> bool {
    let now = crate::host::coarse_ms();
    now < RETRY_UPLOAD_AT.load(Ordering::Relaxed) || sample_commit(now) < 1536 * MIB
}

/// A soft per-frame admission limit. A single texture can cross it. The
/// queue retains unserved slots so they can be retried on later frames.
pub(crate) fn prefetch_limit(bytes: u64, pressure: bool, critical: bool, limited: bool, staging: u64) -> u64 {
    if critical {
        bytes.min(16 << 20)
    } else if pressure || (limited && staging >= GIB) {
        bytes.min(64 << 20)
    } else {
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bake_and_lookahead_leave_room_for_live_game_allocations() {
        for (commit, bake, lookahead, growth) in [
            (128 * MIB, false, false, false),
            (256 * MIB, true, false, false),
            (512 * MIB, true, true, false),
            (768 * MIB, true, true, false),
            (1024 * MIB, true, true, true),
        ] {
            assert_eq!(has_upload_reserve(commit, true), bake);
            assert_eq!(has_upload_reserve(commit, false), lookahead);
            assert_eq!(has_growth_reserve(commit, false), growth);
        }
    }

    #[test]
    fn either_constraint_enters_pressure_and_both_must_recover() {
        assert!(next_pressure(false, 12 * GIB, 4 * GIB));
        assert!(next_pressure(false, 3 * GIB, 16 * GIB));
        assert!(next_pressure(true, 4 * GIB, 7 * GIB));
        assert!(next_pressure(true, 6 * GIB, 5 * GIB));
        assert!(!next_pressure(true, 5 * GIB, 6 * GIB));
        assert!(!next_pressure(false, 4 * GIB, 5 * GIB));
    }

    #[test]
    fn prefetch_respects_existing_budgets_and_resumes_after_recovery() {
        assert_eq!(prefetch_limit(512 << 20, false, false, true, GIB), 64 << 20);
        assert_eq!(prefetch_limit(512 << 20, false, false, true, GIB - 1), 512 << 20);
        assert_eq!(prefetch_limit(512 << 20, false, false, false, 2 * GIB), 512 << 20);
        assert_eq!(prefetch_limit(0, true, true, false, 0), 0);
        assert_eq!(prefetch_limit(8 << 20, true, true, false, 0), 8 << 20);
        assert_eq!(prefetch_limit(512 << 20, true, false, false, 0), 64 << 20);
        assert_eq!(prefetch_limit(512 << 20, true, true, false, 0), 16 << 20);
        assert_eq!(prefetch_limit(192 << 20, false, false, false, 0), 192 << 20);
    }
}
