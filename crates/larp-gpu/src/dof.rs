//! The title's depth of field, as its programs name it ([`PROGRAMS`]), and
//! the `LARP_DOF` switch (issue #446): when `LARP_DOF` is set to an off word
//! (`0`, `off`, `false`, `no`), the circle-of-confusion clamp
//! (`v_med3_f32 coc, x, low, 23.0`) in each of [`PROGRAMS`] is zeroed to
//! `v_mov_b32 coc, 0` before translation (ported from GPL-3.0 `MrEikka/jaxe`
//! `nodof.rs`). Unset or on keeps the title's depth of field untouched.
//!
//! What the containers the title creates its pipelines with say
//! (`pipeline::created`: the `PS_<name>_<hash>_Wrapped` each holds, and its
//! `PSV0` bindings; build 1.0.2.1). No pass was watched running: the roles
//! are read from the names, and what a register holds from who binds it.
//! One effect in two forms, the same registers in both (`t75`, `t78`, `t84`,
//! `b8` / `b9`; by the names depth, the scene's colour, the lens):
//! - compute: the lens ([`Role::Focus`], [`Role::Lens`]), 8x8 tiles classed
//!   ([`Role::Classify`]) into raw buffers (`u9` to `u11`; [`Role::Args`]
//!   resets the first two), then the prefilter, the blur and the composite
//!   into `u7`, each also binding `u11`; and the title's own
//!   `CS_SkipPrefilterColor` and `CS_SkipComposite`, the second binding a
//!   subset of what `CS_Composite` binds (`b8`, `b9`, `s3`, `t80`, `u7`,
//!   `u11`);
//! - pixel: the same passes as draws ([`Role::Downsample`] first).
//!
//! The temporal resolve has variants for a frame with the effect
//! ([`Role::AwareResolve`]): they are not passes of it and are never to be
//! dropped.
//!
//! What is not known, and why there is no switch:
//! - which form a frame runs (the title creates every permutation and binds
//!   what it needs), and which of the passes a frame without blur runs;
//! - what the composite's target holds when its dispatch is dropped. It is
//!   an output the next pass reads: without the composite it keeps an
//!   earlier frame's content or none. `LARP_SKIP_PIPELINES` drops exactly
//!   so, which makes it the check and not the switch;
//! - whether `CS_SkipComposite` run in `CS_Composite`'s place (its bindings
//!   fit) gives the unblurred picture: `t80` is read by both and its
//!   content at the composite is not established.
//!
//! The check, in game, at a place with visible blur: a diagnostics build
//! with `LARP_RECORD=8bdf6815,0e0a8a26,fc1d3a0b,456f02b5` says which
//! composites run and keeps what each reads and writes (`t80` among it);
//! `LARP_SKIP_PIPELINES=8bdf68156179f2a0` (or the pixel composites) then
//! shows what the dropped pass leaves behind.

use std::borrow::Cow;
use std::sync::OnceLock;

use larp_shader::{Container, FourCC, HwStage, gfx10};

/// What a program of the effect does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The autofocus: the scene's depth reduced to a focus distance.
    Focus,
    /// The lens parameters the other passes read.
    Lens,
    /// Depth, or colour with the circle of confusion, at the blur's size.
    Downsample,
    /// Tiles classed for the passes after it.
    Classify,
    /// The reset of the buffers the classing fills.
    Args,
    Prefilter,
    /// By its name, what runs where the prefilter is skipped.
    SkipPrefilter,
    Blur,
    /// The blur put over the scene's colour.
    Composite,
    /// By its name, what runs where the composite is skipped.
    SkipComposite,
    /// The temporal resolve of a frame with the effect: not a pass of it.
    AwareResolve,
}

/// A program of the effect: the first 16 digits of its container's hash
/// (as the layer prints it), its stage as the layer names it, and the
/// title's name for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Program {
    pub hash: &'static str,
    pub stage: &'static str,
    pub name: &'static str,
    pub role: Role,
}

const fn p(hash: &'static str, name: &'static str, role: Role) -> Program {
    let stage = match name.as_bytes()[0] {
        b'C' => "compute",
        _ => "pixel",
    };
    Program { hash, stage, name, role }
}

/// The programs of build 1.0.2.1, in the order the title creates them.
pub const PROGRAMS: &[Program] = &[
    p("4996d173208d83eb", "CS_AutofocusSceneDepthScanInitialReduction_cac01a67", Role::Focus),
    p("c3ed1564a33b2649", "CS_AutofocusSceneDepthScanFinalReduction_a00a21f4", Role::Focus),
    p("2bfdc19dc1f25b3a", "CS_ComputeLensParameters_42442947", Role::Lens),
    p("317f9d22d946ff2e", "CS_TileClassificationDownsample8x8_3a39267b", Role::Classify),
    p("291822a279c07067", "CS_DOF2TileClassificationDownsample8x8_3a39267b", Role::Classify),
    p("6aa0d2e1c65940f3", "CS_TileClassificationDownsample3x3_202d41a7", Role::Classify),
    p("2b17036bf3a1d615", "CS_TileClassificationNeighborhood3x3_f310e022", Role::Classify),
    p(
        "f83f0ca30c60c3ac",
        "CS_TileClassificationNeighborhood3x3WithLookingGlassMask_f310e022",
        Role::Classify,
    ),
    p("f8a6133bfedc5759", "CS_TileClassificationNeighborhoodBoundary_38d976c4", Role::Classify),
    p("625d0224090f4914", "CS_PrefilterColor_ff3b9f16", Role::Prefilter),
    p(
        "445c61b3089eb8f0",
        "CS_TileClassificationNeighborhoodBoundaryWithLookingGlassMask_38d976c4",
        Role::Classify,
    ),
    p("44fdeb707f882b7d", "CS_PrefilterBoundaryColor_2f0c1193", Role::Prefilter),
    p("eeed5064d5ad1c77", "CS_PrefilterColorFullRes_ff3b9f16", Role::Prefilter),
    p("2d6aa72e59ad512f", "CS_PrefilterBoundaryColorFullRes_2f0c1193", Role::Prefilter),
    p("3e899614f7e93280", "CS_SkipPrefilterColor_396b0e7d", Role::SkipPrefilter),
    p("71a05a51672e23a0", "CS_SimpleMainBlur_84889d4c", Role::Blur),
    p("03c01507703d7449", "CS_MainBlur_446b3af2", Role::Blur),
    p("0e0a8a266fe79a4a", "CS_SkipComposite_a818a0ae", Role::SkipComposite),
    p("e080e6a7cfb63a5b", "CS_ResetIndirectArgsBuffer_6615455a", Role::Args),
    p("8bdf68156179f2a0", "CS_Composite_19260497", Role::Composite),
    p("83d6b67393c1aa6d", "CS_SceneColorTemporalResolveDOFAware_ecd3fb1f", Role::AwareResolve),
    p(
        "857144d087e8dbcb",
        "CS_SceneColorTemporalResolveWithLumaDOFAware_ecd3fb1f",
        Role::AwareResolve,
    ),
    p(
        "c89f7bd38af4f529",
        "CS_SceneColorTemporalResolveDualOutputDOFAware_ecd3fb1f",
        Role::AwareResolve,
    ),
    p(
        "b2b1ea29bc3987db",
        "CS_SceneColorTemporalResolveDualOutputWithLumaDOFAware_ecd3fb1f",
        Role::AwareResolve,
    ),
    p("2d4c9dc7640457e3", "PS_DownsampleDepth_03f5dec9", Role::Downsample),
    p("121bc9395ebef4c4", "PS_CopyDepth_03f5dec9", Role::Downsample),
    p("f987c56098b9faff", "PS_DownsampleColorAndCoC_2b2010b8", Role::Downsample),
    p("4786c6423491f17d", "PS_CopyColorAndCoC_c03c8b08", Role::Downsample),
    p("1dca253e4b0cc674", "PS_ClassificationTileDownsampleHorizontal_1ee0b30c", Role::Classify),
    p("6fb761d66618176d", "PS_ClassificationTileDownsampleVertical_48d51892", Role::Classify),
    p("d3a69677311a5eae", "PS_ClassificationTileNeighborhood_48d51892", Role::Classify),
    p("517d613c209f134e", "PS_PrefilterColor_dc42531a", Role::Prefilter),
    p("fa656998b7943391", "PS_PrefilterColorFullRes_dc42531a", Role::Prefilter),
    p("b8f550455b003db7", "PS_MainBlur_63780026", Role::Blur),
    p("fc1d3a0b71275bae", "PS_Composite_1c84c9be", Role::Composite),
    p("456f02b52910aabc", "PS_CompositeIndirectDrawBlend_b2bfd10d", Role::Composite),
];

/// The effect's program with this hash (16 lower-case hex digits), if it
/// is one.
pub fn program(hash: &str) -> Option<&'static Program> {
    PROGRAMS.iter().find(|p| p.hash == hash)
}

fn parse_dof_off(raw: Option<&str>) -> bool {
    raw.map(str::trim).is_some_and(|v| {
        v.eq_ignore_ascii_case("0")
            || v.eq_ignore_ascii_case("off")
            || v.eq_ignore_ascii_case("false")
            || v.eq_ignore_ascii_case("no")
    })
}

/// Whether depth of field is disabled via `LARP_DOF` (`0`, `off`, `false`, `no`).
pub(crate) fn off() -> bool {
    static OFF: OnceLock<bool> = OnceLock::new();
    *OFF.get_or_init(|| {
        let disabled = parse_dof_off(std::env::var("LARP_DOF").ok().as_deref());
        if disabled {
            tracing::info!("depth of field: off (LARP_DOF)");
        }
        disabled
    })
}

const MAX: u32 = 0x41b8_0000; // 23.0
const MIN: u32 = 0xc1b8_0000; // -23.0
const LITERAL: u32 = 0xff;
const ZERO: u32 = 0x80; // inline constant 0
const NOP: u32 = 0xbf80_0000;

/// The words to change in `code` (a pixel or compute program's GFX10 code): byte offset and new word.
fn clamps(code: &[u8]) -> Vec<(usize, u32)> {
    let Ok(insns) = gfx10::decode(code) else { return Vec::new() };
    let mut lows: Vec<u32> = Vec::new();
    let mut out = Vec::new();
    for i in &insns {
        match *i.words.as_slice() {
            // s_mov_b32 s<d>, -23.0
            [w, MIN] if w & 0xff80_ffff == 0xbe80_03ff => lows.push((w >> 16) & 0x7f),
            // v_med3_f32 with no abs, clamp or output modifiers, its high bound the literal 23.0
            [w0, w1, MAX] if w0 >> 8 == 0x00d5_5700 && w1 >> 27 == 0 => {
                let (low, high) = ((w1 >> 9) & 0x1ff, (w1 >> 18) & 0x1ff);
                if high == LITERAL && (low == ZERO || lows.contains(&low)) {
                    let mov = 0x7e00_0200 | ((w0 & 0xff) << 17) | ZERO;
                    out.extend([(i.offset, mov), (i.offset + 4, NOP), (i.offset + 8, NOP)]);
                }
            }
            _ => {}
        }
    }
    out
}

/// Returns `bytes` with depth-of-field circle-of-confusion clamps zeroed when
/// `LARP_DOF` disables the effect and `hash` is one of [`PROGRAMS`]; otherwise
/// borrows `bytes` with zero allocation.
pub(crate) fn container<'a>(bytes: &'a [u8], hash: &str) -> Cow<'a, [u8]> {
    if !off() || program(hash).is_none() {
        return Cow::Borrowed(bytes);
    }
    let mut out = bytes.to_vec();
    let changed = repack(&mut out);
    tracing::info!(program = hash, clamps = changed, "depth of field: program circle-of-confusion clamps zeroed");
    Cow::Owned(out)
}

/// In `container` (a copy, changed in place): each native program blob of its `DXIL` part (`XDAT` entries of
/// the native kind, each an `XBCH` zlib stream of the code) inflated, its clamps zeroed ([`clamps`]) and
/// deflated again into the same slot.
fn repack(container: &mut [u8]) -> usize {
    const XDAT: usize = 0x18;
    const NATIVE: u32 = 0x0d;
    const XBCH_HEADER: usize = 0x18;
    let u32_at = |b: &[u8], at: usize| b.get(at..at + 4).map(|w| u32::from_le_bytes(w.try_into().unwrap()));
    let u64_at = |b: &[u8], at: usize| b.get(at..at + 8).map(|w| u64::from_le_bytes(w.try_into().unwrap()));
    let Some(part_at) = Container::parse(container)
        .ok()
        .and_then(|c| c.part(FourCC::DXIL).map(|p| p.data.as_ptr() as usize - container.as_ptr() as usize))
    else {
        return 0;
    };
    let mut changed = 0;
    let part = &container[part_at..];
    if part.get(XDAT..XDAT + 4) != Some(b"XDAT".as_slice()) {
        return 0;
    }
    let count = u32_at(part, XDAT + 4).unwrap_or(0).min(64) as usize;
    let mut blobs = Vec::new();
    for i in 0..count {
        let at = XDAT + 12 + 12 * i;
        if u32_at(part, at) == Some(NATIVE)
            && let (Some(offset), Some(size)) = (u32_at(part, at + 4), u32_at(part, at + 8))
        {
            blobs.push((part_at + offset as usize, size as usize));
        }
    }
    for (at, size) in blobs {
        let Some(blob) = container.get(at..at + size) else { continue };
        if blob.get(0..4) != Some(b"XBCH".as_slice()) {
            continue;
        }
        let (Some(packed), Some(unpacked)) = (u64_at(blob, 8), u64_at(blob, 16)) else { continue };
        let (packed, unpacked) = (packed as usize, unpacked as usize);
        if unpacked > 16 << 20 || XBCH_HEADER + packed > size {
            continue;
        }
        let Some(mut code) = inflate(&blob[XBCH_HEADER..XBCH_HEADER + packed], unpacked) else { continue };
        let mut words = Vec::new();
        if let Ok(programs) = larp_shader::native_programs(&rebuilt(blob, &code)) {
            for p in programs.iter().filter(|p| matches!(p.stage, HwStage::Ps | HwStage::Cs)) {
                let found = clamps(&p.code);
                if found.is_empty() || p.code.len() < 16 {
                    continue;
                }
                if let Some(start) = code.windows(p.code.len()).position(|w| w == p.code.as_slice()) {
                    words.extend(found.into_iter().map(|(o, w)| (start + o, w)));
                }
            }
        }
        if words.is_empty() {
            continue;
        }
        for &(o, w) in &words {
            code[o..o + 4].copy_from_slice(&w.to_le_bytes());
        }
        let mut stream = vec![0u8; zlib_rs::compress_bound(code.len())];
        let (stream, rc) = zlib_rs::compress_slice(&mut stream, &code, zlib_rs::DeflateConfig::new(9));
        if rc != zlib_rs::ReturnCode::Ok || XBCH_HEADER + stream.len() > size {
            tracing::warn!(
                new = stream.len(),
                slot = size,
                "depth of field: a program's code did not fit its slot again; left as it was"
            );
            continue;
        }
        let blob = &mut container[at..at + size];
        blob[8..16].copy_from_slice(&(stream.len() as u64).to_le_bytes());
        blob[XBCH_HEADER..XBCH_HEADER + stream.len()].copy_from_slice(stream);
        blob[XBCH_HEADER + stream.len()..].fill(0);
        changed += words.len() / 3;
    }
    changed
}

/// A `DXIL` part's data holding one native entry with `code` as its program blob.
fn rebuilt(blob: &[u8], code: &[u8]) -> Vec<u8> {
    let mut stream = vec![0u8; zlib_rs::compress_bound(code.len())];
    let (stream, _) = zlib_rs::compress_slice(&mut stream, code, zlib_rs::DeflateConfig::new(1));
    let mut x = blob[..0x18].to_vec();
    x[8..16].copy_from_slice(&(stream.len() as u64).to_le_bytes());
    x.extend_from_slice(stream);
    let mut part = vec![0u8; 0x18];
    part.extend_from_slice(b"XDAT");
    part.extend_from_slice(&1u32.to_le_bytes());
    part.extend_from_slice(&0u32.to_le_bytes());
    let entry_end = part.len() + 12;
    part.extend_from_slice(&0x0du32.to_le_bytes());
    part.extend_from_slice(&(entry_end as u32).to_le_bytes());
    part.extend_from_slice(&(x.len() as u32).to_le_bytes());
    part.extend_from_slice(&x);
    part
}

/// A zlib stream inflated to exactly `expected` bytes.
fn inflate(stream: &[u8], expected: usize) -> Option<Vec<u8>> {
    let mut out = vec![0u8; expected];
    let (got, rc) = zlib_rs::decompress_slice(&mut out, stream, zlib_rs::InflateConfig::default());
    (rc == zlib_rs::ReturnCode::Ok && got.len() == expected).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_program_is_listed_once_by_a_hash_the_layer_prints() {
        for (i, p) in PROGRAMS.iter().enumerate() {
            let hex = p.hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
            assert!(p.hash.len() == 16 && hex, "{}", p.name);
            let twice = PROGRAMS[..i].iter().any(|q| q.hash == p.hash || q.name == p.name);
            assert!(!twice, "{}", p.name);
            assert_eq!(program(p.hash), Some(p));
        }
    }

    #[test]
    fn the_stage_is_the_one_the_titles_name_begins_with() {
        for p in PROGRAMS {
            let stage = if p.name.starts_with("CS_") {
                "compute"
            } else if p.name.starts_with("PS_") {
                "pixel"
            } else {
                panic!("{}: neither a compute nor a pixel program", p.name)
            };
            assert_eq!(p.stage, stage, "{}", p.name);
        }
    }

    /// The stand-ins exist for the compute form alone, one each, beside one
    /// composite: what a switch would put in whose place.
    #[test]
    fn the_compute_form_has_one_composite_and_the_titles_two_stand_ins() {
        let of = |role: Role| -> Vec<&'static str> {
            let compute = PROGRAMS.iter().filter(|p| p.role == role && p.stage == "compute");
            compute.map(|p| p.hash).collect()
        };
        assert_eq!(of(Role::Composite), ["8bdf68156179f2a0"]);
        assert_eq!(of(Role::SkipComposite), ["0e0a8a266fe79a4a"]);
        assert_eq!(of(Role::SkipPrefilter), ["3e899614f7e93280"]);
        for p in PROGRAMS {
            if matches!(p.role, Role::SkipComposite | Role::SkipPrefilter) {
                assert_eq!(p.stage, "compute", "{}", p.name);
            }
        }
    }

    /// The picture's own composite (`PS_Composite_97148495`, which the layer
    /// replaces) shares a name with the effect's and is not one of its
    /// passes; nor is any program the layer replaces.
    #[test]
    fn other_programs_are_not_the_effects() {
        assert_eq!(program("7c649c422f6208e4"), None);
        assert_eq!(program("a1bf269d5b19f025"), None);
        assert_eq!(program("8BDF68156179F2A0"), None);
        assert_eq!(program(""), None);
    }

    #[test]
    fn the_circle_of_confusion_clamps_become_zero() {
        let bytes = |words: &[u32]| -> Vec<u8> { words.iter().flat_map(|w| w.to_le_bytes()).collect() };
        // `s_mov_b32 s8, -23.0` ; `v_med3_f32 v1, v2, s8, 23.0` ; `v_med3_f32 v7, v7, 0, 23.0` ;
        // one from s9, which holds no -23.0, left alone ; s_endpgm.
        let code = bytes(&[
            0xbe88_03ff, 0xc1b8_0000,
            0xd557_0001, 0x03fc_1102, 0x41b8_0000,
            0xd557_0007, 0x03fd_0107, 0x41b8_0000,
            0xd557_0002, 0x03fc_1302, 0x41b8_0000,
            0xbf81_0000,
        ]);
        assert_eq!(
            clamps(&code),
            [(8, 0x7e02_0280), (12, NOP), (16, NOP), (20, 0x7e0e_0280), (24, NOP), (28, NOP)]
        );
    }

    #[test]
    fn parse_dof_off_recognizes_off_words_only() {
        assert!(!parse_dof_off(None));
        assert!(!parse_dof_off(Some("")));
        assert!(!parse_dof_off(Some("1")));
        assert!(!parse_dof_off(Some("on")));
        assert!(!parse_dof_off(Some("true")));
        assert!(parse_dof_off(Some("0")));
        assert!(parse_dof_off(Some(" off ")));
        assert!(parse_dof_off(Some("FALSE")));
        assert!(parse_dof_off(Some("no")));
    }
}
