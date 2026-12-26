//! `ParticleOptions` & `LevelParticles` wire codec (`767 -> 777`).
//!
//! Translates NeoForge `1.21.1` (protocol `767`) `ParticleTypes.STREAM_CODEC`
//! entries (109 built-in types) and `ClientboundLevelParticlesPacket` (`0x29`)
//! into Sunrise `26.3` (protocol `777`) wire format (128 built-in types,
//! `LEVEL_PARTICLES` = `48` / `0x30`).
//!
//! Wire formats verified directly against MC `1.21.1` `server-1.21.1.jar`
//! (`javap` on `lm`, `le`, `lf`, `lg`, `lh`, `li`, `lo`, `lp`, `lr`, `dxv`,
//! `dxx`, `dyd`, `adi`) and Sunrise `26.3` (`sunrise-protocol/src/entity_data.rs`,
//! `sunrise-protocol/src/packets/play.rs`, `sunrise-world/src/particle_options.rs`,
//! `sunrise-core/src/color.rs`):
//! - `dust_color_transition` (`14 -> 22`): `mc-1.21.1/protocol.json` wrongly
//!   places `scale` between `from` and `to`. Actual `1.21.1` bytecode (`lg`)
//!   writes `(from: Vector3f, to: Vector3f, scale: f32)`, translated to
//!   `(from_argb: i32, to_argb: i32, scale: f32)`.
//! - `dust` (`13 -> 21`): `(r, g, b, scale: 4xf32)` -> `(argb: i32, scale: f32)`
//!   packed as opaque `0xFF_RR_GG_BB` using clamped floor (matching
//!   `ARGB.colorFromFloat(1, r, g, b)`).
//! - `entity_effect` (`20 -> 28`): stays a single `i32` ARGB color in `777`
//!   (`ParticleData::Color`, not `i32 + f32`).
//! - Four types that are parameterless (`SimpleParticleType`) in `767` require
//!   options in `777`:
//!   - `dragon_breath` (`7 -> 15`): emits `power: f32 = 1.0`.
//!   - `effect` (`15 -> 23`) and `instant_effect` (`43 -> 56`): emit
//!     `color: i32 = -1` (opaque white) and `power: f32 = 1.0`.
//!   - `flash` (`39 -> 52`): emits `color: i32 = -1` (opaque white).
//! - `item` (`44 -> 57`): converts `767` `Slot` (`count, item, patch`) to `777`
//!   `ItemStackTemplate` (`item, count, patch`). Because `777`'s `Template::read`
//!   rejects `item <= 0` or `count == 0`, empty/air item particles fall back to
//!   simple `poof` (`69`).
//! - `vibration` (`45 -> 58`): `PositionSource` (`0` = block `i64`, `1` = entity
//!   `entity_id: VarInt, y_offset: f32`) + `arrival_in_ticks: VarInt` is
//!   identical in both `767` and `777`.
//! - `LevelParticles`: `767` sends `(long_distance: bool, pos: 3xf64, dist: 3xf32,
//!   max_speed: f32, count: i32, particle)` while `777` sends `(particle,
//!   override_limiter: bool, always_show: bool, pos: 3xf64, dist: 3xf32,
//!   max_speed: 3xf32, count: VarInt, randomization: VarInt)`.

use crate::api::BridgeRegistry;
use crate::diag;
use crate::remap::RemapTable;
use crate::translate::item;
use crate::wire::{Reader, WireError, WireResult, Writer};

/// Sunrise `26.3` (`777`) built-in particle IDs needed for option dispatch.
mod id_777 {
    pub const BLOCK: i32 = 1;
    pub const BLOCK_MARKER: i32 = 2;
    pub const DRAGON_BREATH: i32 = 15;
    pub const DUST: i32 = 21;
    pub const DUST_COLOR_TRANSITION: i32 = 22;
    pub const EFFECT: i32 = 23;
    pub const ENTITY_EFFECT: i32 = 28;
    pub const FALLING_DUST: i32 = 36;
    pub const SCULK_CHARGE: i32 = 48;
    pub const FLASH: i32 = 52;
    pub const INSTANT_EFFECT: i32 = 56;
    pub const ITEM: i32 = 57;
    pub const VIBRATION: i32 = 58;
    pub const POOF: i32 = 69;
    pub const SMOKE: i32 = 72;
    pub const SHRIEK: i32 = 115;
    pub const DUST_PILLAR: i32 = 121;
}

/// Resolve `minecraft:poof` through the runtime registry, falling back to static `69`.
#[inline]
pub(crate) fn poof_particle_id_777() -> i32 {
    crate::vanilla_registries::vanilla_particle_name_to_777("minecraft:poof")
        .unwrap_or(id_777::POOF)
}

/// Resolve `minecraft:smoke` through the runtime registry, falling back to static `72`.
#[inline]
pub(crate) fn smoke_particle_id_777() -> i32 {
    crate::vanilla_registries::vanilla_particle_name_to_777("minecraft:smoke")
        .unwrap_or(id_777::SMOKE)
}

/// Convert a normalized float channel (`0.0..=1.0`) to `0..=255` via
/// `ARGB.colorFromFloat`'s floor semantics, clamping out-of-range/non-finite inputs.
fn float_channel_to_u8(v: f32) -> u32 {
    if !v.is_finite() {
        return 0;
    }
    ((v.clamp(0.0, 1.0) * 255.0).floor() as u32) & 0xFF
}

/// Pack RGB floats as opaque ARGB (`0xFF_RR_GG_BB`), matching
/// `sunrise-world/src/particle_options.rs` and `sunrise-core/src/color.rs`.
fn pack_opaque_rgb(r: f32, g: f32, b: f32) -> i32 {
    ((0xFFu32 << 24)
        | (float_channel_to_u8(r) << 16)
        | (float_channel_to_u8(g) << 8)
        | float_channel_to_u8(b)) as i32
}

/// Translate one `767` `ParticleTypes.STREAM_CODEC` entry into `777` wire format.
///
/// Returns `Ok(true)` if `r` stayed aligned at the end of the particle, `Ok(false)` if an
/// `item` particle contained an unknown/modded data component that drained the buffer, or
/// `Err(WireError::LimitExceeded("unknown particle type"))` when an unmapped particle has
/// no registered [`crate::api::ParticleOptionDecoder`].
pub fn translate_particle_options_767_to_777(
    r: &mut Reader<'_>,
    w: &mut Writer,
    remap: &RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<bool> {
    let id_767 = r.varint()?;
    let (Some(schema_id), Some(id_777)) = (
        remap.canonical_particle_777(id_767),
        remap.remap_particle(id_767),
    ) else {
        let name = remap
            .particle_resource_name(id_767)
            .unwrap_or_else(|| format!("unknown:particle_{id_767}"));
        if let Some(decoded) = registry.decode_particle_option(&name, r.rest()) {
            if decoded.consumed <= r.remaining() {
                let _ = r.bytes(decoded.consumed)?;
                if let Some(bytes) = decoded.replacement_777 {
                    w.bytes(&bytes);
                } else {
                    w.varint(poof_particle_id_777());
                }
                return Ok(true);
            }
        }
        diag::warn_once(
            "unknown_particle",
            &name,
            &format!("unknown particle '{name}' (wire id {id_767}); option byte length unknown"),
        );
        return Err(WireError::LimitExceeded("unknown particle type"));
    };

    let mut synced = true;
    match schema_id {
        id_777::BLOCK | id_777::BLOCK_MARKER | id_777::FALLING_DUST | id_777::DUST_PILLAR => {
            let state_767 = r.varint()?;
            let mapped = if state_767 >= 0 {
                remap.remap_block_state(state_767 as u32, registry) as i32
            } else {
                state_767
            };
            w.varint(id_777);
            w.varint(mapped);
        }
        id_777::DUST => {
            let red = r.f32()?;
            let green = r.f32()?;
            let blue = r.f32()?;
            let scale = r.f32()?;
            w.varint(id_777);
            w.i32(pack_opaque_rgb(red, green, blue));
            w.f32(scale);
        }
        id_777::DUST_COLOR_TRANSITION => {
            // MC 1.21.1 (`lg.class`) wire order is (from_rgb, to_rgb, scale).
            let from_r = r.f32()?;
            let from_g = r.f32()?;
            let from_b = r.f32()?;
            let to_r = r.f32()?;
            let to_g = r.f32()?;
            let to_b = r.f32()?;
            let scale = r.f32()?;
            w.varint(id_777);
            w.i32(pack_opaque_rgb(from_r, from_g, from_b));
            w.i32(pack_opaque_rgb(to_r, to_g, to_b));
            w.f32(scale);
        }
        id_777::ENTITY_EFFECT => {
            let argb = r.i32()?;
            w.varint(id_777);
            w.i32(argb);
        }
        id_777::SCULK_CHARGE => {
            let roll = r.f32()?;
            w.varint(id_777);
            w.f32(roll);
        }
        id_777::ITEM => {
            let count = r.clone().varint()?;
            if count <= 0 {
                // Consume empty slot count and emit a valid parameterless particle
                // because 777's `ItemStackTemplate` forbids count == 0 / air.
                let _ = r.varint()?;
                w.varint(poof_particle_id_777());
            } else {
                let mut tmp = Writer::new();
                synced = item::translate_slot_to_template_767_to_777(r, &mut tmp, remap, registry)?;
                let mapped_item = Reader::new(&tmp.data).varint()?;
                if mapped_item <= 0 {
                    w.varint(poof_particle_id_777());
                } else {
                    w.varint(id_777);
                    w.bytes(&tmp.data);
                }
            }
        }
        id_777::VIBRATION => {
            let source_type = r.varint()?;
            match source_type {
                0 => {
                    let block_pos = r.i64()?;
                    let arrival_ticks = r.varint()?;
                    w.varint(id_777);
                    w.varint(0);
                    w.i64(block_pos);
                    w.varint(arrival_ticks);
                }
                1 => {
                    let entity_id = r.varint()?;
                    let y_offset = r.f32()?;
                    let arrival_ticks = r.varint()?;
                    w.varint(id_777);
                    w.varint(1);
                    w.varint(entity_id);
                    w.f32(y_offset);
                    w.varint(arrival_ticks);
                }
                _ => {
                    return Err(WireError::LimitExceeded(
                        "unknown vibration position source type",
                    ));
                }
            }
        }
        id_777::SHRIEK => {
            let delay = r.varint()?;
            w.varint(id_777);
            w.varint(delay);
        }
        // Simple in 767, parameterized in 777: synthesize vanilla defaults.
        id_777::DRAGON_BREATH => {
            w.varint(id_777);
            w.f32(1.0);
        }
        id_777::EFFECT | id_777::INSTANT_EFFECT => {
            w.varint(id_777);
            w.i32(-1);
            w.f32(1.0);
        }
        id_777::FLASH => {
            w.varint(id_777);
            w.i32(-1);
        }
        _ => {
            w.varint(id_777);
        }
    }
    Ok(synced)
}

/// Translate `ClientboundLevelParticlesPacket` (`767` `0x29` -> `777` `0x30` / `48`).
pub fn translate_level_particles_767_to_777(
    payload: &[u8],
    remap: &RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let long_distance = r.bool()?;
    let x = r.f64()?;
    let y = r.f64()?;
    let z = r.f64()?;
    let dist_x = r.f32()?;
    let dist_y = r.f32()?;
    let dist_z = r.f32()?;
    let max_speed = r.f32()?;
    let count = r.i32()?;

    let mut w = Writer::with_capacity(payload.len() + 16);
    let _synced = translate_particle_options_767_to_777(&mut r, &mut w, remap, registry)?;
    // 1.21.1's single `overrideLimiter` (`longDistance`) governed both distance and
    // particle-setting limits; mirror it into both 777 booleans.
    w.bool(long_distance); // override_limiter
    w.bool(long_distance); // always_show
    w.f64(x);
    w.f64(y);
    w.f64(z);
    w.f32(dist_x);
    w.f32(dist_y);
    w.f32(dist_z);
    // 777 widens scalar `max_speed` to a per-axis `[f32; 3]`.
    w.f32(max_speed);
    w.f32(max_speed);
    w.f32(max_speed);
    w.varint(count);
    w.varint(0); // randomization: 0 = default gaussian spread (matches 767)
    Ok(w.data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vanilla_map::map_vanilla_item_767_to_777;

    fn translate_one(data: &[u8], remap: &RemapTable, reg: &BridgeRegistry) -> Vec<u8> {
        let mut r = Reader::new(data);
        let mut w = Writer::new();
        translate_particle_options_767_to_777(&mut r, &mut w, remap, reg).unwrap();
        assert_eq!(r.remaining(), 0, "unconsumed trailing bytes");
        w.data
    }

    #[test]
    fn remaps_simple_and_newly_parameterized_particles() {
        let remap = RemapTable::new();
        let reg = BridgeRegistry::default();

        // angry_villager: 0 -> 0
        let mut src = Writer::new();
        src.varint(0);
        let out = translate_one(&src.data, &remap, &reg);
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.remaining(), 0);

        // cloud: 4 -> 11
        let mut src = Writer::new();
        src.varint(4);
        let out = translate_one(&src.data, &remap, &reg);
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), 11);
        assert_eq!(r.remaining(), 0);

        // trial_omen: 108 -> 124
        let mut src = Writer::new();
        src.varint(108);
        let out = translate_one(&src.data, &remap, &reg);
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), 124);
        assert_eq!(r.remaining(), 0);

        // dragon_breath: 7 -> 15 + Scalar(1.0)
        let mut src = Writer::new();
        src.varint(7);
        let out = translate_one(&src.data, &remap, &reg);
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), id_777::DRAGON_BREATH);
        assert_eq!(r.f32().unwrap(), 1.0);
        assert_eq!(r.remaining(), 0);

        // effect: 15 -> 23 + ColorPower(-1, 1.0)
        let mut src = Writer::new();
        src.varint(15);
        let out = translate_one(&src.data, &remap, &reg);
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), id_777::EFFECT);
        assert_eq!(r.i32().unwrap(), -1);
        assert_eq!(r.f32().unwrap(), 1.0);
        assert_eq!(r.remaining(), 0);

        // instant_effect: 43 -> 56 + ColorPower(-1, 1.0)
        let mut src = Writer::new();
        src.varint(43);
        let out = translate_one(&src.data, &remap, &reg);
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), id_777::INSTANT_EFFECT);
        assert_eq!(r.i32().unwrap(), -1);
        assert_eq!(r.f32().unwrap(), 1.0);
        assert_eq!(r.remaining(), 0);

        // flash: 39 -> 52 + Color(-1)
        let mut src = Writer::new();
        src.varint(39);
        let out = translate_one(&src.data, &remap, &reg);
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), id_777::FLASH);
        assert_eq!(r.i32().unwrap(), -1);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn remaps_all_block_state_particles() {
        let remap = RemapTable::new();
        let reg = BridgeRegistry::default();
        let state_767 = 1000i32;
        let expected_state = remap.remap_block_state(state_767 as u32, &reg) as i32;

        for (id_767, id_777) in [
            (1, id_777::BLOCK),
            (2, id_777::BLOCK_MARKER),
            (28, id_777::FALLING_DUST),
            (105, id_777::DUST_PILLAR),
        ] {
            let mut src = Writer::new();
            src.varint(id_767);
            src.varint(state_767);
            let out = translate_one(&src.data, &remap, &reg);
            let mut r = Reader::new(&out);
            assert_eq!(r.varint().unwrap(), id_777);
            assert_eq!(r.varint().unwrap(), expected_state);
            assert_eq!(r.remaining(), 0);
        }
    }

    #[test]
    fn translates_dust_and_dust_color_transition_exact_order() {
        let remap = RemapTable::new();
        let reg = BridgeRegistry::default();

        // dust: 13 -> 21 (4xf32 -> opaque ARGB i32 + scale f32)
        let mut src = Writer::new();
        src.varint(13);
        src.f32(1.0);
        src.f32(0.5); // 0.5 * 255 = 127.5 -> floor 127 = 0x7F
        src.f32(0.0);
        src.f32(1.75);
        let out = translate_one(&src.data, &remap, &reg);
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), id_777::DUST);
        assert_eq!(r.i32().unwrap(), 0xFF_FF_7F_00u32 as i32);
        assert_eq!(r.f32().unwrap(), 1.75);
        assert_eq!(r.remaining(), 0);

        // dust_color_transition: 14 -> 22
        // Verified via javap lg.class: wire order is (from_rgb, to_rgb, scale).
        let mut src = Writer::new();
        src.varint(14);
        src.f32(1.0); // from_r
        src.f32(0.0); // from_g
        src.f32(0.0); // from_b
        src.f32(0.0); // to_r
        src.f32(0.0); // to_g
        src.f32(1.0); // to_b
        src.f32(2.5); // scale
        let out = translate_one(&src.data, &remap, &reg);
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), id_777::DUST_COLOR_TRANSITION);
        assert_eq!(r.i32().unwrap(), 0xFF_FF_00_00u32 as i32);
        assert_eq!(r.i32().unwrap(), 0xFF_00_00_FFu32 as i32);
        assert_eq!(r.f32().unwrap(), 2.5);
        assert_eq!(r.remaining(), 0);

        // Out-of-range and NaN channels clamp safely.
        assert_eq!(pack_opaque_rgb(2.0, -1.0, f32::NAN), 0xFF_FF_00_00u32 as i32);
    }

    #[test]
    fn translates_entity_effect_sculk_charge_and_shriek() {
        let remap = RemapTable::new();
        let reg = BridgeRegistry::default();

        // entity_effect: 20 -> 28 (single ARGB i32)
        let mut src = Writer::new();
        src.varint(20);
        src.i32(0x7F_11_22_33u32 as i32);
        let out = translate_one(&src.data, &remap, &reg);
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), id_777::ENTITY_EFFECT);
        assert_eq!(r.i32().unwrap(), 0x7F_11_22_33u32 as i32);
        assert_eq!(r.remaining(), 0);

        // sculk_charge: 35 -> 48 (roll: f32)
        let mut src = Writer::new();
        src.varint(35);
        src.f32(-0.75);
        let out = translate_one(&src.data, &remap, &reg);
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), id_777::SCULK_CHARGE);
        assert_eq!(r.f32().unwrap(), -0.75);
        assert_eq!(r.remaining(), 0);

        // shriek: 99 -> 115 (delay: VarInt)
        let mut src = Writer::new();
        src.varint(99);
        src.varint(200);
        let out = translate_one(&src.data, &remap, &reg);
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), id_777::SHRIEK);
        assert_eq!(r.varint().unwrap(), 200);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn translates_item_particle_enchanted_and_empty_or_air_fallbacks() {
        let remap = RemapTable::new();
        let reg = BridgeRegistry::default();

        // Enchanted diamond sword / arbitrary item (767 id 100, count 2, enchantments comp 9 -> 13, show=false -> tooltip_display 18).
        let item_767 = 100i32;
        let expected_item = map_vanilla_item_767_to_777(item_767).unwrap_or(item_767);
        let mut src = Writer::new();
        src.varint(44); // item
        src.varint(2); // count
        src.varint(item_767); // item_id
        src.varint(1); // added count
        src.varint(0); // removed count
        src.varint(9); // enchantments
        src.varint(1); // 1 enchantment
        src.varint(16); // ench id
        src.varint(5); // level
        src.bool(false); // show_in_tooltip
        let out = translate_one(&src.data, &remap, &reg);
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), id_777::ITEM);
        assert_eq!(r.varint().unwrap(), expected_item); // template: item first
        assert_eq!(r.varint().unwrap(), 2); // template: count second
        let added = r.varint().unwrap();
        assert_eq!(added, 2); // ENCHANTMENTS + synthesized TOOLTIP_DISPLAY
        assert_eq!(r.varint().unwrap(), 0); // removed count
        assert_eq!(r.varint().unwrap(), item::id_777::ENCHANTMENTS);
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.varint().unwrap(), 16);
        assert_eq!(r.varint().unwrap(), 5);
        assert_eq!(r.varint().unwrap(), item::id_777::TOOLTIP_DISPLAY);
        assert!(!r.bool().unwrap()); // hide_tooltip = false
        assert_eq!(r.varint().unwrap(), 1); // 1 hidden component
        assert_eq!(r.varint().unwrap(), item::id_777::ENCHANTMENTS);
        assert_eq!(r.remaining(), 0);

        // Empty slot (count == 0) falls back to simple poof (69).
        let mut src = Writer::new();
        src.varint(44);
        src.varint(0);
        let out = translate_one(&src.data, &remap, &reg);
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), id_777::POOF);
        assert_eq!(r.remaining(), 0);

        // Non-zero count air item (item_id == 0) still consumes patch and falls back to poof (69).
        let mut src = Writer::new();
        src.varint(44);
        src.varint(1); // count
        src.varint(0); // minecraft:air
        src.varint(0); // added
        src.varint(0); // removed
        let out = translate_one(&src.data, &remap, &reg);
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), id_777::POOF);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn translates_vibration_block_and_entity_sources() {
        let remap = RemapTable::new();
        let reg = BridgeRegistry::default();

        // Block source (type 0).
        let packed_pos = (-12i64 & 0x3FF_FFFF) << 38 | (300i64 & 0x3FF_FFFF) << 12 | (64i64 & 0xFFF);
        let mut src = Writer::new();
        src.varint(45);
        src.varint(0);
        src.i64(packed_pos);
        src.varint(20);
        let out = translate_one(&src.data, &remap, &reg);
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), id_777::VIBRATION);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.i64().unwrap(), packed_pos);
        assert_eq!(r.varint().unwrap(), 20);
        assert_eq!(r.remaining(), 0);

        // Entity source (type 1).
        let mut src = Writer::new();
        src.varint(45);
        src.varint(1);
        src.varint(99);
        src.f32(1.25);
        src.varint(8);
        let out = translate_one(&src.data, &remap, &reg);
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), id_777::VIBRATION);
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.varint().unwrap(), 99);
        assert_eq!(r.f32().unwrap(), 1.25);
        assert_eq!(r.varint().unwrap(), 8);
        assert_eq!(r.remaining(), 0);

        // Unknown position source type fails.
        let mut bad = Writer::new();
        bad.varint(45);
        bad.varint(2);
        assert!(
            translate_particle_options_767_to_777(&mut Reader::new(&bad.data), &mut Writer::new(), &remap, &reg)
                .is_err()
        );
    }

    #[test]
    fn rejects_unknown_particle_id() {
        let remap = RemapTable::new();
        let reg = BridgeRegistry::default();
        let mut src = Writer::new();
        src.varint(109);
        assert_eq!(
            translate_particle_options_767_to_777(&mut Reader::new(&src.data), &mut Writer::new(), &remap, &reg),
            Err(WireError::LimitExceeded("unknown particle type"))
        );
    }

    #[test]
    fn translates_level_particles_767_to_777() {
        let remap = RemapTable::new();
        let reg = BridgeRegistry::default();

        let mut pkt = Writer::new();
        pkt.bool(true); // long_distance
        pkt.f64(0.5); // x
        pkt.f64(101.0); // y
        pkt.f64(-3.25); // z
        pkt.f32(0.2); // dist_x
        pkt.f32(0.0); // dist_y
        pkt.f32(0.4); // dist_z
        pkt.f32(0.15); // max_speed (scalar in 767)
        pkt.i32(60); // count (fixed i32 in 767)
        // dust particle at end in 767
        pkt.varint(13);
        pkt.f32(1.0);
        pkt.f32(0.0);
        pkt.f32(0.0);
        pkt.f32(1.5);

        let out = translate_level_particles_767_to_777(&pkt.data, &remap, &reg).unwrap();
        let mut r = Reader::new(&out);
        // particle moved to front in 777
        assert_eq!(r.varint().unwrap(), id_777::DUST);
        assert_eq!(r.i32().unwrap(), 0xFF_FF_00_00u32 as i32);
        assert_eq!(r.f32().unwrap(), 1.5);
        assert!(r.bool().unwrap()); // override_limiter
        assert!(r.bool().unwrap()); // always_show
        assert_eq!(r.f64().unwrap(), 0.5);
        assert_eq!(r.f64().unwrap(), 101.0);
        assert_eq!(r.f64().unwrap(), -3.25);
        assert_eq!(r.f32().unwrap(), 0.2);
        assert_eq!(r.f32().unwrap(), 0.0);
        assert_eq!(r.f32().unwrap(), 0.4);
        assert_eq!(r.f32().unwrap(), 0.15); // max_speed x
        assert_eq!(r.f32().unwrap(), 0.15); // max_speed y
        assert_eq!(r.f32().unwrap(), 0.15); // max_speed z
        assert_eq!(r.varint().unwrap(), 60); // count (VarInt in 777)
        assert_eq!(r.varint().unwrap(), 0); // randomization (default gaussian)
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn particle_decoder_and_item_unsynced_propagation() {
        let mut remap = RemapTable::new();
        remap.record_particle(120, "modx:spark".into());
        let mut reg = BridgeRegistry::new();
        reg.register_particle_option_decoder(
            "modx".to_owned(),
            std::sync::Arc::new(|name, rest| {
                if name == "modx:spark" && rest.len() >= 2 {
                    let mut w = Writer::new();
                    w.varint(id_777::POOF);
                    Some(crate::api::DecodedParticle::replace(2, w.data))
                } else {
                    None
                }
            }),
        );

        let mut src = Writer::new();
        src.varint(120);
        src.bytes(&[0xAA, 0xBB]);
        src.u8(0x7F); // trailing sentinel byte must remain unconsumed
        let mut r = Reader::new(&src.data);
        let mut out = Writer::new();
        let synced = translate_particle_options_767_to_777(&mut r, &mut out, &remap, &reg).unwrap();
        assert!(synced);
        assert_eq!(r.rest(), &[0x7F]);
        assert_eq!(Reader::new(&out.data).varint().unwrap(), id_777::POOF);

        // ITEM particle (44) carrying unknown modded component 99 must return Ok(false).
        let mut item_p = Writer::new();
        item_p.varint(44);
        item_p.varint(1); // count
        item_p.varint(10); // item
        item_p.varint(1); // added
        item_p.varint(0); // removed
        item_p.bytes(&[99, 0xDE, 0xAD]);
        let mut ir = Reader::new(&item_p.data);
        let mut iout = Writer::new();
        let is_synced =
            translate_particle_options_767_to_777(&mut ir, &mut iout, &remap, &reg).unwrap();
        assert!(!is_synced);
    }

    #[test]
    fn particle_schema_dispatch_uses_canonical_id_under_runtime_overrides() {
        let _guard = crate::vanilla_registries::RuntimeRegistriesTestGuard::new();
        let json = r#"{
            "minecraft:particle_type": {
                "entries": {
                    "minecraft:dust": { "protocol_id": 69 },
                    "minecraft:poof": { "protocol_id": 21 }
                }
            }
        }"#;
        crate::api::load_sunrise_registries_json_str(json).expect("valid registries json");

        let mut remap = RemapTable::new();
        remap.record_particle(120, "modx:skipme".into());
        let mut reg = BridgeRegistry::new();
        reg.register_particle_option_decoder(
            "modx".to_owned(),
            std::sync::Arc::new(|name, rest| {
                if name == "modx:skipme" && !rest.is_empty() {
                    Some(crate::api::DecodedParticle::skip(1))
                } else {
                    None
                }
            }),
        );

        // 1. Dust (767 id 13) remapped to runtime 69 (static POOF) still parses 4 floats and emits 69.
        let mut dust = Writer::new();
        dust.varint(13);
        dust.f32(1.0);
        dust.f32(0.0);
        dust.f32(0.0);
        dust.f32(2.0);
        dust.u8(0x5A); // trailing sentinel must remain unread
        let mut dr = Reader::new(&dust.data);
        let mut dout = Writer::new();
        assert!(translate_particle_options_767_to_777(&mut dr, &mut dout, &remap, &reg).unwrap());
        assert_eq!(dr.rest(), &[0x5A]);
        let mut out_r = Reader::new(&dout.data);
        assert_eq!(out_r.varint().unwrap(), 69);
        assert_eq!(out_r.i32().unwrap(), 0xFF_FF_00_00u32 as i32);
        assert_eq!(out_r.f32().unwrap(), 2.0);
        assert_eq!(out_r.remaining(), 0);

        // 2. DecodedParticle::skip emits runtime poof ID (21), not static 69.
        let mut skip_src = Writer::new();
        skip_src.varint(120);
        skip_src.u8(0xAA);
        let mut sr = Reader::new(&skip_src.data);
        let mut sout = Writer::new();
        assert!(translate_particle_options_767_to_777(&mut sr, &mut sout, &remap, &reg).unwrap());
        assert_eq!(Reader::new(&sout.data).varint().unwrap(), 21);

        // 3. Empty ITEM particle (767 id 44, count = 0) emits runtime poof ID (21).
        let mut empty_item = Writer::new();
        empty_item.varint(44);
        empty_item.varint(0);
        let mut er = Reader::new(&empty_item.data);
        let mut eout = Writer::new();
        assert!(translate_particle_options_767_to_777(&mut er, &mut eout, &remap, &reg).unwrap());
        assert_eq!(Reader::new(&eout.data).varint().unwrap(), 21);

        // 4. Dust remapped to runtime 22 (static DUST_COLOR_TRANSITION) still uses 4-float dust schema.
        let json2 = r#"{
            "minecraft:particle_type": {
                "entries": {
                    "minecraft:dust": { "protocol_id": 22 }
                }
            }
        }"#;
        crate::api::load_sunrise_registries_json_str(json2).expect("valid registries json");
        let mut dr2 = Reader::new(&dust.data);
        let mut dout2 = Writer::new();
        assert!(translate_particle_options_767_to_777(&mut dr2, &mut dout2, &remap, &reg).unwrap());
        assert_eq!(dr2.rest(), &[0x5A]);
        let mut out_r2 = Reader::new(&dout2.data);
        assert_eq!(out_r2.varint().unwrap(), 22);
        assert_eq!(out_r2.i32().unwrap(), 0xFF_FF_00_00u32 as i32);
        assert_eq!(out_r2.f32().unwrap(), 2.0);
        assert_eq!(out_r2.remaining(), 0);
    }
}
