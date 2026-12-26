//! Audio & explosion Play-phase packet translators (`767` MC `1.21.1` -> `777` Sunrise `26.3`).
//!
//! Wire formats verified directly against MC `1.21.1` (`generated/reports/packets.json` and
//! `javap` on `agg`, `afp`, `afo`, `afr`, `acz`, `avo`, `avq`, `dco`, `dco$a`, `ayo`, `jd`)
//! and Sunrise `26.3` (`sunrise-protocol/src/ids.rs`, `sunrise-protocol/src/packets/play.rs`,
//! `sunrise-game-data/src/sound_source.rs`, `sunrise-sim/src/lan/server_effects.rs`):
//! - `SOUND`: `767` `0x68` -> `777` `119` (`sound, source, x, y, z, volume, pitch, seed`).
//! - `SOUND_ENTITY`: `767` `0x67` -> `777` `118` (`sound, source, entity_id, volume, pitch, seed`).
//! - `STOP_SOUND`: `767` `0x6A` -> `777` `121` (`flags, [source], [sound]`).
//! - `EXPLODE`: `767` `0x20` -> `777` `36`:
//!   - `767` (`acz`): `(x/y/z: 3xf64, radius: f32, to_blow: List<(i8, i8, i8)>,
//!     kx/ky/kz: 3xf32, block_interaction: VarInt, small_particle, large_particle, sound)`.
//!   - `777` (`Explode`): `(center: 3xf64, radius: f32, block_count: i32,
//!     knockback: Opt<3xf64>, particle, sound, block_particles: List<(particle, scaling: f32,
//!     speed: f32, weight: VarInt)>, play_sound: bool)`.
//!   - `block_interaction`: `0` = `KEEP`, `1` = `DESTROY`, `2` = `DESTROY_WITH_DECAY`,
//!     `3` = `TRIGGER_BLOCK`. Matches `dco.a(boolean)` and Sunrise `BlastEffects::emitter`:
//!     `small_particle` is selected when `radius < 2.0 || block_interaction == KEEP`, otherwise
//!     `large_particle`.
//!   - `DESTROY` / `DESTROY_WITH_DECAY` emit `Level.DEFAULT_EXPLOSION_BLOCK_PARTICLES`
//!     (`poof` `69` scaling `0.5`, `smoke` `72` scaling `1.0`, speed `1.0`, weight `1`) and
//!     follow-up `BLOCK_UPDATE` (`8`) packets setting each destroyed block to air (`0`).
//! - `SoundSource` ordinals `0..=9` (`MASTER`..`VOICE`) are identical between `1.21.1` (`avq`)
//!   and `26.3` (`SOUND_SOURCES`); `26.3` only appended `UI` (`10`).

use crate::api::BridgeRegistry;
use crate::remap::RemapTable;
use crate::translate::particle;
use crate::wire::{Reader, WireError, WireResult, Writer, MAX_PACKET_SIZE};

/// Verified MC `1.21.1` (protocol `767`) clientbound Play packet IDs.
pub mod ids_767 {
    pub const EXPLODE: i32 = 0x20;
    pub const SOUND_ENTITY: i32 = 0x67;
    pub const SOUND: i32 = 0x68;
    pub const STOP_SOUND: i32 = 0x6A;
}

/// Verified Sunrise `26.3` (protocol `777`) clientbound Play packet IDs.
pub mod ids_777 {
    pub const BLOCK_UPDATE: i32 = 8;
    pub const EXPLODE: i32 = 36;
    pub const SOUND_ENTITY: i32 = 118;
    pub const SOUND: i32 = 119;
    pub const STOP_SOUND: i32 = 121;
}

/// Valid `SoundSource` ordinal range in `26.3` (`0..=9` match `1.21.1`, `10` is `UI`).
const SOUND_SOURCE_COUNT_777: i32 = 11;

/// `Explosion.BlockInteraction` ordinals in `1.21.1` (`dco$a`).
const BLOCK_INTERACTION_KEEP: i32 = 0;
const BLOCK_INTERACTION_DESTROY: i32 = 1;
const BLOCK_INTERACTION_DESTROY_WITH_DECAY: i32 = 2;

/// Fallback sound resource name used by `EXPLODE` when a sound registry ID is unknown.
const DEFAULT_EXPLODE_SOUND: &str = "minecraft:entity.generic.explode";

/// Maximum string byte-unit bound matching `sunrise-protocol`'s `SoundHolder` and `StopSound`.
const MAX_IDENT_LEN: usize = 32767;

/// Pack `(x, y, z)` into Minecraft's 64-bit `BlockPos.asLong` representation.
fn pack_block_pos(x: i32, y: i32, z: i32) -> i64 {
    (((x as i64) & 0x3FF_FFFF) << 38)
        | (((z as i64) & 0x3FF_FFFF) << 12)
        | ((y as i64) & 0xFFF)
}

/// Translate a `Holder<SoundEvent>` entry, returning `Ok(false)` when a registry ID has neither
/// a `777` mapping nor a known resource name so callers can decide whether to drop or fall back.
fn translate_sound_holder_inner(
    r: &mut Reader<'_>,
    w: &mut Writer,
    remap: &RemapTable,
) -> WireResult<bool> {
    let id_plus_1 = r.varint()?;
    if id_plus_1 == 0 {
        let location = r.string(MAX_IDENT_LEN)?;
        let has_range = r.bool()?;
        w.varint(0);
        w.string(&location);
        w.bool(has_range);
        if has_range {
            w.f32(r.f32()?);
        }
        Ok(true)
    } else if id_plus_1 > 0 {
        let id = id_plus_1 - 1;
        if let Some(mapped) = remap.remap_sound(id) {
            w.varint(mapped + 1);
            Ok(true)
        } else if let Some(name) = remap.sound_resource_name(id) {
            w.varint(0);
            w.string(&name);
            w.bool(false);
            Ok(true)
        } else {
            Ok(false)
        }
    } else {
        Err(WireError::LimitExceeded("negative sound holder id"))
    }
}

/// Translate a `767` `Holder<SoundEvent>` into `777` wire format.
///
/// Direct inline sounds pass through verbatim (preserving optional `fixed_range`). Registry IDs
/// map via [`RemapTable::remap_sound`], falling back to inline `SoundHolder(0, name, None)` when
/// [`RemapTable::sound_resource_name`] knows the ID (e.g. modded sounds or vanilla sounds removed
/// in `26.3`), and otherwise to `minecraft:entity.generic.explode`.
pub fn translate_sound_holder_767_to_777(
    r: &mut Reader<'_>,
    w: &mut Writer,
    remap: &RemapTable,
) -> WireResult<()> {
    if !translate_sound_holder_inner(r, w, remap)? {
        w.varint(0);
        w.string(DEFAULT_EXPLODE_SOUND);
        w.bool(false);
    }
    Ok(())
}

fn validate_sound_source(source: i32) -> WireResult<i32> {
    if !(0..SOUND_SOURCE_COUNT_777).contains(&source) {
        return Err(WireError::LimitExceeded("invalid sound source"));
    }
    Ok(source)
}

/// Translate `ClientboundSoundPacket` (`767` `0x68` -> `777` `119`).
///
/// Returns `Ok(None)` when a registry sound ID has neither a `777` ID nor a resource name, so
/// unknown sounds are dropped cleanly instead of substituting an unrelated sound.
pub fn translate_sound_767_to_777(
    payload: &[u8],
    remap: &RemapTable,
) -> WireResult<Option<Vec<u8>>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len() + 8);
    let resolved = translate_sound_holder_inner(&mut r, &mut w, remap)?;
    let source = validate_sound_source(r.varint()?)?;
    let x = r.i32()?;
    let y = r.i32()?;
    let z = r.i32()?;
    let volume = r.f32()?;
    let pitch = r.f32()?;
    let seed = r.i64()?;
    if !resolved {
        return Ok(None);
    }
    w.varint(source);
    w.i32(x);
    w.i32(y);
    w.i32(z);
    w.f32(volume);
    w.f32(pitch);
    w.i64(seed);
    Ok(Some(w.data))
}

/// Translate `ClientboundSoundEntityPacket` (`767` `0x67` -> `777` `118`).
///
/// Returns `Ok(None)` when a registry sound ID has neither a `777` ID nor a resource name, so
/// unknown sounds are dropped cleanly instead of substituting an unrelated sound.
pub fn translate_sound_entity_767_to_777(
    payload: &[u8],
    remap: &RemapTable,
) -> WireResult<Option<Vec<u8>>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len() + 8);
    let resolved = translate_sound_holder_inner(&mut r, &mut w, remap)?;
    let source = validate_sound_source(r.varint()?)?;
    let entity_id = r.varint()?;
    let volume = r.f32()?;
    let pitch = r.f32()?;
    let seed = r.i64()?;
    if !resolved {
        return Ok(None);
    }
    w.varint(source);
    w.varint(entity_id);
    w.f32(volume);
    w.f32(pitch);
    w.i64(seed);
    Ok(Some(w.data))
}

/// Translate `ClientboundStopSoundPacket` (`767` `0x6A` -> `777` `121`).
///
/// Wire layout is identical: `flags` (`0x01` = source, `0x02` = sound name), optional `source`
/// (`VarInt` in `0..11`), and optional `sound` (`Ident`).
pub fn translate_stop_sound_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len());
    let flags = r.u8()? & 0x03;
    w.u8(flags);
    if flags & 0x01 != 0 {
        w.varint(validate_sound_source(r.varint()?)?);
    }
    if flags & 0x02 != 0 {
        w.string(&r.string(MAX_IDENT_LEN)?);
    }
    Ok(w.data)
}

/// Translate `ClientboundExplodePacket` (`767` `0x20` -> `777` `36`), appending
/// `BLOCK_UPDATE` (`8`) air updates for each destroyed block when `block_interaction` is
/// `DESTROY` (`1`) or `DESTROY_WITH_DECAY` (`2`).
pub fn translate_explode_767_to_777(
    payload: &[u8],
    remap: &RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<Vec<(i32, Vec<u8>)>> {
    let mut r = Reader::new(payload);
    let x = r.f64()?;
    let y = r.f64()?;
    let z = r.f64()?;
    let radius = r.f32()?;

    let block_count = r.count(MAX_PACKET_SIZE / 3)?;
    let mut to_blow = Vec::with_capacity(block_count.min(4096));
    for _ in 0..block_count {
        to_blow.push((r.i8()?, r.i8()?, r.i8()?));
    }

    let kx = r.f32()?;
    let ky = r.f32()?;
    let kz = r.f32()?;
    let block_interaction = r.varint()?;

    let mut small_w = Writer::new();
    let mut large_w = Writer::new();
    let small_synced =
        particle::translate_particle_options_767_to_777(&mut r, &mut small_w, remap, registry)?;
    let large_synced = if small_synced {
        particle::translate_particle_options_767_to_777(&mut r, &mut large_w, remap, registry)?
    } else {
        large_w.varint(particle::poof_particle_id_777());
        false
    };

    let mut sound_w = Writer::new();
    if small_synced && large_synced {
        translate_sound_holder_767_to_777(&mut r, &mut sound_w, remap)?;
    } else {
        // Buffer was drained by an unknown component inside an ITEM particle; emit generic explode sound.
        sound_w.varint(0);
        sound_w.string("minecraft:entity.generic.explode");
        sound_w.bool(false);
    }

    let destroys_blocks = matches!(
        block_interaction,
        BLOCK_INTERACTION_DESTROY | BLOCK_INTERACTION_DESTROY_WITH_DECAY
    );
    let is_small = radius < 2.0 || block_interaction == BLOCK_INTERACTION_KEEP;
    let chosen_particle = if is_small || !small_synced {
        &small_w.data
    } else {
        &large_w.data
    };

    let mut w = Writer::with_capacity(64 + chosen_particle.len() + sound_w.data.len());
    w.f64(x);
    w.f64(y);
    w.f64(z);
    w.f32(radius);
    w.i32(block_count as i32);
    if kx == 0.0 && ky == 0.0 && kz == 0.0 {
        w.bool(false);
    } else {
        w.bool(true);
        w.f64(f64::from(kx));
        w.f64(f64::from(ky));
        w.f64(f64::from(kz));
    }
    w.bytes(chosen_particle);
    w.bytes(&sound_w.data);
    if destroys_blocks {
        // Match `Level.DEFAULT_EXPLOSION_BLOCK_PARTICLES` (`sunrise-sim/src/lan/server_effects.rs`).
        w.varint(2);
        w.varint(particle::poof_particle_id_777());
        w.f32(0.5);
        w.f32(1.0);
        w.varint(1);
        w.varint(particle::smoke_particle_id_777());
        w.f32(1.0);
        w.f32(1.0);
        w.varint(1);
    } else {
        w.varint(0);
    }
    w.bool(true); // play_sound

    let extra_updates = if destroys_blocks { to_blow.len() } else { 0 };
    let mut out = Vec::with_capacity(1 + extra_updates);
    out.push((ids_777::EXPLODE, w.data));

    if destroys_blocks && !to_blow.is_empty() {
        let base_x = x.floor() as i32;
        let base_y = y.floor() as i32;
        let base_z = z.floor() as i32;
        for (dx, dy, dz) in to_blow {
            let mut bw = Writer::with_capacity(9);
            bw.i64(pack_block_pos(
                base_x.wrapping_add(i32::from(dx)),
                base_y.wrapping_add(i32::from(dy)),
                base_z.wrapping_add(i32::from(dz)),
            ));
            bw.varint(0); // minecraft:air
            out.push((ids_777::BLOCK_UPDATE, bw.data));
        }
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PARTICLE_777_POOF: i32 = 69;
    const PARTICLE_777_SMOKE: i32 = 72;
    const SOUND_767_GENERIC_EXPLODE: i32 = 576;
    const SOUND_777_GENERIC_EXPLODE: i32 = 703;
    const SOUND_767_GOAT_HORN_MISSING: i32 = 617;
    const SOUND_NAME_GOAT_HORN: &str = "minecraft:item.goat_horn.play";
    const PARTICLE_767_EXPLOSION_EMITTER: i32 = 21;
    const PARTICLE_777_EXPLOSION_EMITTER: i32 = 29;
    const PARTICLE_767_EXPLOSION: i32 = 22;
    const PARTICLE_777_EXPLOSION: i32 = 30;

    fn write_inline_sound(w: &mut Writer, name: &str, range: Option<f32>) {
        w.varint(0);
        w.string(name);
        match range {
            Some(r) => {
                w.bool(true);
                w.f32(r);
            }
            None => w.bool(false),
        }
    }

    fn unpack_block_pos(packed: i64) -> (i32, i32, i32) {
        let x = (packed >> 38) as i32;
        let z = ((packed << 26) >> 38) as i32;
        let y = ((packed << 52) >> 52) as i32;
        (x, y, z)
    }

    #[test]
    fn sound_translates_registry_inline_missing_and_unknown() {
        let mut remap = RemapTable::new();
        remap.record_sound(2000, "mymod:custom_chime".to_owned());

        // 1. Mapped vanilla registry ID (576 -> 703, encoded as id + 1).
        let mut p = Writer::new();
        p.varint(SOUND_767_GENERIC_EXPLODE + 1);
        p.varint(4); // BLOCKS
        p.i32(80);
        p.i32(512);
        p.i32(-16);
        p.f32(1.25);
        p.f32(0.8);
        p.i64(42);
        let out = translate_sound_767_to_777(&p.data, &remap)
            .unwrap()
            .expect("mapped vanilla sound should emit");
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), SOUND_777_GENERIC_EXPLODE + 1);
        assert_eq!(r.varint().unwrap(), 4);
        assert_eq!(r.i32().unwrap(), 80);
        assert_eq!(r.i32().unwrap(), 512);
        assert_eq!(r.i32().unwrap(), -16);
        assert_eq!(r.f32().unwrap(), 1.25);
        assert_eq!(r.f32().unwrap(), 0.8);
        assert_eq!(r.i64().unwrap(), 42);
        assert_eq!(r.remaining(), 0);

        // 2. Direct inline sound with fixed range and without range.
        for range in [Some(32.0), None] {
            let mut p = Writer::new();
            write_inline_sound(&mut p, "mymod:horn", range);
            p.varint(9); // VOICE
            p.i32(1);
            p.i32(2);
            p.i32(3);
            p.f32(0.5);
            p.f32(1.5);
            p.i64(-7);
            let out = translate_sound_767_to_777(&p.data, &remap)
                .unwrap()
                .expect("inline sound should emit");
            let mut r = Reader::new(&out);
            assert_eq!(r.varint().unwrap(), 0);
            assert_eq!(r.string(MAX_IDENT_LEN).unwrap(), "mymod:horn");
            match range {
                Some(expected) => {
                    assert!(r.bool().unwrap());
                    assert_eq!(r.f32().unwrap(), expected);
                }
                None => assert!(!r.bool().unwrap()),
            }
            assert_eq!(r.varint().unwrap(), 9);
            assert_eq!(r.i32().unwrap(), 1);
            assert_eq!(r.i32().unwrap(), 2);
            assert_eq!(r.i32().unwrap(), 3);
            assert_eq!(r.f32().unwrap(), 0.5);
            assert_eq!(r.f32().unwrap(), 1.5);
            assert_eq!(r.i64().unwrap(), -7);
            assert_eq!(r.remaining(), 0);
        }

        // 3. Vanilla sound removed in 26.3 -> inline SoundHolder(0, name, None).
        let mut p = Writer::new();
        p.varint(SOUND_767_GOAT_HORN_MISSING + 1);
        p.varint(2); // RECORDS
        p.i32(0);
        p.i32(64 * 8);
        p.i32(0);
        p.f32(16.0);
        p.f32(1.0);
        p.i64(99);
        let out = translate_sound_767_to_777(&p.data, &remap)
            .unwrap()
            .expect("missing-in-26.3 vanilla sound should inline");
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.string(MAX_IDENT_LEN).unwrap(), SOUND_NAME_GOAT_HORN);
        assert!(!r.bool().unwrap());
        assert_eq!(r.varint().unwrap(), 2);
        assert_eq!(r.i32().unwrap(), 0);
        assert_eq!(r.i32().unwrap(), 64 * 8);
        assert_eq!(r.i32().unwrap(), 0);
        assert_eq!(r.f32().unwrap(), 16.0);
        assert_eq!(r.f32().unwrap(), 1.0);
        assert_eq!(r.i64().unwrap(), 99);
        assert_eq!(r.remaining(), 0);

        // 4. Modded registry sound known from frozen registry -> inline name fallback.
        let mut p = Writer::new();
        p.varint(2000 + 1);
        p.varint(0); // MASTER
        p.i32(0);
        p.i32(0);
        p.i32(0);
        p.f32(1.0);
        p.f32(1.0);
        p.i64(1);
        let out = translate_sound_767_to_777(&p.data, &remap)
            .unwrap()
            .expect("modded registry sound should inline");
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.string(MAX_IDENT_LEN).unwrap(), "mymod:custom_chime");
        assert!(!r.bool().unwrap());

        // 5. Unknown unmapped sound ID -> dropped cleanly (Ok(None)).
        let mut p = Writer::new();
        p.varint(9999 + 1);
        p.varint(0);
        p.i32(0);
        p.i32(0);
        p.i32(0);
        p.f32(1.0);
        p.f32(1.0);
        p.i64(0);
        assert_eq!(translate_sound_767_to_777(&p.data, &remap).unwrap(), None);

        // Truncated packet still errors even when sound ID is unknown.
        let mut truncated = Writer::new();
        truncated.varint(9999 + 1);
        truncated.varint(0);
        assert_eq!(
            translate_sound_767_to_777(&truncated.data, &remap),
            Err(WireError::UnexpectedEof)
        );
    }

    #[test]
    fn sound_entity_translates_registry_inline_missing_and_unknown() {
        let remap = RemapTable::new();

        // Mapped registry ID.
        let mut p = Writer::new();
        p.varint(SOUND_767_GENERIC_EXPLODE + 1);
        p.varint(5); // HOSTILE
        p.varint(1234);
        p.f32(2.0);
        p.f32(0.75);
        p.i64(777);
        let out = translate_sound_entity_767_to_777(&p.data, &remap)
            .unwrap()
            .expect("mapped entity sound should emit");
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), SOUND_777_GENERIC_EXPLODE + 1);
        assert_eq!(r.varint().unwrap(), 5);
        assert_eq!(r.varint().unwrap(), 1234);
        assert_eq!(r.f32().unwrap(), 2.0);
        assert_eq!(r.f32().unwrap(), 0.75);
        assert_eq!(r.i64().unwrap(), 777);
        assert_eq!(r.remaining(), 0);

        // Inline with and without range.
        for range in [Some(12.5), None] {
            let mut p = Writer::new();
            write_inline_sound(&mut p, "mymod:roar", range);
            p.varint(6); // NEUTRAL
            p.varint(55);
            p.f32(1.0);
            p.f32(1.1);
            p.i64(-1);
            let out = translate_sound_entity_767_to_777(&p.data, &remap)
                .unwrap()
                .expect("inline entity sound should emit");
            let mut r = Reader::new(&out);
            assert_eq!(r.varint().unwrap(), 0);
            assert_eq!(r.string(MAX_IDENT_LEN).unwrap(), "mymod:roar");
            assert_eq!(r.bool().unwrap(), range.is_some());
            if let Some(expected) = range {
                assert_eq!(r.f32().unwrap(), expected);
            }
            assert_eq!(r.varint().unwrap(), 6);
            assert_eq!(r.varint().unwrap(), 55);
            assert_eq!(r.f32().unwrap(), 1.0);
            assert_eq!(r.f32().unwrap(), 1.1);
            assert_eq!(r.i64().unwrap(), -1);
            assert_eq!(r.remaining(), 0);
        }

        // Missing-in-26.3 vanilla sound -> inline fallback.
        let mut p = Writer::new();
        p.varint(SOUND_767_GOAT_HORN_MISSING + 1);
        p.varint(7); // PLAYERS
        p.varint(9);
        p.f32(1.0);
        p.f32(1.0);
        p.i64(0);
        let out = translate_sound_entity_767_to_777(&p.data, &remap)
            .unwrap()
            .expect("missing entity sound should inline");
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.string(MAX_IDENT_LEN).unwrap(), SOUND_NAME_GOAT_HORN);
        assert!(!r.bool().unwrap());
        assert_eq!(r.varint().unwrap(), 7);
        assert_eq!(r.varint().unwrap(), 9);
        assert_eq!(r.f32().unwrap(), 1.0);
        assert_eq!(r.f32().unwrap(), 1.0);
        assert_eq!(r.i64().unwrap(), 0);
        assert_eq!(r.remaining(), 0);

        // Unknown unmapped sound ID -> dropped cleanly.
        let mut p = Writer::new();
        p.varint(9999 + 1);
        p.varint(8); // AMBIENT
        p.varint(1);
        p.f32(1.0);
        p.f32(1.0);
        p.i64(0);
        assert_eq!(
            translate_sound_entity_767_to_777(&p.data, &remap).unwrap(),
            None
        );

        // Negative sound holder ID and out-of-range SoundSource error out.
        let mut neg = Writer::new();
        neg.varint(-1);
        assert!(translate_sound_entity_767_to_777(&neg.data, &remap).is_err());

        let mut bad_src = Writer::new();
        bad_src.varint(SOUND_767_GENERIC_EXPLODE + 1);
        bad_src.varint(11);
        bad_src.varint(1);
        bad_src.f32(1.0);
        bad_src.f32(1.0);
        bad_src.i64(0);
        assert!(translate_sound_entity_767_to_777(&bad_src.data, &remap).is_err());
    }

    #[test]
    fn stop_sound_handles_all_four_flag_combinations() {
        // 0x00: stop all sounds
        let out = translate_stop_sound_767_to_777(&[0x00]).unwrap();
        assert_eq!(out, vec![0x00]);

        // 0x01: source only
        let mut p = Writer::new();
        p.u8(0x01);
        p.varint(3); // WEATHER
        let out = translate_stop_sound_767_to_777(&p.data).unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.u8().unwrap(), 0x01);
        assert_eq!(r.varint().unwrap(), 3);
        assert_eq!(r.remaining(), 0);

        // 0x02: sound name only
        let mut p = Writer::new();
        p.u8(0x02);
        p.string("minecraft:music.game");
        let out = translate_stop_sound_767_to_777(&p.data).unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.u8().unwrap(), 0x02);
        assert_eq!(
            r.string(MAX_IDENT_LEN).unwrap(),
            "minecraft:music.game"
        );
        assert_eq!(r.remaining(), 0);

        // 0x03: both source and sound name
        let mut p = Writer::new();
        p.u8(0x03);
        p.varint(10); // UI (valid in 26.3 range 0..11)
        p.string("mymod:alarm");
        let out = translate_stop_sound_767_to_777(&p.data).unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.u8().unwrap(), 0x03);
        assert_eq!(r.varint().unwrap(), 10);
        assert_eq!(r.string(MAX_IDENT_LEN).unwrap(), "mymod:alarm");
        assert_eq!(r.remaining(), 0);

        // Invalid source ordinal rejected.
        let mut bad = Writer::new();
        bad.u8(0x01);
        bad.varint(11);
        assert!(translate_stop_sound_767_to_777(&bad.data).is_err());
    }

    #[test]
    fn explode_destroy_emits_exact_fields_and_negative_coord_block_updates() {
        let remap = RemapTable::new();
        let registry = BridgeRegistry::new();

        let mut p = Writer::new();
        p.f64(-10.25); // floor = -11
        p.f64(-60.5); // floor = -61
        p.f64(-0.1); // floor = -1
        p.f32(4.0);
        p.varint(2);
        p.i8(-1);
        p.i8(2);
        p.i8(-3);
        p.i8(0);
        p.i8(-1);
        p.i8(4);
        p.f32(0.5);
        p.f32(0.25);
        p.f32(-0.75);
        p.varint(BLOCK_INTERACTION_DESTROY);
        p.varint(PARTICLE_767_EXPLOSION);
        p.varint(PARTICLE_767_EXPLOSION_EMITTER);
        p.varint(9999 + 1); // unknown sound -> falls back to generic.explode

        let packets = translate_explode_767_to_777(&p.data, &remap, &registry).unwrap();
        assert_eq!(packets.len(), 3);
        assert_eq!(packets[0].0, ids_777::EXPLODE);

        let mut r = Reader::new(&packets[0].1);
        assert_eq!(r.f64().unwrap(), -10.25);
        assert_eq!(r.f64().unwrap(), -60.5);
        assert_eq!(r.f64().unwrap(), -0.1);
        assert_eq!(r.f32().unwrap(), 4.0);
        assert_eq!(r.i32().unwrap(), 2); // fixed i32 block_count
        assert!(r.bool().unwrap()); // knockback present
        assert_eq!(r.f64().unwrap(), 0.5);
        assert_eq!(r.f64().unwrap(), 0.25);
        assert_eq!(r.f64().unwrap(), -0.75);
        assert_eq!(r.varint().unwrap(), PARTICLE_777_EXPLOSION_EMITTER);
        assert_eq!(r.varint().unwrap(), 0); // fallback inline sound
        assert_eq!(r.string(MAX_IDENT_LEN).unwrap(), DEFAULT_EXPLODE_SOUND);
        assert!(!r.bool().unwrap());
        assert_eq!(r.varint().unwrap(), 2); // block_particles
        assert_eq!(r.varint().unwrap(), PARTICLE_777_POOF);
        assert_eq!(r.f32().unwrap(), 0.5);
        assert_eq!(r.f32().unwrap(), 1.0);
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.varint().unwrap(), PARTICLE_777_SMOKE);
        assert_eq!(r.f32().unwrap(), 1.0);
        assert_eq!(r.f32().unwrap(), 1.0);
        assert_eq!(r.varint().unwrap(), 1);
        assert!(r.bool().unwrap()); // play_sound
        assert_eq!(r.remaining(), 0);

        // Follow-up BLOCK_UPDATE packets with packed BlockPos using floor(center) + offset.
        assert_eq!(packets[1].0, ids_777::BLOCK_UPDATE);
        let mut b1 = Reader::new(&packets[1].1);
        assert_eq!(unpack_block_pos(b1.i64().unwrap()), (-12, -59, -4));
        assert_eq!(b1.varint().unwrap(), 0);
        assert_eq!(b1.remaining(), 0);

        assert_eq!(packets[2].0, ids_777::BLOCK_UPDATE);
        let mut b2 = Reader::new(&packets[2].1);
        assert_eq!(unpack_block_pos(b2.i64().unwrap()), (-11, -62, 3));
        assert_eq!(b2.varint().unwrap(), 0);
        assert_eq!(b2.remaining(), 0);
    }

    #[test]
    fn explode_keep_and_destroy_with_decay_semantics() {
        let remap = RemapTable::new();
        let registry = BridgeRegistry::new();

        // KEEP with zero knockback and large radius -> no BLOCK_UPDATEs, no knockback,
        // selects small_particle, emits 0 block_particles.
        let mut p = Writer::new();
        p.f64(1.5);
        p.f64(64.5);
        p.f64(2.5);
        p.f32(4.0);
        p.varint(1);
        p.i8(1);
        p.i8(0);
        p.i8(-1);
        p.f32(0.0);
        p.f32(-0.0);
        p.f32(0.0);
        p.varint(BLOCK_INTERACTION_KEEP);
        p.varint(PARTICLE_767_EXPLOSION);
        p.varint(PARTICLE_767_EXPLOSION_EMITTER);
        p.varint(SOUND_767_GENERIC_EXPLODE + 1);

        let packets = translate_explode_767_to_777(&p.data, &remap, &registry).unwrap();
        assert_eq!(packets.len(), 1);
        assert_eq!(packets[0].0, ids_777::EXPLODE);

        let mut r = Reader::new(&packets[0].1);
        assert_eq!(r.f64().unwrap(), 1.5);
        assert_eq!(r.f64().unwrap(), 64.5);
        assert_eq!(r.f64().unwrap(), 2.5);
        assert_eq!(r.f32().unwrap(), 4.0);
        assert_eq!(r.i32().unwrap(), 1);
        assert!(!r.bool().unwrap()); // zero knockback omitted
        assert_eq!(r.varint().unwrap(), PARTICLE_777_EXPLOSION); // KEEP uses small_particle
        assert_eq!(r.varint().unwrap(), SOUND_777_GENERIC_EXPLODE + 1);
        assert_eq!(r.varint().unwrap(), 0); // no block_particles
        assert!(r.bool().unwrap()); // play_sound
        assert_eq!(r.remaining(), 0);

        // DESTROY_WITH_DECAY with radius < 2.0 -> emits BLOCK_UPDATEs and selects small_particle.
        let mut p = Writer::new();
        p.f64(5.0);
        p.f64(70.0);
        p.f64(5.0);
        p.f32(1.5);
        p.varint(1);
        p.i8(0);
        p.i8(1);
        p.i8(0);
        p.f32(0.0);
        p.f32(0.0);
        p.f32(0.0);
        p.varint(BLOCK_INTERACTION_DESTROY_WITH_DECAY);
        p.varint(PARTICLE_767_EXPLOSION);
        p.varint(PARTICLE_767_EXPLOSION_EMITTER);
        p.varint(SOUND_767_GENERIC_EXPLODE + 1);

        let packets = translate_explode_767_to_777(&p.data, &remap, &registry).unwrap();
        assert_eq!(packets.len(), 2);
        let mut r = Reader::new(&packets[0].1);
        let _ = (r.f64().unwrap(), r.f64().unwrap(), r.f64().unwrap(), r.f32().unwrap());
        assert_eq!(r.i32().unwrap(), 1);
        assert!(!r.bool().unwrap());
        assert_eq!(r.varint().unwrap(), PARTICLE_777_EXPLOSION); // radius < 2.0 uses small_particle
        assert_eq!(r.varint().unwrap(), SOUND_777_GENERIC_EXPLODE + 1);
        assert_eq!(r.varint().unwrap(), 2);
        let mut b = Reader::new(&packets[1].1);
        assert_eq!(unpack_block_pos(b.i64().unwrap()), (5, 71, 5));
        assert_eq!(b.varint().unwrap(), 0);
    }

    #[test]
    fn sound_holder_helper_falls_back_to_explode_sound_for_unknown_id() {
        let remap = RemapTable::new();
        let mut input = Writer::new();
        input.varint(9999 + 1);
        let mut r = Reader::new(&input.data);
        let mut w = Writer::new();
        translate_sound_holder_767_to_777(&mut r, &mut w, &remap).unwrap();
        let mut out = Reader::new(&w.data);
        assert_eq!(out.varint().unwrap(), 0);
        assert_eq!(out.string(MAX_IDENT_LEN).unwrap(), DEFAULT_EXPLODE_SOUND);
        assert!(!out.bool().unwrap());
        assert_eq!(out.remaining(), 0);
    }

    #[test]
    fn explode_handles_unsynced_particle_without_eof() {
        let remap = RemapTable::new();
        let registry = BridgeRegistry::new();
        let mut p = Writer::new();
        p.f64(0.0);
        p.f64(64.0);
        p.f64(0.0);
        p.f32(3.0);
        p.varint(0); // 0 affected blocks
        p.f32(0.0);
        p.f32(0.0);
        p.f32(0.0);
        p.varint(BLOCK_INTERACTION_KEEP);
        // small_particle = ITEM (44) with unknown component 99 draining the buffer
        p.varint(44);
        p.varint(1);
        p.varint(10);
        p.varint(1);
        p.varint(0);
        p.bytes(&[99, 0xDE, 0xAD]);

        let packets = translate_explode_767_to_777(&p.data, &remap, &registry).unwrap();
        assert_eq!(packets.len(), 1);
        assert_eq!(packets[0].0, ids_777::EXPLODE);
        let mut r = Reader::new(&packets[0].1);
        let _ = (r.f64().unwrap(), r.f64().unwrap(), r.f64().unwrap(), r.f32().unwrap());
        assert_eq!(r.i32().unwrap(), 0);
        assert!(!r.bool().unwrap());
        assert_eq!(r.varint().unwrap(), 57); // id_777::ITEM
        assert_eq!(r.varint().unwrap(), 10); // item_id
        assert_eq!(r.varint().unwrap(), 1); // count
        assert_eq!(r.varint().unwrap(), 0); // added
        assert_eq!(r.varint().unwrap(), 0); // removed
        // Generic explode sound fallback emitted instead of EOF.
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.string(MAX_IDENT_LEN).unwrap(), DEFAULT_EXPLODE_SOUND);
        assert!(!r.bool().unwrap());
        assert_eq!(r.varint().unwrap(), 0);
        assert!(r.bool().unwrap());
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn explode_uses_runtime_poof_and_smoke_particle_ids() {
        let _guard = crate::vanilla_registries::RuntimeRegistriesTestGuard::new();
        let json = r#"{
            "minecraft:particle_type": {
                "entries": {
                    "minecraft:poof": { "protocol_id": 201 },
                    "minecraft:smoke": { "protocol_id": 202 }
                }
            }
        }"#;
        crate::api::load_sunrise_registries_json_str(json).expect("valid registries json");

        let remap = RemapTable::new();
        let registry = BridgeRegistry::new();
        let mut p = Writer::new();
        p.f64(1.0);
        p.f64(64.0);
        p.f64(2.0);
        p.f32(4.0);
        p.varint(0);
        p.f32(0.0);
        p.f32(0.0);
        p.f32(0.0);
        p.varint(BLOCK_INTERACTION_DESTROY);
        p.varint(PARTICLE_767_EXPLOSION);
        p.varint(PARTICLE_767_EXPLOSION_EMITTER);
        write_inline_sound(&mut p, DEFAULT_EXPLODE_SOUND, None);

        let packets = translate_explode_767_to_777(&p.data, &remap, &registry).unwrap();
        let mut r = Reader::new(&packets[0].1);
        let _ = (r.f64().unwrap(), r.f64().unwrap(), r.f64().unwrap(), r.f32().unwrap());
        assert_eq!(r.i32().unwrap(), 0);
        assert!(!r.bool().unwrap());
        assert_eq!(r.varint().unwrap(), PARTICLE_777_EXPLOSION_EMITTER);
        assert_eq!(r.varint().unwrap(), 0); // inline sound
        let _ = r.string(MAX_IDENT_LEN).unwrap();
        assert!(!r.bool().unwrap());
        assert_eq!(r.varint().unwrap(), 2);
        assert_eq!(r.varint().unwrap(), 201); // runtime poof
        let _ = (r.f32().unwrap(), r.f32().unwrap(), r.varint().unwrap());
        assert_eq!(r.varint().unwrap(), 202); // runtime smoke
    }
}
