//! v19 (our tree): any field of the title's own settings set on request, and
//! the fields as the title has them written to the log.
//!
//! `CSettingsManager::ApplySettings` (`+0x22434a0`, build `1.0.2.1`) is given
//! the settings in `rcx` and hands about 35 of their fields to the renderer
//! (`[rsi+0x44]` .. `[rsi+0x210]`), some through functions that take the whole
//! structure. [`crate::engine`] and [`crate::engine_more`] replace single
//! loads in it; this replaces the function's first 8 bytes with a jump to a
//! few instructions of ours that write the fields asked for into the structure
//! and go on with the function, so every reader of a field sees the value,
//! the ones inside the functions called too.
//!
//! - `VICTORY_GAME_SETTINGS=d4=f0.1,68=0,ac=b0`: `offset=value` pairs, the
//!   offset in hex; a value is a 32-bit integer (`3`, `0x10`), a float with
//!   `f` before it (`f0.25`), or one byte with `b` before it (`b0`).
//! - `VICTORY_GAME_SETTINGS_DUMP=1`: the fields `0x40..0x218` as the title
//!   gave them, once, in the log (with the values asked for already in them).
//!
//! Off unless one of the two is set; the entry's bytes are compared first.

use crate::patch::{Patched, Site};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// `push rsi; push rdi; push rbp; push rbx; sub rsp, 38h`.
static ENTRY: Site = Site {
    at: 0x22434a0,
    what: "CSettingsManager::ApplySettings entry",
    bytes: &[0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x38],
};

/// The settings structure the title last applied (0: none yet).
static SEEN: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value {
    Word(u32),
    Byte(u8),
}

/// Parses `VICTORY_GAME_SETTINGS`.
pub fn parse(spec: &str) -> Result<Vec<(u32, Value)>, String> {
    let mut all = Vec::new();
    for pair in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (at, value) = pair.split_once('=').ok_or_else(|| format!("{pair}: expected offset=value"))?;
        let at = u32::from_str_radix(at.trim().trim_start_matches("0x"), 16).map_err(|_| format!("{pair}: the offset is not hex"))?;
        if at >= 0x2000 {
            return Err(format!("{pair}: the offset is past the settings"));
        }
        let value = value.trim();
        let value = if let Some(f) = value.strip_prefix('f') {
            Value::Word(f.parse::<f32>().map_err(|_| format!("{pair}: not a float"))?.to_bits())
        } else if let Some(b) = value.strip_prefix('b') {
            Value::Byte(b.parse().map_err(|_| format!("{pair}: not a byte"))?)
        } else if let Some(h) = value.strip_prefix("0x") {
            Value::Word(u32::from_str_radix(h, 16).map_err(|_| format!("{pair}: not hex"))?)
        } else {
            Value::Word(value.parse::<i64>().map_err(|_| format!("{pair}: not a number"))? as u32)
        };
        all.push((at, value));
    }
    Ok(all)
}

/// The instructions of ours, to stand at `at`: the fields written through
/// `rcx`, `rcx` noted in `slot`, the entry's 8 bytes, and a jump to `back`.
pub fn stub(fields: &[(u32, Value)], slot: usize, at: usize, back: usize) -> Vec<u8> {
    let mut code = Vec::new();
    for &(field, value) in fields {
        match value {
            Value::Word(v) => {
                code.extend_from_slice(&[0xc7, 0x81]); // mov dword ptr [rcx+field], v
                code.extend_from_slice(&field.to_le_bytes());
                code.extend_from_slice(&v.to_le_bytes());
            }
            Value::Byte(v) => {
                code.extend_from_slice(&[0xc6, 0x81]); // mov byte ptr [rcx+field], v
                code.extend_from_slice(&field.to_le_bytes());
                code.push(v);
            }
        }
    }
    code.push(0x50); // push rax
    code.extend_from_slice(&[0x48, 0xb8]); // mov rax, slot
    code.extend_from_slice(&(slot as u64).to_le_bytes());
    code.extend_from_slice(&[0x48, 0x89, 0x08]); // mov [rax], rcx
    code.push(0x58); // pop rax
    code.extend_from_slice(ENTRY.bytes);
    let from = at + code.len() + 5;
    code.push(0xe9); // jmp back
    code.extend_from_slice(&((back as i64 - from as i64) as i32).to_le_bytes());
    code
}

#[cfg(windows)]
unsafe fn room_near(entry: usize) -> Option<*mut u8> {
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};
    let mut at = (entry & !0xffff).saturating_sub(0x7000_0000).max(0x1_0000);
    let end = entry.saturating_add(0x7000_0000);
    while at < end {
        // SAFETY: an address hint only; Windows refuses what is taken.
        let got = unsafe { VirtualAlloc(at as *const _, 0x1000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) };
        if !got.is_null() {
            return Some(got.cast());
        }
        at += 0x10_0000;
    }
    None
}

#[cfg(windows)]
fn dump_when_seen() {
    let _ = std::thread::Builder::new().name("victory-game-settings".into()).spawn(|| {
        use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        for _ in 0..6000 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            let at = SEEN.load(Relaxed);
            if at == 0 {
                continue;
            }
            let mut bytes = [0u8; 0x218];
            let mut read = 0usize;
            // SAFETY: our own process; a read that fails is reported, not a fault.
            let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at as *const _, bytes.as_mut_ptr().cast(), bytes.len(), &mut read) };
            if ok == 0 || read < bytes.len() {
                tracing::warn!("the title's settings could not be read (VICTORY_GAME_SETTINGS_DUMP)");
                return;
            }
            let mut line = String::new();
            for field in (0x40..0x218).step_by(4) {
                let v = u32::from_le_bytes(bytes[field..field + 4].try_into().unwrap());
                let f = f32::from_bits(v);
                if v != 0 && f.is_finite() && (1e-4..1e6).contains(&f.abs()) {
                    line.push_str(&format!(" {field:x}={v:#x}({f})"));
                } else {
                    line.push_str(&format!(" {field:x}={v:#x}"));
                }
            }
            tracing::info!("the title's settings as applied (VICTORY_GAME_SETTINGS_DUMP), offset=value(as a float):{line}");
            return;
        }
    });
}

/// Applies what `VICTORY_GAME_SETTINGS` and `VICTORY_GAME_SETTINGS_DUMP` ask.
///
/// # Safety
/// The image of `size` bytes at `base` stays mapped and no thread runs its
/// code yet.
#[cfg(windows)]
pub unsafe fn apply_asked(base: usize, size: usize) {
    let spec = std::env::var("VICTORY_GAME_SETTINGS").unwrap_or_default();
    let dump = std::env::var_os("VICTORY_GAME_SETTINGS_DUMP").is_some_and(|v| v == "1");
    let fields = match parse(&spec) {
        Ok(fields) => fields,
        Err(why) => {
            tracing::warn!(why, "VICTORY_GAME_SETTINGS not understood: nothing set");
            return;
        }
    };
    if fields.is_empty() && !dump {
        return;
    }
    let entry = base + ENTRY.at;
    // SAFETY: the caller's promise.
    if unsafe { crate::patch::matches(base, size, &ENTRY) } != Patched::Done {
        tracing::warn!("the title's settings function is not where it was (another build?): VICTORY_GAME_SETTINGS does nothing");
        return;
    }
    // SAFETY: memory of ours, asked for near the entry.
    let Some(room) = (unsafe { room_near(entry) }) else {
        tracing::warn!("no memory near the title's settings function: VICTORY_GAME_SETTINGS does nothing");
        return;
    };
    let code = stub(&fields, &SEEN as *const AtomicUsize as usize, room as usize, entry + ENTRY.bytes.len());
    if code.len() > 0x1000 {
        tracing::warn!("too many fields in VICTORY_GAME_SETTINGS: nothing set");
        return;
    }
    // SAFETY: `room` is 0x1000 writable bytes of ours.
    unsafe { std::ptr::copy_nonoverlapping(code.as_ptr(), room, code.len()) };
    let mut jump = vec![0xe9];
    jump.extend_from_slice(&((room as i64 - (entry as i64 + 5)) as i32).to_le_bytes());
    jump.extend_from_slice(&[0x90, 0x90, 0x90]);
    // SAFETY: the caller's promise.
    let done = unsafe { crate::patch::write(base, size, &ENTRY, &jump) };
    match done {
        Patched::Done => tracing::info!(fields = fields.len(), dump, spec, "engine: the title's settings are set on their way in (VICTORY_GAME_SETTINGS)"),
        other => tracing::warn!(?other, "engine: VICTORY_GAME_SETTINGS not applied"),
    }
    if dump && done == Patched::Done {
        dump_when_seen();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_three_kinds() {
        let got = parse("d4=f0.5, 0x68=3,ac=b1,44=0x10").unwrap();
        assert_eq!(got, vec![(0xd4, Value::Word(0.5f32.to_bits())), (0x68, Value::Word(3)), (0xac, Value::Byte(1)), (0x44, Value::Word(0x10))]);
        assert!(parse("zz=1").is_err());
        assert!(parse("9000=1").is_err());
    }

    #[test]
    fn stub_ends_in_the_entry_and_a_jump_back() {
        let code = stub(&[(0x68, Value::Word(3)), (0xac, Value::Byte(1))], 0x1122_3344_5566_7788, 0x1000_0000, 0x1000_2008);
        assert_eq!(&code[..10], &[0xc7, 0x81, 0x68, 0, 0, 0, 3, 0, 0, 0]);
        assert_eq!(&code[10..17], &[0xc6, 0x81, 0xac, 0, 0, 0, 1]);
        let tail = &code[code.len() - 13..];
        assert_eq!(&tail[..8], ENTRY.bytes);
        assert_eq!(tail[8], 0xe9);
        let rel = i32::from_le_bytes(tail[9..].try_into().unwrap()) as i64;
        assert_eq!(0x1000_0000 + code.len() as i64 + rel, 0x1000_2008);
    }
}
