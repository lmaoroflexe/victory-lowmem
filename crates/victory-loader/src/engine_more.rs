//! More of the title's own quality settings lowered on request, beside
//! [`crate::engine`]: volumetrics and tree quality tiers, tree tessellation,
//! grass shadows, alpha-tinted and particle shadows, tessellation and deep
//! surfaces. Each is off unless asked for, compared byte for byte (build
//! `1.0.2.1`) before it is written, and publishes its outcome in
//! `VICTORY_ENGINE_STATUS_<NAME>`.
//!
//! The sites and replacements are Dathinel/victory-4gb's 001240a6, ported
//! there from ToLIManl/VIctory-Hydra's `crates/victory-loader/src/engine.rs`
//! (Stage 15). Dathinel measured all six of `-LowEngine` applied on an RTX
//! 3050 Laptop 4 GB at sea (108 against 108-118 ms, no change), not on land,
//! where trees, grass and shadows are drawn.
//!
//! - `VICTORY_VOLUMETRIC_QUALITY=0..3` (low, med, high, ultra): the
//!   volumetrics raymarch and lighting tiers.
//! - `VICTORY_TREE_QUALITY=0..3`: both tree quality hand-offs.
//! - `VICTORY_TREE_TESS=0`: tree tessellation off.
//! - `VICTORY_GRASS_SHADOWS=0`: grass shadows at tier 0.
//! - `VICTORY_SHADOW_EXTRAS=0`: alpha-tinted and particle shadows off.
//! - `VICTORY_TESS_LOW=1`: tessellation and deep-surface quality at 0.

use crate::patch::Site;
#[cfg(windows)]
use crate::patch::{Change, Patched};

fn parse_quality_tier(spec: &str) -> Option<u32> {
    match spec.trim().to_ascii_lowercase().as_str() {
        "0" | "low" => Some(0),
        "1" | "med" | "medium" => Some(1),
        "2" | "high" => Some(2),
        "3" | "ultra" => Some(3),
        _ => None,
    }
}

fn asked_tier(name: &str) -> Option<u32> {
    let spec = std::env::var(name).ok()?;
    let s = spec.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("stock") || s.eq_ignore_ascii_case("off") {
        return None;
    }
    parse_quality_tier(s)
}

fn asked_in(name: &str, values: &[&str]) -> bool {
    std::env::var(name).ok().is_some_and(|v| values.contains(&v.trim().to_ascii_lowercase().as_str()))
}

pub const VOL_RAYMARCH_CALL: Site = Site {
    at: 0x22436c7,
    what: "volumetrics raymarch quality override",
    bytes: &[
        0x8b, 0x8e, 0x94, 0x01, 0x00, 0x00, // mov ecx, [rsi+0x194]
        0xc5, 0xf8, 0x77, // vzeroupper
        0xe8, 0xcb, 0x44, 0xc9, 0x03, // call +0x5ed7ba0
    ],
};

pub const VOL_LIGHT_CALL: Site = Site {
    at: 0x22436d5,
    what: "volumetrics lighting quality override",
    bytes: &[
        0x8b, 0x8e, 0x90, 0x01, 0x00, 0x00, // mov ecx, [rsi+0x190]
        0xe8, 0xd0, 0x44, 0xc9, 0x03, // call +0x5ed7bb0
    ],
};

pub const TREE_TESS_CALL: Site = Site {
    at: 0x22436e9,
    what: "tree tessellation override",
    bytes: &[
        0x8a, 0x8e, 0x7c, 0x01, 0x00, 0x00, // mov cl, [rsi+0x17c]
        0xe8, 0x8c, 0x82, 0xc7, 0x03, // call +0x5ebb980
    ],
};

pub const SHADOW_GRASS_CALL: Site = Site {
    at: 0x22436f4,
    what: "grass shadows quality override",
    bytes: &[
        0x8b, 0x8e, 0x54, 0x01, 0x00, 0x00, // mov ecx, [rsi+0x154]
        0xe8, 0x11, 0x81, 0x68, 0x03, // call +0x58cb810
    ],
};

pub const TREE_QUAL_1_CALL: Site = Site {
    at: 0x22436ff,
    what: "tree quality override (primary)",
    bytes: &[
        0x8b, 0x8e, 0x78, 0x01, 0x00, 0x00, // mov ecx, [rsi+0x178]
        0xe8, 0x66, 0x41, 0xc7, 0x03, // call +0x5eb7870
    ],
};

pub const TREE_QUAL_2_CALL: Site = Site {
    at: 0x2243715,
    what: "tree quality override (secondary)",
    bytes: &[
        0x8b, 0x8e, 0x78, 0x01, 0x00, 0x00, // mov ecx, [rsi+0x178]
        0xe8, 0x70, 0x82, 0xc7, 0x03, // call +0x5ebb990
    ],
};

pub const SHADOW_ALPHA_PARTICLE: Site = Site {
    at: 0x5ad0a73,
    what: "alpha-tinted & particle shadows override",
    bytes: &[
        0x8a, 0x8e, 0x50, 0x01, 0x00, 0x00, // mov cl, [rsi+0x150]
        0xe8, 0xf2, 0x4e, 0x53, 0xfa, // call +0x5970
        0x88, 0x05, 0xa1, 0xc3, 0xa0, 0x02, // mov byte [+0x84dce25], al
        0x45, 0x31, 0xc9, // xor r9d, r9d
        0x8a, 0x86, 0x59, 0x01, 0x00, 0x00, // mov al, [rsi+0x159]
        0x88, 0x05, 0xa1, 0xc3, 0xa0, 0x02, // mov byte [+0x84dce34], al
    ],
};

pub const TESS_DEEPSURF_CALL: Site = Site {
    at: 0x2243738,
    what: "tessellation & deepsurface quality override",
    bytes: &[
        0x8b, 0x8e, 0x80, 0x00, 0x00, 0x00, // mov ecx, [rsi+0x80]
        0x8b, 0x96, 0xb8, 0x00, 0x00, 0x00, // mov edx, [rsi+0xb8]
        0xe8, 0xb7, 0x42, 0x3c, 0x00, // call +0x2607a00
    ],
};

/// The site's first six bytes (`mov ecx, [rsi+..]`) as `mov ecx, tier; nop`.
pub fn replace_ecx_imm(site: &Site, tier: u32) -> Vec<u8> {
    let mut code = site.bytes.to_vec();
    code[0] = 0xb9; // mov ecx, imm32
    code[1..5].copy_from_slice(&tier.to_le_bytes());
    code[5] = 0x90; // nop
    code
}

/// `mov cl, [rsi+0x17c]` as `mov cl, 0` and nops.
pub fn disable_tree_tess_code() -> Vec<u8> {
    let mut code = TREE_TESS_CALL.bytes.to_vec();
    code[0..6].copy_from_slice(&[0xb1, 0x00, 0x90, 0x90, 0x90, 0x90]);
    code
}

/// Both loads of [`SHADOW_ALPHA_PARTICLE`] as zeros.
pub fn disable_shadow_extras_code() -> Vec<u8> {
    let mut code = SHADOW_ALPHA_PARTICLE.bytes.to_vec();
    code[0..6].copy_from_slice(&[0xb1, 0x00, 0x90, 0x90, 0x90, 0x90]);
    code[20..26].copy_from_slice(&[0xb0, 0x00, 0x90, 0x90, 0x90, 0x90]);
    code
}

/// `tessellation = 0` (`mov ecx, 0`) and `deepsurfaceQuality = 0` (`mov edx, 0`).
pub fn tess_low_code() -> Vec<u8> {
    let mut code = TESS_DEEPSURF_CALL.bytes.to_vec();
    code[0..6].copy_from_slice(&[0xb9, 0x00, 0x00, 0x00, 0x00, 0x90]);
    code[6..12].copy_from_slice(&[0xba, 0x00, 0x00, 0x00, 0x00, 0x90]);
    code
}

#[cfg(windows)]
fn record_status(env_name: &str, result: Patched) {
    let status = match result {
        Patched::Done => "Done",
        Patched::Differs => "Differs",
        Patched::Failed(_) => "Failed",
    };
    // SAFETY: called single-threaded at startup before title execution.
    unsafe {
        std::env::set_var(env_name, status);
    }
}

/// Applies `changes` as one, and logs and publishes the outcome.
///
/// # Safety
/// As [`apply_asked`].
#[cfg(windows)]
unsafe fn apply(base: usize, size: usize, name: &str, value: &str, changes: &[Change]) {
    // SAFETY: the caller's promise.
    let done = unsafe { crate::patch::apply_set(base, size, changes) };
    record_status(&format!("VICTORY_ENGINE_STATUS_{name}"), done);
    for change in changes {
        let offset = format!("{:#x}", change.site.at);
        match done {
            Patched::Done => tracing::info!(site = %offset, what = change.site.what, value, "engine: patched"),
            Patched::Differs => tracing::warn!(site = %offset, what = change.site.what, "engine: not patched (bytes differ; another build?)"),
            Patched::Failed(why) => tracing::warn!(site = %offset, what = change.site.what, why, "engine: not patched"),
        }
        println!("engine         {} ({value}) at title+{offset}: {done:?}", change.site.what);
    }
}

/// Applies the asked settings of this module.
///
/// # Safety
/// The image of `size` bytes at `base` stays mapped and no thread runs its
/// code yet.
#[cfg(windows)]
pub unsafe fn apply_asked(base: usize, size: usize) {
    // SAFETY (each call): the caller's promise.
    if let Some(tier) = asked_tier("VICTORY_VOLUMETRIC_QUALITY") {
        let changes = [
            Change { site: &VOL_RAYMARCH_CALL, code: replace_ecx_imm(&VOL_RAYMARCH_CALL, tier) },
            Change { site: &VOL_LIGHT_CALL, code: replace_ecx_imm(&VOL_LIGHT_CALL, tier) },
        ];
        unsafe { apply(base, size, "VOLUMETRIC_QUALITY", &format!("tier {tier}"), &changes) };
    }
    if asked_in("VICTORY_TREE_TESS", &["0", "off", "false"]) {
        let changes = [Change { site: &TREE_TESS_CALL, code: disable_tree_tess_code() }];
        unsafe { apply(base, size, "TREE_TESS", "off", &changes) };
    }
    if let Some(tier) = asked_tier("VICTORY_TREE_QUALITY") {
        let changes = [
            Change { site: &TREE_QUAL_1_CALL, code: replace_ecx_imm(&TREE_QUAL_1_CALL, tier) },
            Change { site: &TREE_QUAL_2_CALL, code: replace_ecx_imm(&TREE_QUAL_2_CALL, tier) },
        ];
        unsafe { apply(base, size, "TREE_QUALITY", &format!("tier {tier}"), &changes) };
    }
    if asked_in("VICTORY_GRASS_SHADOWS", &["0", "off", "low", "false"]) {
        let changes = [Change { site: &SHADOW_GRASS_CALL, code: replace_ecx_imm(&SHADOW_GRASS_CALL, 0) }];
        unsafe { apply(base, size, "GRASS_SHADOWS", "low/off", &changes) };
    }
    if asked_in("VICTORY_SHADOW_EXTRAS", &["0", "off", "false"]) {
        let changes = [Change { site: &SHADOW_ALPHA_PARTICLE, code: disable_shadow_extras_code() }];
        unsafe { apply(base, size, "SHADOW_EXTRAS", "off", &changes) };
    }
    // On unless `VICTORY_MAX_STEP_MS=0` or `VICTORY_MAX_STEP_MORE=0`.
    // v16 (our tree): OFF unless asked. It needs the raised variable that the
    // other tree's victory-hle `timestep` keeps, which ours does not have.
    if asked_in("VICTORY_MAX_STEP_MORE", &["1", "on", "true"]) {
        let changes = [
            Change { site: &STEP_CLAMP_A, code: step_from_variable(&STEP_CLAMP_A) },
            Change { site: &STEP_CLAMP_B, code: step_from_variable(&STEP_CLAMP_B) },
        ];
        unsafe { apply(base, size, "MAX_STEP_MORE", "from the raised variable", &changes) };
    }
    if asked_in("VICTORY_TESS_LOW", &["1", "on", "low", "true"]) {
        let changes = [Change { site: &TESS_DEEPSURF_CALL, code: tess_low_code() }];
        unsafe { apply(base, size, "TESS_LOW", "low", &changes) };
    }
}

/// Two more clamps of a frame's time to 1/15 s in the function at 0x2226000
/// (`vmovss xmm, [1/15]` then `vminss`, each behind a flag of the title's):
/// with `VICTORY_MAX_STEP_MS` (victory-hle `timestep`, on by default) they read
/// the variable that one keeps at its raised value (`.data` RVA 0x6c6fa4c)
/// instead of the constant 1/15 that some forty other sites share. Only the
/// displacement changes. The user: slow motion "much better, but not quite the
/// original speed" after the first clamp was raised (2026-11-30).
pub const STEP_CLAMP_A: Site = Site {
    at: 0x2226045,
    what: "a frame's time clamp (1/15 s), A",
    bytes: &[0xc5, 0xfa, 0x10, 0x1d, 0x73, 0x3e, 0xf3, 0x03], // vmovss xmm3, [rip -> 0x6159ec0]
};

pub const STEP_CLAMP_B: Site = Site {
    at: 0x2226833,
    what: "a frame's time clamp (1/15 s), B",
    bytes: &[0xc5, 0xfa, 0x10, 0x05, 0x85, 0x36, 0xf3, 0x03], // vmovss xmm0, [rip -> 0x6159ec0]
};

/// `site` loading from the variable at RVA 0x6c6fa4c instead.
pub fn step_from_variable(site: &Site) -> Vec<u8> {
    const VARIABLE: i64 = 0x6c6_fa4c;
    let end = site.at as i64 + site.bytes.len() as i64;
    let disp = (VARIABLE - end) as i32;
    let mut code = site.bytes[..4].to_vec();
    code.extend_from_slice(&disp.to_le_bytes());
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_clamps_point_at_the_variable() {
        assert_eq!(step_from_variable(&STEP_CLAMP_A), [0xc5, 0xfa, 0x10, 0x1d, 0xff, 0x99, 0xa4, 0x04]);
        assert_eq!(step_from_variable(&STEP_CLAMP_B), [0xc5, 0xfa, 0x10, 0x05, 0x11, 0x92, 0xa4, 0x04]);
    }

    #[test]
    fn replacements_keep_the_sites_lengths() {
        for site in [&VOL_RAYMARCH_CALL, &VOL_LIGHT_CALL, &SHADOW_GRASS_CALL, &TREE_QUAL_1_CALL, &TREE_QUAL_2_CALL] {
            assert_eq!(replace_ecx_imm(site, 0).len(), site.bytes.len());
            assert_eq!(&replace_ecx_imm(site, 2)[..6], &[0xb9, 2, 0, 0, 0, 0x90]);
        }
        assert_eq!(disable_tree_tess_code().len(), TREE_TESS_CALL.bytes.len());
        assert_eq!(disable_shadow_extras_code().len(), SHADOW_ALPHA_PARTICLE.bytes.len());
        assert_eq!(tess_low_code().len(), TESS_DEEPSURF_CALL.bytes.len());
        assert_eq!(parse_quality_tier("med"), Some(1));
        assert_eq!(parse_quality_tier("x"), None);
    }
}
