//! The title's hang watchdog, turned off (`VICTORY_NO_WATCHDOG=1`; off without it).
//!
//! What the title does (game_scarlett_master.exe 1.0.2.1, image offsets): a thread of its
//! own ticks once a second, and when the main loop has not advanced for about 30 ticks it
//! ends the process on purpose with a write to address 0. Two places do it: the handler it
//! calls (+0x23cf683, `mov dword ptr [0], imm32`) and, if the handler returns or is not
//! set, a fallback right after the call (+0x2215c35).
//!
//! Here a frame can take longer than that with nothing wrong: on a PC with 16 GB of RAM
//! and an RTX 3050 6 GB (2026-11-28) the first world frame took 20 to 80 s while Windows
//! paged (free memory under 200 MB, the title's threads waiting for pages with the CPU
//! idle), and the runs whose stall passed 30 s ended in an access violation at one of
//! those two offsets ("write 0x0: nothing mapped there").
//!
//! After Leonida's `leonida-loader/src/hooks.rs` (vitutu1/leonida-perf, from
//! ZigZagBoi1/ScarlettPort's `runtime/victory`, GPL-3.0-or-later). As `frame_rate.rs`
//! does, each site's bytes are compared before anything is written by their length and
//! BLAKE3 hash (no bytes of the title are kept here), and only in the build whose hash is
//! named; a site whose bytes differ is left alone and said so.

use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

/// The switch.
pub(crate) const ENV: &str = "VICTORY_NO_WATCHDOG";

/// First 16 hex digits of the BLAKE3 of the 1.0.2.1 executable.
const BUILD_1_0_2_1: &str = "b99f876b74d4a77f";

/// One place: where, the BLAKE3 of the bytes that must be there, and what is written.
struct Site {
    what: &'static str,
    rva: usize,
    expect: &'static str,
    new: &'static [u8],
}

const SITES: [Site; 2] = [
    Site {
        what: "the loop jumps over the handler's call and the fallback fault",
        rva: 0x2215c27,
        // (`mov rax, [rip + disp32]`, the handler's pointer)
        expect: "b5f8ff01057187f3c6a7dd43d05979388922a3f442a35c906c382129ddc485e5",
        // jmp +0x18 (the loop's own way on), then NOPs
        new: &[0xEB, 0x18, 0x90, 0x90, 0x90, 0x90, 0x90],
    },
    Site {
        what: "the handler's write to address 0 does nothing",
        rva: 0x23cf683,
        expect: "9be95627278fa882245737eb5e21c995db528e2c976daec6c622c6d6d0ad7705",
        // an eleven-byte NOP
        new: &[0x66, 0x66, 0x2E, 0x0F, 0x1F, 0x84, 0, 0, 0, 0, 0],
    },
];

/// Whether the switch is on (`1`).
pub(crate) fn asked() -> bool {
    std::env::var(ENV).is_ok_and(|v| v.trim() == "1")
}

/// Whether `now`, the bytes at a site, are the ones the site was written for.
fn matches(site: &Site, now: &[u8]) -> bool {
    now.len() == site.new.len() && blake3::hash(now).to_hex().as_str() == site.expect
}

/// Turns the watchdog off in the image at `base`, whose original BLAKE3 is `hash`.
/// Returns how many places were changed (2, or 0 for another build).
///
/// # Safety
/// `base` is the mapped image of the executable `hash` was taken of, at least
/// `image_size` bytes of it, and no title code runs yet.
pub(crate) unsafe fn disarm(base: usize, image_size: usize, hash: &blake3::Hash) -> usize {
    if !hash.to_hex().starts_with(BUILD_1_0_2_1) {
        return 0;
    }
    let mut applied = 0;
    for site in &SITES {
        if site.rva + site.new.len() > image_size {
            tracing::warn!(what = site.what, "watchdog: the place is past the image; left as it is");
            continue;
        }
        let at = (base + site.rva) as *mut u8;
        // SAFETY: inside the mapped image, by the check above and this function's contract.
        let now = unsafe { std::slice::from_raw_parts(at, site.new.len()) };
        if !matches(site, now) {
            tracing::warn!(what = site.what, "watchdog: the bytes are not the expected ones; left as it is");
            continue;
        }
        let mut old = 0;
        // SAFETY: the protection of those bytes only, put back below.
        if unsafe { VirtualProtect(at.cast(), site.new.len(), PAGE_EXECUTE_READWRITE, &mut old) } == 0 {
            tracing::warn!(what = site.what, "watchdog: the place could not be made writable; left as it is");
            continue;
        }
        // SAFETY: writable now, the bytes checked above, and no title code runs yet.
        unsafe {
            std::ptr::copy_nonoverlapping(site.new.as_ptr(), at, site.new.len());
            VirtualProtect(at.cast(), site.new.len(), old, &mut old);
            FlushInstructionCache(GetCurrentProcess(), at.cast(), site.new.len());
        }
        tracing::info!(what = site.what, "watchdog: changed");
        applied += 1;
    }
    applied
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_site_is_written_only_over_the_bytes_it_was_made_for() {
        for site in &SITES {
            // What is written is as long as what is checked, and is not it.
            assert!(!matches(site, site.new), "{}", site.what);
            assert!(!matches(site, &vec![0xCC; site.new.len()]), "{}", site.what);
            assert_eq!(site.expect.len(), 64);
        }
        // The jump lands 0x18 past its own two bytes, beyond the fallback's fault (+0x2215c35).
        assert_eq!(SITES[0].new[..2], [0xEB, 0x18]);
        assert!(SITES[0].rva + 2 + 0x18 > 0x2215c35);
    }

    #[test]
    fn another_build_is_left_alone() {
        let mut image = vec![0u8; 64];
        let hash = blake3::hash(b"not the title");
        // SAFETY: memory of ours; the hash names no build, so nothing is read or written.
        assert_eq!(unsafe { disarm(image.as_mut_ptr() as usize, image.len(), &hash) }, 0);
        assert!(image.iter().all(|b| *b == 0));
    }
}
