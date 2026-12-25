//! Phase 5 HUD & world-feedback Play-state packet translators (`767` MC `1.21.1` -> `777` Sunrise `26.3`).
//!
//! Covers:
//! 1. `DAMAGE_EVENT` (`0x1A -> 25`).
//! 2. `BOSS_EVENT` (`0x0A -> 9`), all 6 operations (`0..=5`).
//! 3. Titles: `SET_TITLE_TEXT` (`0x65 -> 116`), `SET_TITLES_ANIMATION` (`0x66 -> 117`),
//!    and `CLEAR_TITLES` (`0x0F -> 14`).
//! 4. `MAP_ITEM_DATA` (`0x2C -> 52`), including decorations and color patches.
//! 5. `ADD_EXPERIENCE_ORB` (`0x02` -> `ADD_ENTITY (1)` + `SET_ENTITY_DATA (101)` with
//!    `ExperienceOrbC::DATA_VALUE` index `8`, serializer `1` / `INT`).
//! 6. Scoreboards & teams: `SET_DISPLAY_OBJECTIVE` (`0x57 -> 100`), `SET_OBJECTIVE` (`0x5E -> 108`),
//!    `SET_PLAYER_TEAM` (`0x60 -> 111`), `SET_SCORE` (`0x61 -> 112`), and `RESET_SCORE` (`0x44 -> 80`).
//! 7. All 6 world-border packets (`INITIALIZE_BORDER`, `SET_BORDER_CENTER`, `SET_BORDER_LERP_SIZE`,
//!    `SET_BORDER_SIZE`, `SET_BORDER_WARNING_DELAY`, `SET_BORDER_WARNING_DISTANCE`).
//! 8. `UPDATE_ADVANCEMENTS` (`0x74 -> 133`).
//!
//! Wire formats verified directly against `server-1.21.1.jar` (`abw`, `ace`, `acl`, `acu`, `ade`,
//! `adm`, `aeh`, `aeo`..`aes`, `aey`, `aff`, `afh`, `afh$b`, `afi`, `afm`, `afn`, `afz`, `af`, `as`,
//! `ai`, `brm`, `eqo`, `eqt$b`, `eqn`, `eyi$a`, `eyi$b`, `yr`, `n`), `generated/reports/{packets,registries}.json`
//! for both `1.21.1` and `26.3`, `server-26.3.jar`, and `sunrise-protocol`.

use crate::api::BridgeRegistry;
use crate::remap::RemapTable;
use crate::translate::{item, text};
use crate::vanilla_registries::ENTITY_777_EXPERIENCE_ORB;
use crate::wire::{read_nbt_value, write_nbt_value, Reader, WireError, WireResult, Writer};

/// Verified MC `1.21.1` (protocol `767`) Clientbound Play packet IDs (`generated/reports/packets.json`).
pub mod ids_767 {
    pub mod clientbound {
        pub const ADD_EXPERIENCE_ORB: i32 = 0x02;
        pub const BOSS_EVENT: i32 = 0x0A;
        pub const CLEAR_TITLES: i32 = 0x0F;
        pub const DAMAGE_EVENT: i32 = 0x1A;
        pub const INITIALIZE_BORDER: i32 = 0x25;
        pub const MAP_ITEM_DATA: i32 = 0x2C;
        pub const RESET_SCORE: i32 = 0x44;
        pub const SET_BORDER_CENTER: i32 = 0x4D;
        pub const SET_BORDER_LERP_SIZE: i32 = 0x4E;
        pub const SET_BORDER_SIZE: i32 = 0x4F;
        pub const SET_BORDER_WARNING_DELAY: i32 = 0x50;
        pub const SET_BORDER_WARNING_DISTANCE: i32 = 0x51;
        pub const SET_DISPLAY_OBJECTIVE: i32 = 0x57;
        pub const SET_OBJECTIVE: i32 = 0x5E;
        pub const SET_PLAYER_TEAM: i32 = 0x60;
        pub const SET_SCORE: i32 = 0x61;
        pub const SET_TITLE_TEXT: i32 = 0x65;
        pub const SET_TITLES_ANIMATION: i32 = 0x66;
        pub const UPDATE_ADVANCEMENTS: i32 = 0x74;
    }
}

/// Verified Sunrise `26.3` (protocol `777`) Clientbound Play packet IDs (`sunrise-protocol/src/ids.rs`).
pub mod ids_777 {
    pub mod clientbound {
        pub const ADD_ENTITY: i32 = 1;
        pub const BOSS_EVENT: i32 = 9;
        pub const CLEAR_TITLES: i32 = 14;
        pub const DAMAGE_EVENT: i32 = 25;
        pub const INITIALIZE_BORDER: i32 = 44;
        pub const MAP_ITEM_DATA: i32 = 52;
        pub const RESET_SCORE: i32 = 80;
        pub const SET_BORDER_CENTER: i32 = 90;
        pub const SET_BORDER_LERP_SIZE: i32 = 91;
        pub const SET_BORDER_SIZE: i32 = 92;
        pub const SET_BORDER_WARNING_DELAY: i32 = 93;
        pub const SET_BORDER_WARNING_DISTANCE: i32 = 94;
        pub const SET_DISPLAY_OBJECTIVE: i32 = 100;
        pub const SET_ENTITY_DATA: i32 = 101;
        pub const SET_OBJECTIVE: i32 = 108;
        pub const SET_PLAYER_TEAM: i32 = 111;
        pub const SET_SCORE: i32 = 112;
        pub const SET_TITLE_TEXT: i32 = 116;
        pub const SET_TITLES_ANIMATION: i32 = 117;
        pub const UPDATE_ADVANCEMENTS: i32 = 133;
    }
}

/// Maximum string/identifier length accepted by Sunrise `26.3` codecs.
const MAX_STRING_LEN: usize = 32_767;
/// `ExperienceOrbC::DATA_VALUE` synced metadata index in `26.3` (`classes_generated.rs`).
const EXPERIENCE_ORB_DATA_VALUE_INDEX: u8 = 8;
/// `EntityDataSerializers::INT` (VarInt-encoded `i32`) ID in `26.3` (`entity_data.rs`).
const SERIALIZER_777_INT: i32 = 1;
/// `SynchedEntityData` list terminator.
const END_OF_ENTITY_DATA: u8 = 0xFF;
/// Fallback `26.3` item ID (`minecraft:stone`) when a `767` advancement icon has `count <= 0`.
const FALLBACK_ICON_ITEM_777: i32 = 1;
/// Fixed upper 64 bits for deterministic experience-orb UUIDs (RFC 4122 version 4 nibble).
const XP_ORB_UUID_HIGH: u64 = 0x5E4F_4258_0000_4000;
/// Variant bit mask (`10xx...`) for deterministic experience-orb UUIDs.
const XP_ORB_UUID_LOW_VARIANT: u64 = 0x8000_0000_0000_0000;

/// Compute a deterministic RFC-4122-shaped UUID for a synthesized `777` experience orb entity.
pub fn experience_orb_uuid(entity_id: i32) -> u128 {
    let low = XP_ORB_UUID_LOW_VARIANT | u64::from(entity_id as u32);
    (u128::from(XP_ORB_UUID_HIGH) << 64) | u128::from(low)
}

/// Translate `ClientboundDamageEventPacket` (`767: 0x1A -> 777: 25`).
///
/// Both `1.21.1` (`brm.c`) and `26.3` (`DamageType.STREAM_CODEC`) encode `source_type` via
/// `ByteBufCodecs.holderRegistry(Registries.DAMAGE_TYPE)` (plain 0-based `VarInt`, no `+1`).
/// Although static datapack order differs between `1.21.1` (47 entries) and `26.3` (51 entries:
/// `ender_pearl`, `mace_smash`, `spear`, `sulfur_cube_hot` inserted at indices 8, 26, 37, 42),
/// `minecraft:damage_type` is dynamically synced via `REGISTRY_DATA` and forwarded verbatim by
/// [`crate::translate::registry_data`], so the client uses the server's exact `1.21.1` IDs and
/// `source_type` must be preserved unchanged.
pub fn translate_damage_event_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len());
    w.varint(r.varint()?); // entity_id
    w.varint(r.varint()?); // source_type (dynamic registry ID, verbatim from REGISTRY_DATA)
    w.varint(r.varint()?); // source_cause_id (OptVarInt: 0 = none, id + 1)
    w.varint(r.varint()?); // source_direct_id (OptVarInt: 0 = none, id + 1)
    let has_pos = r.bool()?;
    w.bool(has_pos);
    if has_pos {
        w.f64(r.f64()?);
        w.f64(r.f64()?);
        w.f64(r.f64()?);
    }
    Ok(w.data)
}

/// Translate `ClientboundBossEventPacket` (`767: 0x0A -> 777: 9`).
///
/// Handles all 6 operations (`0` ADD, `1` REMOVE, `2` UPDATE_PROGRESS, `3` UPDATE_NAME,
/// `4` UPDATE_STYLE, `5` UPDATE_PROPERTIES), rewriting component names via [`text`].
pub fn translate_boss_event_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len() + 16);
    w.uuid(r.uuid()?);
    let op = r.varint()?;
    w.varint(op);
    match op {
        0 => {
            text::translate_text_component_767_to_777(&mut r, &mut w)?;
            w.f32(r.f32()?); // progress / health
            w.varint(r.varint()?); // BossBarColor ordinal (0..=6 identical)
            w.varint(r.varint()?); // BossBarOverlay ordinal (0..=4 identical)
            w.u8(r.u8()?); // flags: bit 0 darken, bit 1 music, bit 2 fog
        }
        1 => {}
        2 => {
            w.f32(r.f32()?); // progress / health
        }
        3 => {
            text::translate_text_component_767_to_777(&mut r, &mut w)?;
        }
        4 => {
            w.varint(r.varint()?); // BossBarColor ordinal
            w.varint(r.varint()?); // BossBarOverlay ordinal
        }
        5 => {
            w.u8(r.u8()?); // flags
        }
        _ => return Err(WireError::LimitExceeded("unknown boss event operation")),
    }
    Ok(w.data)
}

/// Translate `ClientboundSetTitleTextPacket` (`767: 0x65 -> 777: 116`).
pub fn translate_set_title_text_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    text::translate_text_component_bytes(payload)
}

/// Translate `ClientboundSetTitlesAnimationPacket` (`767: 0x66 -> 777: 117`).
pub fn translate_set_titles_animation_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(12);
    w.i32(r.i32()?); // fade_in
    w.i32(r.i32()?); // stay
    w.i32(r.i32()?); // fade_out
    Ok(w.data)
}

/// Translate `ClientboundClearTitlesPacket` (`767: 0x0F -> 777: 14`).
pub fn translate_clear_titles_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(1);
    w.bool(r.bool()?); // reset_times
    Ok(w.data)
}

/// Translate `ClientboundMapItemDataPacket` (`767: 0x2C -> 777: 52`).
///
/// Rewrites optional decoration display names via [`text::translate_optional_text_component_767_to_777`].
/// `minecraft:map_decoration_type` uses `holderRegistry` (plain `VarInt`) in both versions and all
/// 35 `1.21.1` IDs (`0..=34`) are identical in `26.3` (`26.3` only appends `35..=39`).
pub fn translate_map_item_data_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len() + 16);
    w.varint(r.varint()?); // map_id
    w.i8(r.i8()?); // scale
    w.bool(r.bool()?); // locked

    let has_decorations = r.bool()?;
    w.bool(has_decorations);
    if has_decorations {
        let count = r.count(r.remaining())?;
        w.varint(count as i32);
        for _ in 0..count {
            w.varint(r.varint()?); // decoration type registry id (0..=34 identical)
            w.i8(r.i8()?); // x
            w.i8(r.i8()?); // z
            w.i8(r.i8()?); // rot
            text::translate_optional_text_component_767_to_777(&mut r, &mut w)?;
        }
    }

    let columns = r.u8()?;
    w.u8(columns);
    if columns > 0 {
        w.u8(r.u8()?); // rows
        w.u8(r.u8()?); // start_x
        w.u8(r.u8()?); // start_z
        let colors = r.byte_array(r.remaining())?;
        w.byte_array(&colors);
    }
    Ok(w.data)
}

/// Translate `ClientboundAddExperienceOrbPacket` (`767: 0x02`) into Sunrise `777`
/// `ADD_ENTITY (1)` + `SET_ENTITY_DATA (101)`.
///
/// Protocol `777` removed the dedicated experience-orb spawn packet; orbs spawn as
/// `ENTITY_777_EXPERIENCE_ORB` (`50`) with a zero `LpVec3` velocity, and their XP `value`
/// (sign-extended `i16` in `767` `abw.class`) is sent via `ExperienceOrbC::DATA_VALUE`
/// (metadata index `8`, serializer `1` / `INT`).
pub fn translate_add_experience_orb_767_to_777(payload: &[u8]) -> WireResult<Vec<(i32, Vec<u8>)>> {
    let mut r = Reader::new(payload);
    let entity_id = r.varint()?;
    let x = r.f64()?;
    let y = r.f64()?;
    let z = r.f64()?;
    let value = i32::from(r.i16()?);

    let mut add = Writer::with_capacity(56);
    add.varint(entity_id);
    add.uuid(experience_orb_uuid(entity_id));
    add.varint(ENTITY_777_EXPERIENCE_ORB);
    add.f64(x);
    add.f64(y);
    add.f64(z);
    add.lp_vec3([0.0, 0.0, 0.0]);
    add.u8(0); // pitch
    add.u8(0); // yaw
    add.u8(0); // head_yaw
    add.varint(0); // data

    let mut meta = Writer::with_capacity(16);
    meta.varint(entity_id);
    meta.u8(EXPERIENCE_ORB_DATA_VALUE_INDEX);
    meta.varint(SERIALIZER_777_INT);
    meta.varint(value);
    meta.u8(END_OF_ENTITY_DATA);

    Ok(vec![
        (ids_777::clientbound::ADD_ENTITY, add.data),
        (ids_777::clientbound::SET_ENTITY_DATA, meta.data),
    ])
}

/// Translate `Opt<NumberFormat>` (`0` blank, `1` styled NBT, `2` fixed text component).
fn translate_optional_number_format_767_to_777(
    r: &mut Reader<'_>,
    w: &mut Writer,
) -> WireResult<()> {
    let present = r.bool()?;
    w.bool(present);
    if !present {
        return Ok(());
    }
    let kind = r.varint()?;
    w.varint(kind);
    match kind {
        0 => Ok(()), // minecraft:blank
        1 => {
            // minecraft:styled — must satisfy TrustedStyle (compound root).
            let style = read_nbt_value(r)?;
            let rewritten = text::rewrite_text_style_nbt(style);
            write_nbt_value(w, &rewritten);
            Ok(())
        }
        2 => text::translate_text_component_767_to_777(r, w), // minecraft:fixed
        _ => Err(WireError::LimitExceeded("unknown number format type")),
    }
}

/// Map `767` `Team.Visibility` wire string to `777` `Team$Visibility` ordinal (`OutOfBoundsStrategy.ZERO`).
fn map_nametag_visibility(name: &str) -> i32 {
    match name {
        "always" => 0,
        "never" => 1,
        "hideForOtherTeams" => 2,
        "hideForOwnTeam" => 3,
        _ => 0,
    }
}

/// Map `767` `Team.CollisionRule` wire string to `777` `Team$CollisionRule` ordinal (`OutOfBoundsStrategy.ZERO`).
fn map_collision_rule(name: &str) -> i32 {
    match name {
        "always" => 0,
        "never" => 1,
        "pushOtherTeams" => 2,
        "pushOwnTeam" => 3,
        _ => 0,
    }
}

/// Translate `ClientboundSetDisplayObjectivePacket` (`767: 0x57 -> 777: 100`).
pub fn translate_set_display_objective_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len());
    w.varint(r.varint()?); // DisplaySlot ordinal (0..=18 identical)
    w.string(&r.string(MAX_STRING_LEN)?); // objective name
    Ok(w.data)
}

/// Translate `ClientboundSetObjectivePacket` (`767: 0x5E -> 777: 108`).
pub fn translate_set_objective_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len() + 16);
    w.string(&r.string(MAX_STRING_LEN)?); // objective name
    let method = r.i8()?;
    w.i8(method);
    if method == 0 || method == 2 {
        text::translate_text_component_767_to_777(&mut r, &mut w)?;
        w.varint(r.varint()?); // RenderType (0 integer, 1 hearts)
        translate_optional_number_format_767_to_777(&mut r, &mut w)?;
    }
    Ok(w.data)
}

/// Translate `ClientboundSetPlayerTeamPacket` (`767: 0x60 -> 777: 111`).
///
/// Reorders `TeamParameters` from `767` `(display_name, options, nametag_visibility: Str,
/// collision_rule: Str, color: VarInt, prefix, suffix)` to `777` `(display_name, prefix, suffix,
/// nametag_visibility: VarInt, collision_rule: VarInt, color: Opt<VarInt>, options)`, converting
/// `ChatFormatting` `>= 16` (including `RESET = 21`) to `None`.
pub fn translate_set_player_team_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len() + 24);
    w.string(&r.string(MAX_STRING_LEN)?); // team name
    let method = r.i8()?;
    w.i8(method);

    if method == 0 || method == 2 {
        let display_name = text::rewrite_text_component_nbt(read_nbt_value(&mut r)?);
        let options = r.i8()?;
        let nametag_vis = map_nametag_visibility(&r.string(MAX_STRING_LEN)?);
        let collision_rule = map_collision_rule(&r.string(MAX_STRING_LEN)?);
        let color_id = r.varint()?;
        let prefix = text::rewrite_text_component_nbt(read_nbt_value(&mut r)?);
        let suffix = text::rewrite_text_component_nbt(read_nbt_value(&mut r)?);

        write_nbt_value(&mut w, &display_name);
        write_nbt_value(&mut w, &prefix);
        write_nbt_value(&mut w, &suffix);
        w.varint(nametag_vis);
        w.varint(collision_rule);
        if (0..=15).contains(&color_id) {
            w.bool(true);
            w.varint(color_id);
        } else {
            w.bool(false);
        }
        w.i8(options);
    }

    if matches!(method, 0 | 3 | 4) {
        let count = r.count(r.remaining())?;
        w.varint(count as i32);
        for _ in 0..count {
            w.string(&r.string(MAX_STRING_LEN)?);
        }
    }
    Ok(w.data)
}

/// Translate `ClientboundSetScorePacket` (`767: 0x61 -> 777: 112`).
pub fn translate_set_score_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len() + 16);
    w.string(&r.string(MAX_STRING_LEN)?); // owner
    w.string(&r.string(MAX_STRING_LEN)?); // objective
    w.varint(r.varint()?); // score
    text::translate_optional_text_component_767_to_777(&mut r, &mut w)?;
    translate_optional_number_format_767_to_777(&mut r, &mut w)?;
    Ok(w.data)
}

/// Translate `ClientboundResetScorePacket` (`767: 0x44 -> 777: 80`).
pub fn translate_reset_score_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len());
    w.string(&r.string(MAX_STRING_LEN)?); // owner
    let has_objective = r.bool()?;
    w.bool(has_objective);
    if has_objective {
        w.string(&r.string(MAX_STRING_LEN)?);
    }
    Ok(w.data)
}

/// Translate `ClientboundInitializeBorderPacket` (`767: 0x25 -> 777: 44`).
pub fn translate_initialize_border_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len());
    w.f64(r.f64()?); // center_x
    w.f64(r.f64()?); // center_z
    w.f64(r.f64()?); // old_size
    w.f64(r.f64()?); // new_size
    w.varlong(r.varlong()?); // lerp_time
    w.varint(r.varint()?); // absolute_max_size
    w.varint(r.varint()?); // warning_blocks
    w.varint(r.varint()?); // warning_time
    Ok(w.data)
}

/// Translate `ClientboundSetBorderCenterPacket` (`767: 0x4D -> 777: 90`).
pub fn translate_set_border_center_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(16);
    w.f64(r.f64()?); // center_x
    w.f64(r.f64()?); // center_z
    Ok(w.data)
}

/// Translate `ClientboundSetBorderLerpSizePacket` (`767: 0x4E -> 777: 91`).
pub fn translate_set_border_lerp_size_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len());
    w.f64(r.f64()?); // old_size
    w.f64(r.f64()?); // new_size
    w.varlong(r.varlong()?); // lerp_time
    Ok(w.data)
}

/// Translate `ClientboundSetBorderSizePacket` (`767: 0x4F -> 777: 92`).
pub fn translate_set_border_size_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(8);
    w.f64(r.f64()?); // size
    Ok(w.data)
}

/// Translate `ClientboundSetBorderWarningDelayPacket` (`767: 0x50 -> 777: 93`).
pub fn translate_set_border_warning_delay_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(5);
    w.varint(r.varint()?); // warning_delay
    Ok(w.data)
}

/// Translate `ClientboundSetBorderWarningDistancePacket` (`767: 0x51 -> 777: 94`).
pub fn translate_set_border_warning_distance_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(5);
    w.varint(r.varint()?); // warning_blocks
    Ok(w.data)
}

/// Translate `ClientboundUpdateAdvancementsPacket` (`767: 0x74 -> 777: 133`).
///
/// Protocol `777` wire deltas verified against `advancements.rs` and `server-26.3.jar`:
/// - `DisplayInfo.icon` switched from `Slot` (`count, item, patch`) to `ItemStackTemplate`
///   (`item, count, patch`) via [`item::translate_slot_to_template_767_to_777`].
/// - `DisplayInfo.(x, y)` moved out of `DisplayInfo` to the end of `PositionedAdvancement`
///   (immediately after `sends_telemetry_event`), defaulting to `(0.0, 0.0)` when `display` is absent.
/// - Trailing `show_advancements: bool` was added (`!reset`: suppress toast storms on full resets,
///   show toasts on incremental updates).
///
/// Safety for modded icons:
/// - If an icon has `count <= 0` (invalid for `ItemStackTemplate`), it falls back to `1× stone`
///   while preserving stream alignment.
/// - If an icon contains an unmapped `767` component (`synced == false`), stream alignment inside
///   the un-length-prefixed `767` patch is lost; that entry is dropped and the packet is cleanly
///   finalized with all prior valid entries, empty `removed`/`progress`, and `show = false` so one
///   modded icon never breaks packet framing or disconnects the client.
pub fn translate_update_advancements_767_to_777(
    payload: &[u8],
    remap: &RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let reset = r.bool()?;
    let added_count = r.count(r.remaining())?;

    let mut added_entries: Vec<Vec<u8>> = Vec::with_capacity(added_count.min(1024));
    let mut stream_synced = true;

    for _ in 0..added_count {
        let mut entry = Writer::with_capacity(128);
        entry.string(&r.string(MAX_STRING_LEN)?); // advancement id

        let has_parent = r.bool()?;
        entry.bool(has_parent);
        if has_parent {
            entry.string(&r.string(MAX_STRING_LEN)?);
        }

        let has_display = r.bool()?;
        entry.bool(has_display);
        let (x, y) = if has_display {
            text::translate_text_component_767_to_777(&mut r, &mut entry)?; // title
            text::translate_text_component_767_to_777(&mut r, &mut entry)?; // description

            // Check for empty/invalid icon count without advancing `r` until verified.
            let mut peek = r.clone();
            if peek.varint()? <= 0 {
                r = peek;
                entry.varint(FALLBACK_ICON_ITEM_777);
                entry.varint(1);
                entry.varint(0); // added components
                entry.varint(0); // removed components
            } else {
                let mut icon_out = Writer::with_capacity(16);
                let icon_synced =
                    item::translate_slot_to_template_767_to_777(&mut r, &mut icon_out, remap, registry)?;
                if !icon_synced {
                    stream_synced = false;
                    break;
                }
                entry.bytes(&icon_out.data);
            }

            entry.varint(r.varint()?); // AdvancementType frame (0 task, 1 challenge, 2 goal)
            let flags = r.i32()?;
            entry.i32(flags);
            if flags & 1 != 0 {
                entry.string(&r.string(MAX_STRING_LEN)?); // background texture ident
            }
            (r.f32()?, r.f32()?)
        } else {
            (0.0, 0.0)
        };

        let groups = r.count(r.remaining())?;
        entry.varint(groups as i32);
        for _ in 0..groups {
            let criteria = r.count(r.remaining())?;
            entry.varint(criteria as i32);
            for _ in 0..criteria {
                entry.string(&r.string(MAX_STRING_LEN)?);
            }
        }

        entry.bool(r.bool()?); // sends_telemetry_event
        entry.f32(x);
        entry.f32(y);
        added_entries.push(entry.data);
    }

    let mut w = Writer::with_capacity(payload.len() + 64);
    w.bool(reset);
    w.varint(added_entries.len() as i32);
    for entry in &added_entries {
        w.bytes(entry);
    }

    if !stream_synced {
        w.varint(0); // removed
        w.varint(0); // progress
        w.bool(false); // show_advancements
        return Ok(w.data);
    }

    let removed_count = r.count(r.remaining())?;
    w.varint(removed_count as i32);
    for _ in 0..removed_count {
        w.string(&r.string(MAX_STRING_LEN)?);
    }

    let progress_count = r.count(r.remaining())?;
    w.varint(progress_count as i32);
    for _ in 0..progress_count {
        w.string(&r.string(MAX_STRING_LEN)?); // advancement id
        let criteria_count = r.count(r.remaining())?;
        w.varint(criteria_count as i32);
        for _ in 0..criteria_count {
            w.string(&r.string(MAX_STRING_LEN)?); // criterion id
            let achieved = r.bool()?;
            w.bool(achieved);
            if achieved {
                w.i64(r.i64()?); // epoch millis
            }
        }
    }

    w.bool(!reset); // show_advancements
    Ok(w.data)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::wire::{read_nbt_value, write_nbt_value, NbtValue};

    fn s(v: &str) -> NbtValue {
        NbtValue::String(v.to_owned())
    }

    fn compound<const N: usize>(entries: [(&str, NbtValue); N]) -> NbtValue {
        let mut map = BTreeMap::new();
        for (k, v) in entries {
            map.insert(k.to_owned(), v);
        }
        NbtValue::Compound(map)
    }

    fn legacy_click(label: &str, cmd: &str) -> NbtValue {
        compound([
            ("text", s(label)),
            (
                "clickEvent",
                compound([("action", s("run_command")), ("value", s(cmd))]),
            ),
        ])
    }

    fn expected_click(label: &str, cmd: &str) -> NbtValue {
        compound([
            ("text", s(label)),
            (
                "click_event",
                compound([("action", s("run_command")), ("command", s(cmd))]),
            ),
        ])
    }

    #[test]
    fn damage_event_forwards_fields_with_and_without_position() {
        let mut with_pos = Writer::new();
        with_pos.varint(42);
        with_pos.varint(31); // dynamic minecraft:damage_type ID
        with_pos.varint(10); // cause entity 9
        with_pos.varint(0); // no direct entity
        with_pos.bool(true);
        with_pos.f64(1.5);
        with_pos.f64(-2.25);
        with_pos.f64(99.0);

        let out = translate_damage_event_767_to_777(&with_pos.data).unwrap();
        assert_eq!(out, with_pos.data);

        let mut no_pos = Writer::new();
        no_pos.varint(7);
        no_pos.varint(0);
        no_pos.varint(0);
        no_pos.varint(0);
        no_pos.bool(false);
        assert_eq!(
            translate_damage_event_767_to_777(&no_pos.data).unwrap(),
            no_pos.data
        );

        assert!(translate_damage_event_767_to_777(&with_pos.data[..with_pos.data.len() - 4]).is_err());
    }

    #[test]
    fn boss_event_translates_all_six_actions() {
        let id: u128 = 0x0123_4567_89AB_CDEF_FEDC_BA98_7654_3210;

        // Action 0: ADD
        let mut add = Writer::new();
        add.uuid(id);
        add.varint(0);
        write_nbt_value(&mut add, &legacy_click("Wither", "/boss"));
        add.f32(0.75);
        add.varint(5); // purple
        add.varint(2); // notched_10
        add.u8(0x05); // darken | fog
        let out = translate_boss_event_767_to_777(&add.data).unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.uuid().unwrap(), id);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(read_nbt_value(&mut r).unwrap(), expected_click("Wither", "/boss"));
        assert_eq!(r.f32().unwrap(), 0.75);
        assert_eq!(r.varint().unwrap(), 5);
        assert_eq!(r.varint().unwrap(), 2);
        assert_eq!(r.u8().unwrap(), 0x05);
        assert_eq!(r.remaining(), 0);

        // Action 1: REMOVE
        let mut rem = Writer::new();
        rem.uuid(id);
        rem.varint(1);
        assert_eq!(translate_boss_event_767_to_777(&rem.data).unwrap(), rem.data);

        // Action 2: UPDATE_PROGRESS
        let mut prog = Writer::new();
        prog.uuid(id);
        prog.varint(2);
        prog.f32(0.25);
        assert_eq!(translate_boss_event_767_to_777(&prog.data).unwrap(), prog.data);

        // Action 3: UPDATE_NAME
        let mut name = Writer::new();
        name.uuid(id);
        name.varint(3);
        write_nbt_value(&mut name, &legacy_click("Phase 2", "/info"));
        let out = translate_boss_event_767_to_777(&name.data).unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.uuid().unwrap(), id);
        assert_eq!(r.varint().unwrap(), 3);
        assert_eq!(read_nbt_value(&mut r).unwrap(), expected_click("Phase 2", "/info"));
        assert_eq!(r.remaining(), 0);

        // Action 4: UPDATE_STYLE
        let mut style = Writer::new();
        style.uuid(id);
        style.varint(4);
        style.varint(2);
        style.varint(4);
        assert_eq!(
            translate_boss_event_767_to_777(&style.data).unwrap(),
            style.data
        );

        // Action 5: UPDATE_PROPERTIES
        let mut props = Writer::new();
        props.uuid(id);
        props.varint(5);
        props.u8(0x03);
        assert_eq!(
            translate_boss_event_767_to_777(&props.data).unwrap(),
            props.data
        );

        // Unknown action
        let mut bad = Writer::new();
        bad.uuid(id);
        bad.varint(6);
        assert_eq!(
            translate_boss_event_767_to_777(&bad.data),
            Err(WireError::LimitExceeded("unknown boss event operation"))
        );
    }

    #[test]
    fn title_packets_translate_correctly() {
        let mut title = Writer::new();
        write_nbt_value(&mut title, &legacy_click("Victory", "/win"));
        let out = translate_set_title_text_767_to_777(&title.data).unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(read_nbt_value(&mut r).unwrap(), expected_click("Victory", "/win"));
        assert_eq!(r.remaining(), 0);

        let mut anim = Writer::new();
        anim.i32(10);
        anim.i32(70);
        anim.i32(20);
        assert_eq!(
            translate_set_titles_animation_767_to_777(&anim.data).unwrap(),
            anim.data
        );

        assert_eq!(translate_clear_titles_767_to_777(&[1]).unwrap(), vec![1]);
        assert_eq!(translate_clear_titles_767_to_777(&[0]).unwrap(), vec![0]);
        assert!(translate_clear_titles_767_to_777(&[]).is_err());
    }

    #[test]
    fn map_item_data_translates_decorations_and_color_patch() {
        let mut w = Writer::new();
        w.varint(99);
        w.i8(2);
        w.bool(true);
        w.bool(true); // has decorations
        w.varint(2);
        // Decoration 0: banner_red (24) with legacy clickEvent name
        w.varint(24);
        w.i8(-12);
        w.i8(34);
        w.i8(8);
        w.bool(true);
        write_nbt_value(&mut w, &legacy_click("Base", "/home"));
        // Decoration 1: trial_chambers (34) without name
        w.varint(34);
        w.i8(50);
        w.i8(-60);
        w.i8(0);
        w.bool(false);
        // Color patch: 2x3 at (4, 5)
        w.u8(2);
        w.u8(3);
        w.u8(4);
        w.u8(5);
        w.byte_array(&[10, 20, 30, 40, 50, 60]);

        let out = translate_map_item_data_767_to_777(&w.data).unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), 99);
        assert_eq!(r.i8().unwrap(), 2);
        assert!(r.bool().unwrap());
        assert!(r.bool().unwrap());
        assert_eq!(r.varint().unwrap(), 2);
        assert_eq!(r.varint().unwrap(), 24);
        assert_eq!(r.i8().unwrap(), -12);
        assert_eq!(r.i8().unwrap(), 34);
        assert_eq!(r.i8().unwrap(), 8);
        assert!(r.bool().unwrap());
        assert_eq!(read_nbt_value(&mut r).unwrap(), expected_click("Base", "/home"));
        assert_eq!(r.varint().unwrap(), 34);
        assert_eq!(r.i8().unwrap(), 50);
        assert_eq!(r.i8().unwrap(), -60);
        assert_eq!(r.i8().unwrap(), 0);
        assert!(!r.bool().unwrap());
        assert_eq!(r.u8().unwrap(), 2);
        assert_eq!(r.u8().unwrap(), 3);
        assert_eq!(r.u8().unwrap(), 4);
        assert_eq!(r.u8().unwrap(), 5);
        assert_eq!(r.byte_array(16).unwrap(), vec![10, 20, 30, 40, 50, 60]);
        assert_eq!(r.remaining(), 0);

        // No decorations, empty patch
        let mut empty = Writer::new();
        empty.varint(5);
        empty.i8(0);
        empty.bool(false);
        empty.bool(false);
        empty.u8(0);
        assert_eq!(
            translate_map_item_data_767_to_777(&empty.data).unwrap(),
            empty.data
        );
    }

    #[test]
    fn add_experience_orb_emits_add_entity_and_data_value_metadata() {
        let mut w = Writer::new();
        w.varint(321);
        w.f64(12.5);
        w.f64(64.0);
        w.f64(-8.25);
        w.i16(1395);

        let packets = translate_add_experience_orb_767_to_777(&w.data).unwrap();
        assert_eq!(packets.len(), 2);

        let (add_id, add_bytes) = &packets[0];
        assert_eq!(*add_id, ids_777::clientbound::ADD_ENTITY);
        let mut r = Reader::new(add_bytes);
        assert_eq!(r.varint().unwrap(), 321);
        assert_eq!(r.uuid().unwrap(), experience_orb_uuid(321));
        assert_eq!(r.varint().unwrap(), ENTITY_777_EXPERIENCE_ORB);
        assert_eq!(r.f64().unwrap(), 12.5);
        assert_eq!(r.f64().unwrap(), 64.0);
        assert_eq!(r.f64().unwrap(), -8.25);
        assert_eq!(r.u8().unwrap(), 0); // zero LpVec3
        assert_eq!(r.u8().unwrap(), 0); // pitch
        assert_eq!(r.u8().unwrap(), 0); // yaw
        assert_eq!(r.u8().unwrap(), 0); // head_yaw
        assert_eq!(r.varint().unwrap(), 0); // data
        assert_eq!(r.remaining(), 0);

        let (meta_id, meta_bytes) = &packets[1];
        assert_eq!(*meta_id, ids_777::clientbound::SET_ENTITY_DATA);
        let mut r = Reader::new(meta_bytes);
        assert_eq!(r.varint().unwrap(), 321);
        assert_eq!(r.u8().unwrap(), 8); // ExperienceOrbC::DATA_VALUE
        assert_eq!(r.varint().unwrap(), 1); // INT (VarInt)
        assert_eq!(r.varint().unwrap(), 1395);
        assert_eq!(r.u8().unwrap(), 0xFF);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn scoreboard_display_objective_score_and_reset_translate() {
        // SET_DISPLAY_OBJECTIVE
        let mut disp = Writer::new();
        disp.varint(1); // sidebar
        disp.string("kills");
        assert_eq!(
            translate_set_display_objective_767_to_777(&disp.data).unwrap(),
            disp.data
        );

        // SET_OBJECTIVE add with styled NumberFormat (rewrites clickEvent & strips unknown key)
        let mut obj = Writer::new();
        obj.string("kills");
        obj.i8(0);
        write_nbt_value(&mut obj, &legacy_click("Kills", "/top"));
        obj.varint(1); // hearts
        obj.bool(true);
        obj.varint(1); // styled
        write_nbt_value(
            &mut obj,
            &compound([
                ("color", s("red")),
                ("unknown_key", s("drop_me")),
                (
                    "clickEvent",
                    compound([("action", s("run_command")), ("value", s("/fmt"))]),
                ),
            ]),
        );
        let out = translate_set_objective_767_to_777(&obj.data).unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.string(MAX_STRING_LEN).unwrap(), "kills");
        assert_eq!(r.i8().unwrap(), 0);
        assert_eq!(read_nbt_value(&mut r).unwrap(), expected_click("Kills", "/top"));
        assert_eq!(r.varint().unwrap(), 1);
        assert!(r.bool().unwrap());
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(
            read_nbt_value(&mut r).unwrap(),
            compound([
                ("color", s("red")),
                (
                    "click_event",
                    compound([("action", s("run_command")), ("command", s("/fmt"))]),
                ),
            ])
        );
        assert_eq!(r.remaining(), 0);

        // SET_OBJECTIVE remove
        let mut obj_rem = Writer::new();
        obj_rem.string("kills");
        obj_rem.i8(1);
        assert_eq!(
            translate_set_objective_767_to_777(&obj_rem.data).unwrap(),
            obj_rem.data
        );

        // SET_SCORE with fixed NumberFormat
        let mut score = Writer::new();
        score.string("Steve");
        score.string("kills");
        score.varint(-3);
        score.bool(true);
        write_nbt_value(&mut score, &legacy_click("S", "/p"));
        score.bool(true);
        score.varint(2); // fixed
        write_nbt_value(&mut score, &legacy_click("10+", "/s"));
        let out = translate_set_score_767_to_777(&score.data).unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.string(MAX_STRING_LEN).unwrap(), "Steve");
        assert_eq!(r.string(MAX_STRING_LEN).unwrap(), "kills");
        assert_eq!(r.varint().unwrap(), -3);
        assert!(r.bool().unwrap());
        assert_eq!(read_nbt_value(&mut r).unwrap(), expected_click("S", "/p"));
        assert!(r.bool().unwrap());
        assert_eq!(r.varint().unwrap(), 2);
        assert_eq!(read_nbt_value(&mut r).unwrap(), expected_click("10+", "/s"));
        assert_eq!(r.remaining(), 0);

        // SET_SCORE with blank NumberFormat & no display
        let mut score_blank = Writer::new();
        score_blank.string("Alex");
        score_blank.string("kills");
        score_blank.varint(5);
        score_blank.bool(false);
        score_blank.bool(true);
        score_blank.varint(0); // blank
        assert_eq!(
            translate_set_score_767_to_777(&score_blank.data).unwrap(),
            score_blank.data
        );

        // RESET_SCORE with and without objective
        let mut rs1 = Writer::new();
        rs1.string("Steve");
        rs1.bool(true);
        rs1.string("kills");
        assert_eq!(translate_reset_score_767_to_777(&rs1.data).unwrap(), rs1.data);

        let mut rs2 = Writer::new();
        rs2.string("Steve");
        rs2.bool(false);
        assert_eq!(translate_reset_score_767_to_777(&rs2.data).unwrap(), rs2.data);
    }

    #[test]
    fn set_player_team_reorders_fields_maps_enums_and_optional_color() {
        // Method 0: ADD with color = 12 (RED)
        let mut w = Writer::new();
        w.string("red");
        w.i8(0);
        write_nbt_value(&mut w, &legacy_click("Red Team", "/team"));
        w.i8(3); // options: friendly_fire | see_friendly_invisibles
        w.string("hideForOtherTeams");
        w.string("pushOwnTeam");
        w.varint(12); // RED
        write_nbt_value(&mut w, &legacy_click("[R] ", "/pre"));
        write_nbt_value(&mut w, &s(" !"));
        w.varint(2);
        w.string("Steve");
        w.string("Alex");

        let out = translate_set_player_team_767_to_777(&w.data).unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.string(MAX_STRING_LEN).unwrap(), "red");
        assert_eq!(r.i8().unwrap(), 0);
        assert_eq!(
            read_nbt_value(&mut r).unwrap(),
            expected_click("Red Team", "/team")
        );
        assert_eq!(read_nbt_value(&mut r).unwrap(), expected_click("[R] ", "/pre"));
        assert_eq!(read_nbt_value(&mut r).unwrap(), s(" !"));
        assert_eq!(r.varint().unwrap(), 2); // hideForOtherTeams
        assert_eq!(r.varint().unwrap(), 3); // pushOwnTeam
        assert!(r.bool().unwrap()); // Some(color)
        assert_eq!(r.varint().unwrap(), 12);
        assert_eq!(r.i8().unwrap(), 3); // options last
        assert_eq!(r.varint().unwrap(), 2);
        assert_eq!(r.string(MAX_STRING_LEN).unwrap(), "Steve");
        assert_eq!(r.string(MAX_STRING_LEN).unwrap(), "Alex");
        assert_eq!(r.remaining(), 0);

        // Method 2: MODIFY with RESET (21 -> None) and unknown enum strings (-> 0)
        let mut mod_p = Writer::new();
        mod_p.string("plain");
        mod_p.i8(2);
        write_nbt_value(&mut mod_p, &s("Plain"));
        mod_p.i8(0);
        mod_p.string("custom_unknown");
        mod_p.string("never");
        mod_p.varint(21); // ChatFormatting.RESET -> None
        write_nbt_value(&mut mod_p, &s(""));
        write_nbt_value(&mut mod_p, &s(""));

        let out = translate_set_player_team_767_to_777(&mod_p.data).unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.string(MAX_STRING_LEN).unwrap(), "plain");
        assert_eq!(r.i8().unwrap(), 2);
        assert_eq!(read_nbt_value(&mut r).unwrap(), s("Plain"));
        assert_eq!(read_nbt_value(&mut r).unwrap(), s(""));
        assert_eq!(read_nbt_value(&mut r).unwrap(), s(""));
        assert_eq!(r.varint().unwrap(), 0); // fallback ALWAYS
        assert_eq!(r.varint().unwrap(), 1); // never
        assert!(!r.bool().unwrap()); // None
        assert_eq!(r.i8().unwrap(), 0);
        assert_eq!(r.remaining(), 0);

        // Method 1 (REMOVE) and Method 3 (JOIN)
        let mut rem = Writer::new();
        rem.string("red");
        rem.i8(1);
        assert_eq!(translate_set_player_team_767_to_777(&rem.data).unwrap(), rem.data);

        let mut join = Writer::new();
        join.string("red");
        join.i8(3);
        join.varint(1);
        join.string("Notch");
        assert_eq!(
            translate_set_player_team_767_to_777(&join.data).unwrap(),
            join.data
        );
    }

    #[test]
    fn world_border_packets_translate_all_six_variants() {
        let mut init = Writer::new();
        init.f64(0.5);
        init.f64(-10.5);
        init.f64(60_000_000.0);
        init.f64(1000.0);
        init.varlong(5000);
        init.varint(29_999_984);
        init.varint(5);
        init.varint(15);
        assert_eq!(
            translate_initialize_border_767_to_777(&init.data).unwrap(),
            init.data
        );

        let mut center = Writer::new();
        center.f64(1.5);
        center.f64(-2.0);
        assert_eq!(
            translate_set_border_center_767_to_777(&center.data).unwrap(),
            center.data
        );

        let mut lerp = Writer::new();
        lerp.f64(10.0);
        lerp.f64(200.0);
        lerp.varlong(1200);
        assert_eq!(
            translate_set_border_lerp_size_767_to_777(&lerp.data).unwrap(),
            lerp.data
        );

        let mut size = Writer::new();
        size.f64(30.0);
        assert_eq!(
            translate_set_border_size_767_to_777(&size.data).unwrap(),
            size.data
        );

        let mut delay = Writer::new();
        delay.varint(300);
        assert_eq!(
            translate_set_border_warning_delay_767_to_777(&delay.data).unwrap(),
            delay.data
        );

        let mut dist = Writer::new();
        dist.varint(5);
        assert_eq!(
            translate_set_border_warning_distance_767_to_777(&dist.data).unwrap(),
            dist.data
        );
    }

    #[test]
    fn update_advancements_moves_coords_converts_icon_and_handles_unsynced_icon() {
        let remap = RemapTable::new();
        let reg = BridgeRegistry::new();

        // Full packet with reset = false (so show_advancements = true)
        let mut w = Writer::new();
        w.bool(false); // reset
        w.varint(2); // 2 added advancements

        // Advancement 0: with DisplayInfo, icon = chain (767: 356 -> 777: 473)
        w.string("minecraft:story/root");
        w.bool(false); // no parent
        w.bool(true); // has display
        write_nbt_value(&mut w, &legacy_click("Story", "/adv"));
        write_nbt_value(&mut w, &s("Begin"));
        // 767 Slot: count=1, item=356 (chain), added=0, removed=0
        w.varint(1);
        w.varint(356);
        w.varint(0);
        w.varint(0);
        w.varint(2); // goal
        w.i32(0b011); // has_background | show_toast
        w.string("minecraft:textures/gui/advancements/backgrounds/stone.png");
        w.f32(1.25); // x (inside DisplayInfo in 767)
        w.f32(-2.5); // y (inside DisplayInfo in 767)
        w.varint(1); // 1 requirement group
        w.varint(1);
        w.string("tick");
        w.bool(true); // telemetry

        // Advancement 1: without DisplayInfo (x, y default to 0.0, 0.0)
        w.string("minecraft:story/hidden");
        w.bool(true);
        w.string("minecraft:story/root");
        w.bool(false); // no display
        w.varint(0); // requirements
        w.bool(false); // telemetry

        // Removed
        w.varint(1);
        w.string("minecraft:story/old");

        // Progress
        w.varint(1);
        w.string("minecraft:story/root");
        w.varint(2);
        w.string("tick");
        w.bool(true);
        w.i64(1_792_216_800_000);
        w.string("other");
        w.bool(false);

        let out = translate_update_advancements_767_to_777(&w.data, &remap, &reg).unwrap();
        let mut r = Reader::new(&out);
        assert!(!r.bool().unwrap()); // reset
        assert_eq!(r.varint().unwrap(), 2);

        // Verify advancement 0
        assert_eq!(r.string(MAX_STRING_LEN).unwrap(), "minecraft:story/root");
        assert!(!r.bool().unwrap());
        assert!(r.bool().unwrap());
        assert_eq!(
            read_nbt_value(&mut r).unwrap(),
            expected_click("Story", "/adv")
        );
        assert_eq!(read_nbt_value(&mut r).unwrap(), s("Begin"));
        // 777 ItemStackTemplate: item=473 (iron_chain), count=1, added=0, removed=0
        assert_eq!(r.varint().unwrap(), 473);
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 2); // goal
        assert_eq!(r.i32().unwrap(), 0b011);
        assert_eq!(
            r.string(MAX_STRING_LEN).unwrap(),
            "minecraft:textures/gui/advancements/backgrounds/stone.png"
        );
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.string(MAX_STRING_LEN).unwrap(), "tick");
        assert!(r.bool().unwrap()); // telemetry
        assert_eq!(r.f32().unwrap(), 1.25); // x after telemetry in 777
        assert_eq!(r.f32().unwrap(), -2.5); // y after telemetry in 777

        // Verify advancement 1
        assert_eq!(r.string(MAX_STRING_LEN).unwrap(), "minecraft:story/hidden");
        assert!(r.bool().unwrap());
        assert_eq!(r.string(MAX_STRING_LEN).unwrap(), "minecraft:story/root");
        assert!(!r.bool().unwrap());
        assert_eq!(r.varint().unwrap(), 0);
        assert!(!r.bool().unwrap());
        assert_eq!(r.f32().unwrap(), 0.0);
        assert_eq!(r.f32().unwrap(), 0.0);

        // Verify removed, progress, trailing show_advancements
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.string(MAX_STRING_LEN).unwrap(), "minecraft:story/old");
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.string(MAX_STRING_LEN).unwrap(), "minecraft:story/root");
        assert_eq!(r.varint().unwrap(), 2);
        assert_eq!(r.string(MAX_STRING_LEN).unwrap(), "tick");
        assert!(r.bool().unwrap());
        assert_eq!(r.i64().unwrap(), 1_792_216_800_000);
        assert_eq!(r.string(MAX_STRING_LEN).unwrap(), "other");
        assert!(!r.bool().unwrap());
        assert!(r.bool().unwrap()); // show_advancements = !reset
        assert_eq!(r.remaining(), 0);

        // Unsynced modded icon component: keeps prior valid advancement and emits valid packet.
        let mut unsynced = Writer::new();
        unsynced.bool(true); // reset
        unsynced.varint(2);
        // Entry 0: valid diamond icon (767: 805 -> 777: 1012)
        unsynced.string("mod:first");
        unsynced.bool(false);
        unsynced.bool(true);
        write_nbt_value(&mut unsynced, &s("First"));
        write_nbt_value(&mut unsynced, &s("Desc"));
        unsynced.varint(1);
        unsynced.varint(805);
        unsynced.varint(0);
        unsynced.varint(0);
        unsynced.varint(0);
        unsynced.i32(0);
        unsynced.f32(0.0);
        unsynced.f32(0.0);
        unsynced.varint(0);
        unsynced.bool(false);
        // Entry 1: unknown 767 component id 999
        unsynced.string("mod:bad_icon");
        unsynced.bool(false);
        unsynced.bool(true);
        write_nbt_value(&mut unsynced, &s("Bad"));
        write_nbt_value(&mut unsynced, &s("Modded"));
        unsynced.varint(1);
        unsynced.varint(805);
        unsynced.varint(1); // 1 added component
        unsynced.varint(0);
        unsynced.varint(999); // unknown component
        unsynced.bytes(&[0xDE, 0xAD, 0xBE, 0xEF]);

        let out = translate_update_advancements_767_to_777(&unsynced.data, &remap, &reg).unwrap();
        let mut r = Reader::new(&out);
        assert!(r.bool().unwrap()); // reset
        assert_eq!(r.varint().unwrap(), 1); // only mod:first survived
        assert_eq!(r.string(MAX_STRING_LEN).unwrap(), "mod:first");
        assert!(!r.bool().unwrap());
        assert!(r.bool().unwrap());
        assert_eq!(read_nbt_value(&mut r).unwrap(), s("First"));
        assert_eq!(read_nbt_value(&mut r).unwrap(), s("Desc"));
        assert_eq!(r.varint().unwrap(), 1012); // diamond
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.i32().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);
        assert!(!r.bool().unwrap());
        assert_eq!(r.f32().unwrap(), 0.0);
        assert_eq!(r.f32().unwrap(), 0.0);
        assert_eq!(r.varint().unwrap(), 0); // removed
        assert_eq!(r.varint().unwrap(), 0); // progress
        assert!(!r.bool().unwrap()); // show_advancements = false
        assert_eq!(r.remaining(), 0);

        // Empty icon count (count == 0) falls back to 1x stone without losing alignment.
        let mut zero_icon = Writer::new();
        zero_icon.bool(true); // reset
        zero_icon.varint(1);
        zero_icon.string("mod:empty_icon");
        zero_icon.bool(false);
        zero_icon.bool(true);
        write_nbt_value(&mut zero_icon, &s("Empty"));
        write_nbt_value(&mut zero_icon, &s("Icon"));
        zero_icon.varint(0); // count = 0
        zero_icon.varint(0); // task
        zero_icon.i32(0);
        zero_icon.f32(3.0);
        zero_icon.f32(4.0);
        zero_icon.varint(0);
        zero_icon.bool(false);
        zero_icon.varint(0); // removed
        zero_icon.varint(0); // progress

        let out = translate_update_advancements_767_to_777(&zero_icon.data, &remap, &reg).unwrap();
        let mut r = Reader::new(&out);
        assert!(r.bool().unwrap());
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.string(MAX_STRING_LEN).unwrap(), "mod:empty_icon");
        assert!(!r.bool().unwrap());
        assert!(r.bool().unwrap());
        assert_eq!(read_nbt_value(&mut r).unwrap(), s("Empty"));
        assert_eq!(read_nbt_value(&mut r).unwrap(), s("Icon"));
        assert_eq!(r.varint().unwrap(), FALLBACK_ICON_ITEM_777);
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.i32().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);
        assert!(!r.bool().unwrap());
        assert_eq!(r.f32().unwrap(), 3.0);
        assert_eq!(r.f32().unwrap(), 4.0);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);
        assert!(!r.bool().unwrap()); // show_advancements = !reset
        assert_eq!(r.remaining(), 0);
    }
}
