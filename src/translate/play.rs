//! Play state (`767 <-> 777`) packet ID and wire format translation, custom Play payload
//! dispatch via [`crate::api`], and modded block/item/entity remapping through
//! [`crate::remap::RemapTable`].

use crate::api::{BridgeRegistry, PayloadAction, PayloadReply};
use crate::neoforge::{PayloadOutcome, CHANNEL_NEOFORGE_SPLIT};
use crate::remap::RemapTable;
use crate::translate::configuration::translate_client_information_777_to_767;
use crate::translate::{ConnectionTranslator, ProtocolState, TranslationActions};
use crate::wire::{read_nbt_heightmaps, read_nbt_raw, write_nbt_text, Reader, WireError, WireResult, Writer};

/// MC 1.21.1 (protocol 767) Clientbound Play packet IDs.
pub mod s2c_767 {
    pub const BUNDLE_DELIMITER: i32 = 0x00;
    pub const ADD_ENTITY: i32 = 0x01;
    pub const ANIMATE: i32 = 0x03;
    pub const BLOCK_CHANGED_ACK: i32 = 0x05;
    pub const BLOCK_DESTRUCTION: i32 = 0x06;
    pub const BLOCK_EVENT: i32 = 0x08;
    pub const BLOCK_UPDATE: i32 = 0x09;
    pub const CHANGE_DIFFICULTY: i32 = 0x0B;
    pub const CHUNK_BATCH_FINISHED: i32 = 0x0C;
    pub const CHUNK_BATCH_START: i32 = 0x0D;
    pub const CONTAINER_CLOSE: i32 = 0x12;
    pub const CONTAINER_SET_CONTENT: i32 = 0x13;
    pub const CONTAINER_SET_DATA: i32 = 0x14;
    pub const CONTAINER_SET_SLOT: i32 = 0x15;
    pub const CUSTOM_PAYLOAD: i32 = 0x19;
    pub const DISCONNECT: i32 = 0x1D;
    pub const ENTITY_EVENT: i32 = 0x1F;
    pub const FORGET_LEVEL_CHUNK: i32 = 0x21;
    pub const GAME_EVENT: i32 = 0x22;
    pub const HURT_ANIMATION: i32 = 0x24;
    pub const KEEP_ALIVE: i32 = 0x26;
    pub const LEVEL_CHUNK_WITH_LIGHT: i32 = 0x27;
    pub const LEVEL_EVENT: i32 = 0x28;
    pub const LIGHT_UPDATE: i32 = 0x2A;
    pub const LOGIN: i32 = 0x2B;
    pub const MOVE_ENTITY_POS: i32 = 0x2E;
    pub const MOVE_ENTITY_POS_ROT: i32 = 0x2F;
    pub const MOVE_ENTITY_ROT: i32 = 0x30;
    pub const OPEN_SIGN_EDITOR: i32 = 0x34;
    pub const PING: i32 = 0x35;
    pub const PONG_RESPONSE: i32 = 0x36;
    pub const PLAYER_ABILITIES: i32 = 0x38;
    pub const PLAYER_POSITION: i32 = 0x40;
    pub const REMOVE_ENTITIES: i32 = 0x42;
    pub const RESPAWN: i32 = 0x47;
    pub const ROTATE_HEAD: i32 = 0x48;
    pub const SECTION_BLOCKS_UPDATE: i32 = 0x49;
    pub const SET_ACTION_BAR_TEXT: i32 = 0x4C;
    pub const SET_CAMERA: i32 = 0x52;
    pub const SET_HELD_SLOT: i32 = 0x53;
    pub const SET_CHUNK_CACHE_CENTER: i32 = 0x54;
    pub const SET_CHUNK_CACHE_RADIUS: i32 = 0x55;
    pub const SET_DEFAULT_SPAWN_POSITION: i32 = 0x56;
    pub const SET_ENTITY_MOTION: i32 = 0x5A;
    pub const SET_EXPERIENCE: i32 = 0x5C;
    pub const SET_HEALTH: i32 = 0x5D;
    pub const SET_SIMULATION_DISTANCE: i32 = 0x63;
    pub const SET_TIME: i32 = 0x64;
    pub const START_CONFIGURATION: i32 = 0x69;
    pub const SYSTEM_CHAT: i32 = 0x6C;
    pub const TAB_LIST: i32 = 0x6D;
    pub const TAKE_ITEM_ENTITY: i32 = 0x6F;
    pub const TELEPORT_ENTITY: i32 = 0x70;
}

/// Sunrise 26.3 (protocol 777) Clientbound Play packet IDs (`sunrise-protocol/src/ids.rs`).
pub mod s2c_777 {
    pub const BUNDLE_DELIMITER: i32 = 0;
    pub const ADD_ENTITY: i32 = 1;
    pub const ANIMATE: i32 = 2;
    pub const BLOCK_CHANGED_ACK: i32 = 4;
    pub const BLOCK_DESTRUCTION: i32 = 5;
    pub const BLOCK_EVENT: i32 = 7;
    pub const BLOCK_UPDATE: i32 = 8;
    pub const CHANGE_DIFFICULTY: i32 = 10;
    pub const CHUNK_BATCH_FINISHED: i32 = 11;
    pub const CHUNK_BATCH_START: i32 = 12;
    pub const CONTAINER_CLOSE: i32 = 17;
    pub const CONTAINER_SET_CONTENT: i32 = 18;
    pub const CONTAINER_SET_DATA: i32 = 19;
    pub const CONTAINER_SET_SLOT: i32 = 20;
    pub const CUSTOM_PAYLOAD: i32 = 24;
    pub const DISCONNECT: i32 = 32;
    pub const ENTITY_EVENT: i32 = 34;
    pub const FORGET_LEVEL_CHUNK: i32 = 38;
    pub const GAME_EVENT: i32 = 39;
    pub const HURT_ANIMATION: i32 = 43;
    pub const KEEP_ALIVE: i32 = 45;
    pub const LEVEL_CHUNK_WITH_LIGHT: i32 = 46;
    pub const LEVEL_EVENT: i32 = 47;
    pub const LIGHT_UPDATE: i32 = 49;
    pub const LOGIN: i32 = 50;
    pub const MOVE_ENTITY_POS: i32 = 54;
    pub const MOVE_ENTITY_POS_ROT: i32 = 55;
    pub const MOVE_ENTITY_ROT: i32 = 57;
    pub const OPEN_SIGN_EDITOR: i32 = 61;
    pub const PING: i32 = 62;
    pub const PONG_RESPONSE: i32 = 63;
    pub const PLAYER_ABILITIES: i32 = 65;
    pub const PLAYER_POSITION: i32 = 73;
    pub const REMOVE_ENTITIES: i32 = 78;
    pub const RESPAWN: i32 = 84;
    pub const ROTATE_HEAD: i32 = 85;
    pub const SECTION_BLOCKS_UPDATE: i32 = 86;
    pub const SET_ACTION_BAR_TEXT: i32 = 89;
    pub const SET_CAMERA: i32 = 95;
    pub const SET_CHUNK_CACHE_CENTER: i32 = 96;
    pub const SET_CHUNK_CACHE_RADIUS: i32 = 97;
    pub const SET_DEFAULT_SPAWN_POSITION: i32 = 99;
    pub const SET_ENTITY_MOTION: i32 = 103;
    pub const SET_EXPERIENCE: i32 = 105;
    pub const SET_HEALTH: i32 = 106;
    pub const SET_HELD_SLOT: i32 = 107;
    pub const SET_SIMULATION_DISTANCE: i32 = 113;
    pub const SET_TIME: i32 = 115;
    pub const START_CONFIGURATION: i32 = 120;
    pub const SYSTEM_CHAT: i32 = 124;
    pub const TAB_LIST: i32 = 125;
    pub const TAKE_ITEM_ENTITY: i32 = 127;
    pub const TELEPORT_ENTITY: i32 = 128;
}

/// Sunrise 26.3 (protocol 777) Serverbound Play packet IDs (`sunrise-protocol/src/ids.rs`).
pub mod c2s_777 {
    pub const ACCEPT_TELEPORTATION: i32 = 0;
    pub const ATTACK: i32 = 1;
    pub const CHAT_ACK: i32 = 6;
    pub const CHAT_COMMAND: i32 = 7;
    pub const CHAT_COMMAND_SIGNED: i32 = 8;
    pub const CHAT: i32 = 9;
    pub const CHUNK_BATCH_RECEIVED: i32 = 11;
    pub const CLIENT_COMMAND: i32 = 12;
    pub const CLIENT_TICK_END: i32 = 13;
    pub const CLIENT_INFORMATION: i32 = 14;
    pub const CONFIGURATION_ACKNOWLEDGED: i32 = 16;
    pub const CONTAINER_CLOSE: i32 = 19;
    pub const CUSTOM_PAYLOAD: i32 = 22;
    pub const INTERACT: i32 = 26;
    pub const KEEP_ALIVE: i32 = 28;
    pub const MOVE_PLAYER_POS: i32 = 30;
    pub const MOVE_PLAYER_POS_ROT: i32 = 31;
    pub const MOVE_PLAYER_ROT: i32 = 32;
    pub const MOVE_PLAYER_STATUS_ONLY: i32 = 33;
    pub const PLAYER_ABILITIES: i32 = 40;
    pub const PLAYER_ACTION: i32 = 41;
    pub const PLAYER_COMMAND: i32 = 42;
    pub const PLAYER_INPUT: i32 = 43;
    pub const PLAYER_LOADED: i32 = 44;
    pub const PONG: i32 = 45;
    pub const PUNCH: i32 = 46;
    pub const SET_CARRIED_ITEM: i32 = 54;
    pub const USE_ITEM_ON: i32 = 66;
    pub const USE_ITEM: i32 = 67;
}

/// MC 1.21.1 (protocol 767) Serverbound Play packet IDs.
pub mod c2s_767 {
    pub const ACCEPT_TELEPORTATION: i32 = 0x00;
    pub const CHAT_ACK: i32 = 0x03;
    pub const CHAT_COMMAND: i32 = 0x04;
    pub const CHAT_COMMAND_SIGNED: i32 = 0x05;
    pub const CHAT: i32 = 0x06;
    pub const CHUNK_BATCH_RECEIVED: i32 = 0x08;
    pub const CLIENT_COMMAND: i32 = 0x09;
    pub const CLIENT_INFORMATION: i32 = 0x0A;
    pub const CONFIGURATION_ACKNOWLEDGED: i32 = 0x0C;
    pub const CONTAINER_CLOSE: i32 = 0x0F;
    pub const CUSTOM_PAYLOAD: i32 = 0x12;
    pub const INTERACT: i32 = 0x16;
    pub const KEEP_ALIVE: i32 = 0x18;
    pub const MOVE_PLAYER_POS: i32 = 0x1A;
    pub const MOVE_PLAYER_POS_ROT: i32 = 0x1B;
    pub const MOVE_PLAYER_ROT: i32 = 0x1C;
    pub const MOVE_PLAYER_STATUS_ONLY: i32 = 0x1D;
    pub const PLAYER_ABILITIES: i32 = 0x23;
    pub const PLAYER_ACTION: i32 = 0x24;
    pub const PLAYER_COMMAND: i32 = 0x25;
    pub const PONG: i32 = 0x27;
    pub const SET_CARRIED_ITEM: i32 = 0x2F;
    pub const SWING: i32 = 0x36;
    pub const USE_ITEM_ON: i32 = 0x38;
    pub const USE_ITEM: i32 = 0x39;
}

/// Translate C->S Play packets (`777 -> 767`).
pub fn translate_c2s(packet_id: i32, payload: &[u8]) -> WireResult<TranslationActions> {
    match packet_id {
        c2s_777::ACCEPT_TELEPORTATION => {
            // Sunrise 777 carries (id: VarInt, x: f64, y: f64, z: f64, yaw: f32, pitch: f32);
            // MC 1.21.1 (767) expects only (id: VarInt).
            let mut r = Reader::new(payload);
            let id = r.varint()?;
            let mut w = Writer::with_capacity(5);
            w.varint(id);
            Ok(TranslationActions::forward_one(
                c2s_767::ACCEPT_TELEPORTATION,
                w.data,
            ))
        }
        c2s_777::CHAT_ACK => Ok(TranslationActions::forward_one(
            c2s_767::CHAT_ACK,
            payload.to_vec(),
        )),
        c2s_777::CHAT_COMMAND => Ok(TranslationActions::forward_one(
            c2s_767::CHAT_COMMAND,
            payload.to_vec(),
        )),
        c2s_777::CHAT_COMMAND_SIGNED => {
            // Sunrise 777 LastSeenUpdate appends a 1-byte checksum absent in MC 1.21.1 (767).
            let stripped = strip_trailing_last_seen_checksum(payload)?;
            Ok(TranslationActions::forward_one(
                c2s_767::CHAT_COMMAND_SIGNED,
                stripped,
            ))
        }
        c2s_777::CHAT => {
            // Sunrise 777 LastSeenUpdate appends a 1-byte checksum absent in MC 1.21.1 (767).
            let stripped = strip_trailing_last_seen_checksum(payload)?;
            Ok(TranslationActions::forward_one(c2s_767::CHAT, stripped))
        }
        c2s_777::CHUNK_BATCH_RECEIVED => Ok(TranslationActions::forward_one(
            c2s_767::CHUNK_BATCH_RECEIVED,
            payload.to_vec(),
        )),
        c2s_777::CLIENT_COMMAND => Ok(TranslationActions::forward_one(
            c2s_767::CLIENT_COMMAND,
            payload.to_vec(),
        )),
        c2s_777::CLIENT_INFORMATION => {
            let translated = translate_client_information_777_to_767(payload)?;
            Ok(TranslationActions::forward_one(
                c2s_767::CLIENT_INFORMATION,
                translated,
            ))
        }
        c2s_777::CONFIGURATION_ACKNOWLEDGED => Ok(TranslationActions {
            forward: vec![(c2s_767::CONFIGURATION_ACKNOWLEDGED, Vec::new())],
            next_state: Some(ProtocolState::Configuration),
            ..TranslationActions::default()
        }),
        c2s_777::CONTAINER_CLOSE => Ok(TranslationActions::forward_one(
            c2s_767::CONTAINER_CLOSE,
            payload.to_vec(),
        )),
        c2s_777::CUSTOM_PAYLOAD => Ok(TranslationActions::forward_one(
            c2s_767::CUSTOM_PAYLOAD,
            payload.to_vec(),
        )),
        c2s_777::KEEP_ALIVE => Ok(TranslationActions::forward_one(
            c2s_767::KEEP_ALIVE,
            payload.to_vec(),
        )),
        c2s_777::MOVE_PLAYER_POS => {
            let out = translate_move_flags_to_bool(payload, 24)?;
            Ok(TranslationActions::forward_one(
                c2s_767::MOVE_PLAYER_POS,
                out,
            ))
        }
        c2s_777::MOVE_PLAYER_POS_ROT => {
            let out = translate_move_flags_to_bool(payload, 32)?;
            Ok(TranslationActions::forward_one(
                c2s_767::MOVE_PLAYER_POS_ROT,
                out,
            ))
        }
        c2s_777::MOVE_PLAYER_ROT => {
            let out = translate_move_flags_to_bool(payload, 8)?;
            Ok(TranslationActions::forward_one(
                c2s_767::MOVE_PLAYER_ROT,
                out,
            ))
        }
        c2s_777::MOVE_PLAYER_STATUS_ONLY => {
            let out = translate_move_flags_to_bool(payload, 0)?;
            Ok(TranslationActions::forward_one(
                c2s_767::MOVE_PLAYER_STATUS_ONLY,
                out,
            ))
        }
        c2s_777::PLAYER_ABILITIES => Ok(TranslationActions::forward_one(
            c2s_767::PLAYER_ABILITIES,
            payload.to_vec(),
        )),
        c2s_777::PLAYER_ACTION => {
            match translate_player_action_777_to_767(payload)? {
                Some(out) => Ok(TranslationActions::forward_one(c2s_767::PLAYER_ACTION, out)),
                None => Ok(TranslationActions::drop_packet()),
            }
        }
        c2s_777::PLAYER_COMMAND => {
            let out = translate_player_command_777_to_767(payload)?;
            Ok(TranslationActions::forward_one(
                c2s_767::PLAYER_COMMAND,
                out,
            ))
        }
        c2s_777::PONG => Ok(TranslationActions::forward_one(
            c2s_767::PONG,
            payload.to_vec(),
        )),
        c2s_777::SET_CARRIED_ITEM => Ok(TranslationActions::forward_one(
            c2s_767::SET_CARRIED_ITEM,
            payload.to_vec(),
        )),
        c2s_777::USE_ITEM_ON => {
            let out = translate_use_item_on_777_to_767(payload)?;
            Ok(TranslationActions::forward_one(c2s_767::USE_ITEM_ON, out))
        }
        c2s_777::USE_ITEM => Ok(TranslationActions::forward_one(
            c2s_767::USE_ITEM,
            payload.to_vec(),
        )),
        c2s_777::INTERACT => translate_interact_777_to_767(payload),
        // 777 swings the main hand with an empty `Punch`; 767 names the hand.
        c2s_777::PUNCH => Ok(TranslationActions::forward_one(c2s_767::SWING, vec![0])),
        c2s_777::CLIENT_TICK_END | c2s_777::PLAYER_LOADED => Ok(TranslationActions::drop_packet()),
        _ => Ok(TranslationActions::drop_packet()),
    }
}

/// Convert 777's trailing `flags: u8` (`bit 0 = on_ground`) to 767's `on_ground: bool`.
/// Strip the trailing 1-byte `LastSeenMessages.Update` checksum added after MC 1.21.1 (767).
fn strip_trailing_last_seen_checksum(payload: &[u8]) -> WireResult<Vec<u8>> {
    if payload.is_empty() {
        return Err(WireError::UnexpectedEof);
    }
    Ok(payload[..payload.len() - 1].to_vec())
}

/// Remap Sunrise 777 `ServerboundPlayerActionPacket` action ordinals to MC 1.21.1 (767):
/// 777 inserted `1 = CHANGE_DESTROY_DIRECTION` and appended `8 = STAB`, shifting `2..=7`
/// (`ABORT`, `STOP`, `DROP_ALL`, `DROP_ITEM`, `RELEASE_USE`, `SWAP_OFFHAND`) by +1.
fn translate_player_action_777_to_767(payload: &[u8]) -> WireResult<Option<Vec<u8>>> {
    let mut r = Reader::new(payload);
    let action_777 = r.varint()?;
    let action_767 = match action_777 {
        0 => 0,
        2..=7 => action_777 - 1,
        _ => return Ok(None),
    };
    let mut w = Writer::with_capacity(payload.len());
    w.varint(action_767);
    w.bytes(r.rest());
    Ok(Some(w.data))
}

/// Remap Sunrise 777 `ServerboundPlayerCommandPacket` action ordinals to MC 1.21.1 (767):
/// 767 had `0 = PRESS_SHIFT_KEY` and `1 = RELEASE_SHIFT_KEY`, shifting 777's `0..=6`
/// (`STOP_SLEEPING..=START_FALL_FLYING`) up by +2.
fn translate_player_command_777_to_767(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let entity_id = r.varint()?;
    let action_777 = r.varint()?;
    let data = r.varint()?;
    let mut w = Writer::with_capacity(payload.len());
    w.varint(entity_id);
    w.varint(action_777 + 2);
    w.varint(data);
    Ok(w.data)
}

/// `ServerboundInteractPacket.ActionType` ordinals of 767.
mod interact_767 {
    pub const INTERACT: i32 = 0;
    pub const ATTACK: i32 = 1;
    pub const INTERACT_AT: i32 = 2;
}

/// Bit 5 of 777's `ServerboundPlayerInputPacket` flags: the sneak key.
const INPUT_SHIFT: u8 = 1 << 5;

/// Translate the packets whose 767 form depends on whether the player sneaks. `None` leaves the
/// packet to [`translate_c2s`].
///
/// 777 sends the pressed keys in `PlayerInput`; 767 wants a `PlayerCommand` when the sneak key
/// changes. 767's attack also says whether the player sneaks, and the server takes the pose from it.
pub fn translate_sneaking_c2s(
    ctx: &mut ConnectionTranslator,
    packet_id: i32,
    payload: &[u8],
) -> WireResult<Option<TranslationActions>> {
    match packet_id {
        c2s_777::PLAYER_INPUT => {
            let sneaking = Reader::new(payload).u8()? & INPUT_SHIFT != 0;
            if sneaking == ctx.sneaking {
                return Ok(Some(TranslationActions::drop_packet()));
            }
            ctx.sneaking = sneaking;
            let mut w = Writer::with_capacity(7);
            w.varint(ctx.player_entity_id);
            w.varint(i32::from(!sneaking)); // 0 = PRESS_SHIFT_KEY, 1 = RELEASE_SHIFT_KEY
            w.varint(0);
            Ok(Some(TranslationActions::forward_one(
                c2s_767::PLAYER_COMMAND,
                w.data,
            )))
        }
        c2s_777::ATTACK => {
            let mut w = Writer::with_capacity(payload.len() + 2);
            w.varint(Reader::new(payload).varint()?);
            w.varint(interact_767::ATTACK);
            w.bool(ctx.sneaking);
            Ok(Some(TranslationActions::forward_one(
                c2s_767::INTERACT,
                w.data,
            )))
        }
        _ => Ok(None),
    }
}

/// Split 777's `Interact` into the two packets 767 has for it: `INTERACT_AT` with the point on the
/// entity (armor stands), then `INTERACT` (everything else).
fn translate_interact_777_to_767(payload: &[u8]) -> WireResult<TranslationActions> {
    let mut r = Reader::new(payload);
    let entity_id = r.varint()?;
    let hand = r.varint()?;
    let location = r.lp_vec3()?;
    let secondary = r.bool()?;

    let mut at = Writer::with_capacity(20);
    at.varint(entity_id);
    at.varint(interact_767::INTERACT_AT);
    for axis in location {
        at.f32(axis as f32);
    }
    at.varint(hand);
    at.bool(secondary);

    let mut plain = Writer::with_capacity(8);
    plain.varint(entity_id);
    plain.varint(interact_767::INTERACT);
    plain.varint(hand);
    plain.bool(secondary);
    Ok(TranslationActions {
        forward: vec![(c2s_767::INTERACT, at.data), (c2s_767::INTERACT, plain.data)],
        ..TranslationActions::default()
    })
}

/// Strip the `world_border: bool` field added to `ServerboundUseItemOnPacket` after 1.21.1 (767).
fn translate_use_item_on_777_to_767(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let hand = r.varint()?;
    let pos = r.bytes(8)?; // packed BlockPos (i64)
    let face = r.varint()?;
    let cursor = r.bytes(12)?; // 3 x f32
    let inside = r.bool()?;
    let _world_border = r.bool()?;
    let sequence = r.varint()?;
    let mut w = Writer::with_capacity(payload.len());
    w.varint(hand);
    w.bytes(pos);
    w.varint(face);
    w.bytes(cursor);
    w.bool(inside);
    w.varint(sequence);
    Ok(w.data)
}

fn translate_move_flags_to_bool(payload: &[u8], prefix_bytes: usize) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let prefix = r.bytes(prefix_bytes)?;
    let flags = r.u8()?;
    let mut w = Writer::with_capacity(prefix_bytes + 1);
    w.bytes(prefix);
    w.bool((flags & 0x01) != 0);
    Ok(w.data)
}

/// Translate S->C Play packets (`767 -> 777`), routing custom Play payloads and modded
/// block/item/entity IDs through [`BridgeRegistry`].
pub fn translate_s2c(
    ctx: &mut ConnectionTranslator,
    packet_id: i32,
    payload: &[u8],
    registry: &BridgeRegistry,
) -> WireResult<TranslationActions> {
    match packet_id {
        s2c_767::BUNDLE_DELIMITER => Ok(TranslationActions::forward_one(
            s2c_777::BUNDLE_DELIMITER,
            Vec::new(),
        )),
        s2c_767::LOGIN => {
            let (out, dim) = translate_login_767_to_777(payload)?;
            ctx.current_dimension = dim;
            ctx.player_entity_id = Reader::new(payload).i32()?;
            ctx.sneaking = false;
            Ok(TranslationActions::forward_one(s2c_777::LOGIN, out))
        }
        s2c_767::RESPAWN => {
            let (out, dim) = translate_respawn_767_to_777(payload)?;
            ctx.current_dimension = dim;
            // A respawn can make a new player on the server, which does not sneak yet.
            ctx.sneaking = false;
            Ok(TranslationActions::forward_one(s2c_777::RESPAWN, out))
        }
        s2c_767::LEVEL_CHUNK_WITH_LIGHT => {
            let out = translate_chunk_with_light_767_to_777(
                payload,
                ctx.section_count,
                ctx.block_global_bits,
                ctx.biome_global_bits,
                &ctx.remap,
                registry,
            )?;
            Ok(TranslationActions::forward_one(
                s2c_777::LEVEL_CHUNK_WITH_LIGHT,
                out,
            ))
        }
        s2c_767::BLOCK_UPDATE => {
            let out = translate_block_update_767_to_777(payload, &ctx.remap, registry)?;
            Ok(TranslationActions::forward_one(s2c_777::BLOCK_UPDATE, out))
        }
        s2c_767::SECTION_BLOCKS_UPDATE => {
            let out = translate_section_blocks_update_767_to_777(payload, &ctx.remap, registry)?;
            Ok(TranslationActions::forward_one(
                s2c_777::SECTION_BLOCKS_UPDATE,
                out,
            ))
        }
        s2c_767::ADD_ENTITY => {
            let out = translate_add_entity_767_to_777(payload, &ctx.remap, registry)?;
            Ok(TranslationActions::forward_one(s2c_777::ADD_ENTITY, out))
        }
        s2c_767::CONTAINER_SET_CONTENT => {
            let out = translate_container_set_content_767_to_777(payload, &ctx.remap, registry)?;
            Ok(TranslationActions::forward_one(
                s2c_777::CONTAINER_SET_CONTENT,
                out,
            ))
        }
        s2c_767::CONTAINER_SET_SLOT => {
            let out = translate_container_set_slot_767_to_777(payload, &ctx.remap, registry)?;
            Ok(TranslationActions::forward_one(
                s2c_777::CONTAINER_SET_SLOT,
                out,
            ))
        }
        s2c_767::CUSTOM_PAYLOAD => {
            let mut r = Reader::new(payload);
            let channel = r.string(32767)?;
            let data = r.rest();
            if channel == CHANNEL_NEOFORGE_SPLIT {
                match ctx.negotiator.feed_split_part(data)? {
                    PayloadOutcome::ReassembledPacket(raw) => {
                        let mut inner = Reader::new(&raw);
                        let inner_id = inner.varint()?;
                        return translate_s2c(ctx, inner_id, inner.rest(), registry);
                    }
                    _ => return Ok(TranslationActions::drop_packet()),
                }
            }

            let mut reply = PayloadReply::new();
            if let Some(action) =
                registry.dispatch_play_payload(&channel, &ctx.session, data, &mut reply)
            {
                let reply_packets = encode_c2s_play_replies(reply.into_packets());
                return match action {
                    PayloadAction::Handled => Ok(TranslationActions {
                        reply_to_sender: reply_packets,
                        ..TranslationActions::default()
                    }),
                    PayloadAction::PassThrough => Ok(TranslationActions {
                        forward: vec![(s2c_777::CUSTOM_PAYLOAD, payload.to_vec())],
                        reply_to_sender: reply_packets,
                        ..TranslationActions::default()
                    }),
                    PayloadAction::Disconnect(reason) => {
                        let mut w = Writer::new();
                        write_nbt_text(&mut w, &reason);
                        Ok(TranslationActions {
                            forward: vec![(s2c_777::DISCONNECT, w.data)],
                            reply_to_sender: reply_packets,
                            disconnect_reason: Some(reason),
                            ..TranslationActions::default()
                        })
                    }
                };
            }

            if channel == "minecraft:brand" {
                Ok(TranslationActions::forward_one(
                    s2c_777::CUSTOM_PAYLOAD,
                    payload.to_vec(),
                ))
            } else {
                Ok(TranslationActions::drop_packet())
            }
        }
        s2c_767::PLAYER_POSITION => {
            let out = translate_player_position_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                s2c_777::PLAYER_POSITION,
                out,
            ))
        }
        s2c_767::SET_DEFAULT_SPAWN_POSITION => {
            let out = translate_default_spawn_767_to_777(payload, &ctx.current_dimension)?;
            Ok(TranslationActions::forward_one(
                s2c_777::SET_DEFAULT_SPAWN_POSITION,
                out,
            ))
        }
        s2c_767::SET_TIME => {
            let out = translate_set_time_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(s2c_777::SET_TIME, out))
        }
        s2c_767::SET_ENTITY_MOTION => {
            let out = translate_set_entity_motion_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                s2c_777::SET_ENTITY_MOTION,
                out,
            ))
        }
        s2c_767::MOVE_ENTITY_POS => {
            let out = translate_move_entity_pos_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                s2c_777::MOVE_ENTITY_POS,
                out,
            ))
        }
        s2c_767::MOVE_ENTITY_POS_ROT => {
            let out = translate_move_entity_pos_rot_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                s2c_777::MOVE_ENTITY_POS_ROT,
                out,
            ))
        }
        s2c_767::MOVE_ENTITY_ROT => {
            let out = translate_move_entity_rot_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                s2c_777::MOVE_ENTITY_ROT,
                out,
            ))
        }
        s2c_767::TELEPORT_ENTITY => {
            let out = translate_teleport_entity_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                s2c_777::TELEPORT_ENTITY,
                out,
            ))
        }
        s2c_767::START_CONFIGURATION => Ok(TranslationActions {
            forward: vec![(s2c_777::START_CONFIGURATION, Vec::new())],
            next_state: Some(ProtocolState::Configuration),
            ..TranslationActions::default()
        }),
        s2c_767::KEEP_ALIVE => Ok(TranslationActions::forward_one(
            s2c_777::KEEP_ALIVE,
            payload.to_vec(),
        )),
        s2c_767::PING => Ok(TranslationActions::forward_one(
            s2c_777::PING,
            payload.to_vec(),
        )),
        s2c_767::PONG_RESPONSE => Ok(TranslationActions::forward_one(
            s2c_777::PONG_RESPONSE,
            payload.to_vec(),
        )),
        s2c_767::DISCONNECT => Ok(TranslationActions::forward_one(
            s2c_777::DISCONNECT,
            payload.to_vec(),
        )),
        s2c_767::SYSTEM_CHAT => Ok(TranslationActions::forward_one(
            s2c_777::SYSTEM_CHAT,
            payload.to_vec(),
        )),
        s2c_767::SET_ACTION_BAR_TEXT => Ok(TranslationActions::forward_one(
            s2c_777::SET_ACTION_BAR_TEXT,
            payload.to_vec(),
        )),
        s2c_767::TAB_LIST => Ok(TranslationActions::forward_one(
            s2c_777::TAB_LIST,
            payload.to_vec(),
        )),
        s2c_767::CHUNK_BATCH_START => Ok(TranslationActions::forward_one(
            s2c_777::CHUNK_BATCH_START,
            payload.to_vec(),
        )),
        s2c_767::CHUNK_BATCH_FINISHED => Ok(TranslationActions::forward_one(
            s2c_777::CHUNK_BATCH_FINISHED,
            payload.to_vec(),
        )),
        s2c_767::FORGET_LEVEL_CHUNK => Ok(TranslationActions::forward_one(
            s2c_777::FORGET_LEVEL_CHUNK,
            payload.to_vec(),
        )),
        s2c_767::LIGHT_UPDATE => {
            let out = translate_light_update_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(s2c_777::LIGHT_UPDATE, out))
        }
        s2c_767::SET_CHUNK_CACHE_CENTER => Ok(TranslationActions::forward_one(
            s2c_777::SET_CHUNK_CACHE_CENTER,
            payload.to_vec(),
        )),
        s2c_767::SET_CHUNK_CACHE_RADIUS => Ok(TranslationActions::forward_one(
            s2c_777::SET_CHUNK_CACHE_RADIUS,
            payload.to_vec(),
        )),
        s2c_767::SET_SIMULATION_DISTANCE => Ok(TranslationActions::forward_one(
            s2c_777::SET_SIMULATION_DISTANCE,
            payload.to_vec(),
        )),
        s2c_767::GAME_EVENT => Ok(TranslationActions::forward_one(
            s2c_777::GAME_EVENT,
            payload.to_vec(),
        )),
        s2c_767::CHANGE_DIFFICULTY => Ok(TranslationActions::forward_one(
            s2c_777::CHANGE_DIFFICULTY,
            payload.to_vec(),
        )),
        s2c_767::PLAYER_ABILITIES => Ok(TranslationActions::forward_one(
            s2c_777::PLAYER_ABILITIES,
            payload.to_vec(),
        )),
        s2c_767::SET_HEALTH => Ok(TranslationActions::forward_one(
            s2c_777::SET_HEALTH,
            payload.to_vec(),
        )),
        s2c_767::SET_EXPERIENCE => Ok(TranslationActions::forward_one(
            s2c_777::SET_EXPERIENCE,
            payload.to_vec(),
        )),
        s2c_767::SET_HELD_SLOT => Ok(TranslationActions::forward_one(
            s2c_777::SET_HELD_SLOT,
            payload.to_vec(),
        )),
        s2c_767::CONTAINER_CLOSE => Ok(TranslationActions::forward_one(
            s2c_777::CONTAINER_CLOSE,
            payload.to_vec(),
        )),
        s2c_767::CONTAINER_SET_DATA => Ok(TranslationActions::forward_one(
            s2c_777::CONTAINER_SET_DATA,
            payload.to_vec(),
        )),
        s2c_767::BLOCK_CHANGED_ACK => Ok(TranslationActions::forward_one(
            s2c_777::BLOCK_CHANGED_ACK,
            payload.to_vec(),
        )),
        s2c_767::BLOCK_DESTRUCTION => Ok(TranslationActions::forward_one(
            s2c_777::BLOCK_DESTRUCTION,
            payload.to_vec(),
        )),
        s2c_767::BLOCK_EVENT => Ok(TranslationActions::forward_one(
            s2c_777::BLOCK_EVENT,
            payload.to_vec(),
        )),
        s2c_767::LEVEL_EVENT => Ok(TranslationActions::forward_one(
            s2c_777::LEVEL_EVENT,
            payload.to_vec(),
        )),
        s2c_767::REMOVE_ENTITIES => Ok(TranslationActions::forward_one(
            s2c_777::REMOVE_ENTITIES,
            payload.to_vec(),
        )),
        s2c_767::ROTATE_HEAD => Ok(TranslationActions::forward_one(
            s2c_777::ROTATE_HEAD,
            payload.to_vec(),
        )),
        s2c_767::ANIMATE => Ok(TranslationActions::forward_one(
            s2c_777::ANIMATE,
            payload.to_vec(),
        )),
        s2c_767::ENTITY_EVENT => Ok(TranslationActions::forward_one(
            s2c_777::ENTITY_EVENT,
            payload.to_vec(),
        )),
        s2c_767::HURT_ANIMATION => Ok(TranslationActions::forward_one(
            s2c_777::HURT_ANIMATION,
            payload.to_vec(),
        )),
        s2c_767::SET_CAMERA => Ok(TranslationActions::forward_one(
            s2c_777::SET_CAMERA,
            payload.to_vec(),
        )),
        s2c_767::OPEN_SIGN_EDITOR => Ok(TranslationActions::forward_one(
            s2c_777::OPEN_SIGN_EDITOR,
            payload.to_vec(),
        )),
        s2c_767::TAKE_ITEM_ENTITY => Ok(TranslationActions::forward_one(
            s2c_777::TAKE_ITEM_ENTITY,
            payload.to_vec(),
        )),
        _ => Ok(TranslationActions::drop_packet()),
    }
}

fn encode_c2s_play_replies(replies: Vec<(String, Vec<u8>)>) -> Vec<(i32, Vec<u8>)> {
    replies
        .into_iter()
        .map(|(ch, body)| {
            let mut w = Writer::with_capacity(ch.len() + body.len() + 5);
            w.string(&ch);
            w.bytes(&body);
            (c2s_767::CUSTOM_PAYLOAD, w.data)
        })
        .collect()
}

fn translate_spawn_info(r: &mut Reader<'_>, w: &mut Writer) -> WireResult<String> {
    let dim_type = r.varint()?;
    let dimension = r.string(256)?;
    let seed = r.i64()?;
    let game_type = r.u8()?;
    let prev_game_type = r.i8()?;
    let is_debug = r.bool()?;
    let is_flat = r.bool()?;
    let has_death = r.bool()?;

    w.varint(dim_type);
    w.string(&dimension);
    w.i64(seed);
    // Sunrise 777 encodes `game_type` as VarInt and `previous_game_type` as OptVarInt
    // (0 = None, otherwise value + 1), whereas 767 uses u8 and i8 (-1 = None).
    w.varint(i32::from(game_type));
    if prev_game_type < 0 {
        w.varint(0);
    } else {
        w.varint(i32::from(prev_game_type) + 1);
    }
    w.bool(is_debug);
    w.bool(is_flat);
    w.bool(has_death);
    if has_death {
        let death_dim = r.string(256)?;
        let death_pos = r.i64()?;
        w.string(&death_dim);
        w.i64(death_pos);
    }
    let portal_cooldown = r.varint()?;
    w.varint(portal_cooldown);
    // Sunrise 777 appends `sea_level: VarInt` (absent in 767).
    w.varint(63);
    Ok(dimension)
}

/// Translate `Login` (JoinGame) from 767 to 777.
pub fn translate_login_767_to_777(payload: &[u8]) -> WireResult<(Vec<u8>, String)> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len() + 8);

    w.i32(r.i32()?); // entity_id
    w.bool(r.bool()?); // hardcore
    let level_count = r.count(256)?;
    w.varint(level_count as i32);
    for _ in 0..level_count {
        w.string(&r.string(256)?);
    }
    w.varint(r.varint()?); // max_players
    w.varint(r.varint()?); // chunk_radius
    w.varint(r.varint()?); // simulation_distance
    w.bool(r.bool()?); // reduced_debug_info
    w.bool(r.bool()?); // show_death_screen
    w.bool(r.bool()?); // do_limited_crafting

    let dimension = translate_spawn_info(&mut r, &mut w)?;
    // Sunrise 777 `Login` includes `online_mode: bool` right before `enforces_secure_chat`.
    w.bool(false);
    w.bool(r.bool()?); // enforces_secure_chat
    Ok((w.data, dimension))
}

/// Translate `Respawn` from 767 to 777.
pub fn translate_respawn_767_to_777(payload: &[u8]) -> WireResult<(Vec<u8>, String)> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len() + 8);
    let dimension = translate_spawn_info(&mut r, &mut w)?;
    w.u8(r.u8()?); // data_to_keep
    Ok((w.data, dimension))
}

/// Translate `LevelChunkWithLight` from 767 to 777, remapping modded block state IDs
/// through `remap` + `registry`.
pub fn translate_chunk_with_light_767_to_777(
    payload: &[u8],
    section_count: usize,
    block_global_bits: u8,
    biome_global_bits: u8,
    remap: &RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len() + 64);

    w.i32(r.i32()?); // chunk_x
    w.i32(r.i32()?); // chunk_z

    // 767 heightmaps: NBT compound -> 777 heightmaps: VarInt count + (type_id: VarInt, longs: LongArray).
    let heightmaps = read_nbt_heightmaps(&mut r)?;
    let mut mapped_hm = Vec::with_capacity(heightmaps.len());
    for (name, longs) in heightmaps {
        let hm_id = match name.as_str() {
            "WORLD_SURFACE_WG" => 0,
            "WORLD_SURFACE" => 1,
            "OCEAN_FLOOR_WG" => 2,
            "OCEAN_FLOOR" => 3,
            "MOTION_BLOCKING" => 4,
            "MOTION_BLOCKING_NO_LEAVES" => 5,
            _ => continue,
        };
        mapped_hm.push((hm_id, longs));
    }
    w.varint(mapped_hm.len() as i32);
    for (hm_id, longs) in mapped_hm {
        w.varint(hm_id);
        w.long_array(&longs);
    }

    // Chunk sections byte buffer.
    let raw_sections = r.byte_array(4 * 1024 * 1024)?;
    let translated_sections = translate_chunk_sections(
        &raw_sections,
        section_count,
        block_global_bits,
        biome_global_bits,
        remap,
        registry,
    )?;
    w.byte_array(&translated_sections);

    // Block entities (pass through).
    let be_count = r.count(65536)?;
    w.varint(be_count as i32);
    for _ in 0..be_count {
        w.u8(r.u8()?); // packed xz
        w.i16(r.i16()?); // y
        w.varint(r.varint()?); // type
        let nbt = read_nbt_raw(&mut r)?;
        w.bytes(nbt);
    }

    // Trailing light data: 767 BitSet (LongArray) -> 777 BitSet (ByteArray).
    translate_light_data_767_to_777(&mut r, &mut w)?;
    Ok(w.data)
}

/// Convert a 767 `BitSet` (`VarInt` count of big-endian `i64` longs, `BitSet.toLongArray()`)
/// into a 777 `BitSet` (`VarInt` count of little-endian `u8` bytes, `BitSet.toByteArray()`,
/// with trailing zero bytes trimmed).
fn translate_bitset_767_to_777(r: &mut Reader<'_>, w: &mut Writer) -> WireResult<()> {
    let longs = r.long_array(4096)?;
    let mut bytes = Vec::with_capacity(longs.len() * 8);
    for long in longs {
        bytes.extend_from_slice(&long.to_le_bytes());
    }
    let trimmed = bytes.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
    w.byte_array(&bytes[..trimmed]);
    Ok(())
}

/// Translate `ClientboundLightUpdatePacketData` (`767 -> 777`).
fn translate_light_data_767_to_777(r: &mut Reader<'_>, w: &mut Writer) -> WireResult<()> {
    translate_bitset_767_to_777(r, w)?; // sky_mask
    translate_bitset_767_to_777(r, w)?; // block_mask
    translate_bitset_767_to_777(r, w)?; // empty_sky_mask
    translate_bitset_767_to_777(r, w)?; // empty_block_mask
    // Sky and block 2048-byte light layers are wire-identical between 767 and 777.
    w.bytes(r.rest());
    Ok(())
}

/// Translate `LightUpdate` (`767 -> 777`).
pub fn translate_light_update_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len());
    w.varint(r.varint()?); // chunk_x
    w.varint(r.varint()?); // chunk_z
    translate_light_data_767_to_777(&mut r, &mut w)?;
    Ok(w.data)
}

fn translate_chunk_sections(
    raw: &[u8],
    section_count: usize,
    block_global_bits: u8,
    biome_global_bits: u8,
    remap: &RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(raw);
    let mut w = Writer::with_capacity(raw.len());
    for _ in 0..section_count {
        if r.remaining() == 0 {
            break;
        }
        w.i16(r.i16()?); // non-empty block count
        w.i16(0); // fluids count (added in 777 / 26.3)
        translate_paletted_767_to_777(&mut r, &mut w, 4096, 4, 8, block_global_bits, Some((remap, registry)))?;
        translate_paletted_767_to_777(&mut r, &mut w, 64, 1, 3, biome_global_bits, None)?;
    }
    Ok(w.data)
}

fn translate_paletted_767_to_777(
    r: &mut Reader<'_>,
    w: &mut Writer,
    entries: usize,
    min_indirect: u8,
    max_indirect: u8,
    global_bits: u8,
    block_remapper: Option<(&RemapTable, &BridgeRegistry)>,
) -> WireResult<()> {
    let bits = r.u8()?;
    if bits == 0 {
        w.u8(0);
        let single_val = r.varint()?;
        let mapped = match block_remapper {
            Some((remap, reg)) if single_val >= 0 => remap.remap_block_state(single_val as u32, reg) as i32,
            _ => single_val,
        };
        w.varint(mapped);
        // 767 has an explicit data-array length (0) after single-valued palette; 777 omits it.
        let data_len = r.count(4096)?;
        if data_len > 0 {
            let _ = r.fixed_longs(data_len)?;
        }
        return Ok(());
    }

    if bits <= max_indirect {
        w.u8(bits);
        let palette_len = r.count(65536)?;
        w.varint(palette_len as i32);
        for _ in 0..palette_len {
            let id = r.varint()?;
            let mapped = match block_remapper {
                Some((remap, reg)) if id >= 0 => remap.remap_block_state(id as u32, reg) as i32,
                _ => id,
            };
            w.varint(mapped);
        }

        let effective_bits = bits.max(min_indirect);
        let values_per_long = 64 / (effective_bits as usize);
        let expected_longs = entries.div_ceil(values_per_long);
        let data_len = r.count(65536)?;
        let longs = r.fixed_longs(data_len)?;

        // 777 omits the VarInt length prefix on paletted data arrays (length is computed from bits).
        for i in 0..expected_longs {
            w.i64(*longs.get(i).unwrap_or(&0));
        }
        return Ok(());
    }

    // Direct (global) palette: `bits > max_indirect`.
    if bits > 64 {
        return Err(WireError::LimitExceeded("paletted container bits > 64"));
    }

    let data_len = r.count(65536)?;
    let longs = r.fixed_longs(data_len)?;

    // For block sections, Sunrise 777 uses `global_bits` (16) and modded block state IDs must
    // be remapped into Sunrise's vanilla range. For biome sections, the synced biome registry
    // matches `RegistryData`, so `dst_bits` uses `global_bits.max(bits)` to avoid undersizing.
    let dst_bits = if block_remapper.is_some() {
        global_bits.max(max_indirect + 1)
    } else {
        global_bits.max(bits)
    };
    if dst_bits == 0 || dst_bits > 64 {
        return Err(WireError::LimitExceeded("invalid destination paletted bits"));
    }

    w.u8(dst_bits);
    let dst_values_per_long = 64 / (dst_bits as usize);
    let expected_longs = entries.div_ceil(dst_values_per_long);

    if block_remapper.is_none() && bits == dst_bits {
        for i in 0..expected_longs {
            w.i64(*longs.get(i).unwrap_or(&0));
        }
        return Ok(());
    }

    // Unpack at the server's `bits`, optionally remap block state IDs, and repack at `dst_bits`.
    let src_bits = bits as usize;
    let src_values_per_long = 64 / src_bits;
    let src_mask = if src_bits == 64 {
        u64::MAX
    } else {
        (1u64 << src_bits) - 1
    };

    let dst_bits_usize = dst_bits as usize;
    let dst_mask = if dst_bits_usize == 64 {
        u64::MAX
    } else {
        (1u64 << dst_bits_usize) - 1
    };

    let mut out_longs = vec![0u64; expected_longs];
    for idx in 0..entries {
        let src_long_idx = idx / src_values_per_long;
        let src_bit_offset = (idx % src_values_per_long) * src_bits;
        let raw_val = ((longs.get(src_long_idx).copied().unwrap_or(0) as u64) >> src_bit_offset)
            & src_mask;
        let mapped_val = match block_remapper {
            Some((remap, reg)) => u64::from(remap.remap_block_state(raw_val as u32, reg)),
            None => raw_val,
        };
        let dst_long_idx = idx / dst_values_per_long;
        let dst_bit_offset = (idx % dst_values_per_long) * dst_bits_usize;
        out_longs[dst_long_idx] |= (mapped_val & dst_mask) << dst_bit_offset;
    }

    for long in out_longs {
        w.i64(long as i64);
    }
    Ok(())
}

/// Translate `BlockUpdate` (`767 -> 777`), remapping modded block state IDs.
pub fn translate_block_update_767_to_777(
    payload: &[u8],
    remap: &RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let pos = r.i64()?;
    let state = r.varint()?;
    let mapped = if state >= 0 {
        remap.remap_block_state(state as u32, registry) as i32
    } else {
        state
    };
    let mut w = Writer::with_capacity(13);
    w.i64(pos);
    w.varint(mapped);
    Ok(w.data)
}

/// Translate `SectionBlocksUpdate` (`767 -> 777`), remapping modded block state IDs.
pub fn translate_section_blocks_update_767_to_777(
    payload: &[u8],
    remap: &RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let section_pos = r.i64()?;
    let count = r.count(4096)?;
    let mut w = Writer::with_capacity(payload.len());
    w.i64(section_pos);
    w.varint(count as i32);
    for _ in 0..count {
        let entry = r.varlong()? as u64;
        let local_pos = entry & 0xFFF;
        let state = (entry >> 12) as u32;
        let mapped = remap.remap_block_state(state, registry) as u64;
        w.varlong(((mapped << 12) | local_pos) as i64);
    }
    Ok(w.data)
}

/// Translate `AddEntity` (`767 -> 777`), remapping modded entity type IDs and converting
/// velocity to `LpVec3`.
pub fn translate_add_entity_767_to_777(
    payload: &[u8],
    remap: &RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let entity_id = r.varint()?;
    let uuid = r.uuid()?;
    let entity_type = r.varint()?;
    let mapped_type = remap.remap_entity(entity_type, registry);
    let x = r.f64()?;
    let y = r.f64()?;
    let z = r.f64()?;
    let pitch = r.u8()?;
    let yaw = r.u8()?;
    let head_yaw = r.u8()?;
    let data = r.varint()?;
    let vx = f64::from(r.i16()?) / 8000.0;
    let vy = f64::from(r.i16()?) / 8000.0;
    let vz = f64::from(r.i16()?) / 8000.0;

    let mut w = Writer::with_capacity(64);
    w.varint(entity_id);
    w.uuid(uuid);
    w.varint(mapped_type);
    w.f64(x);
    w.f64(y);
    w.f64(z);
    w.lp_vec3([vx, vy, vz]);
    w.u8(pitch);
    w.u8(yaw);
    w.u8(head_yaw);
    w.varint(data);
    Ok(w.data)
}

/// Translate `PlayerPosition` (`767 -> 777`: adds explicit delta velocity and puts teleport_id first).
pub fn translate_player_position_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let x = r.f64()?;
    let y = r.f64()?;
    let z = r.f64()?;
    let yaw = r.f32()?;
    let pitch = r.f32()?;
    let flags = r.u8()?;
    let teleport_id = r.varint()?;

    let mut w = Writer::with_capacity(64);
    w.varint(teleport_id);
    w.f64(x);
    w.f64(y);
    w.f64(z);
    w.f64(0.0); // dx
    w.f64(0.0); // dy
    w.f64(0.0); // dz
    w.f32(yaw);
    w.f32(pitch);
    w.i32(i32::from(flags));
    Ok(w.data)
}

/// Translate `SetDefaultSpawnPosition` (`767 -> 777`: adds dimension ID + pitch).
pub fn translate_default_spawn_767_to_777(
    payload: &[u8],
    dimension: &str,
) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let pos = r.i64()?;
    let angle = r.f32()?;
    let mut w = Writer::with_capacity(dimension.len() + 20);
    w.string(dimension);
    w.i64(pos);
    w.f32(angle);
    w.f32(0.0);
    Ok(w.data)
}

/// Translate `SetTime` (`767 -> 777`: `(game_time, day_time)` -> `{ game_time, clocks: List<ClockState> }`).
pub fn translate_set_time_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let game_time = r.i64()?;
    let day_time = r.i64()?;
    let tick_day_time = day_time >= 0;
    let total_ticks = day_time.unsigned_abs() as i64;
    let mut w = Writer::with_capacity(32);
    w.i64(game_time);
    w.varint(1); // 1 clock entry (overworld clock id 0)
    w.varint(0); // clock: VarInt
    w.varlong(total_ticks); // total_ticks: VarLong
    w.f32(0.0); // partial_tick: Float
    w.f32(if tick_day_time { 1.0 } else { 0.0 }); // rate: Float
    Ok(w.data)
}

/// Translate `SetEntityMotion` (`767 -> 777`: i16 fixed-point -> `LpVec3`).
pub fn translate_set_entity_motion_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let entity_id = r.varint()?;
    let vx = f64::from(r.i16()?) / 8000.0;
    let vy = f64::from(r.i16()?) / 8000.0;
    let vz = f64::from(r.i16()?) / 8000.0;
    let mut w = Writer::with_capacity(16);
    w.varint(entity_id);
    w.lp_vec3([vx, vy, vz]);
    Ok(w.data)
}

/// Translate `MoveEntityPos` (`767 -> 777`): packs `on_ground` into leading
/// `properties: VarInt` (`(steps << 1) | on_ground`, with `steps = 0` for `VecDelta::Linear`).
fn translate_move_entity_pos_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let id = r.varint()?;
    let (dx, dy, dz) = (r.i16()?, r.i16()?, r.i16()?);
    let on_ground = r.bool()?;
    let mut w = Writer::with_capacity(16);
    w.varint(id);
    w.varint(i32::from(on_ground));
    w.i16(dx);
    w.i16(dy);
    w.i16(dz);
    Ok(w.data)
}

/// Translate `MoveEntityPosRot` (`767 -> 777`): packs `on_ground` into leading
/// `properties: VarInt` (`(steps << 1) | on_ground`, with `steps = 0` for `VecDelta::Linear`).
fn translate_move_entity_pos_rot_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let id = r.varint()?;
    let (dx, dy, dz) = (r.i16()?, r.i16()?, r.i16()?);
    let (yaw, pitch) = (r.i8()?, r.i8()?);
    let on_ground = r.bool()?;
    let mut w = Writer::with_capacity(16);
    w.varint(id);
    w.varint(i32::from(on_ground));
    w.i16(dx);
    w.i16(dy);
    w.i16(dz);
    w.i8(yaw);
    w.i8(pitch);
    Ok(w.data)
}

/// Translate `MoveEntityRot` (`767 -> 777`): `on_ground` precedes `(yaw, pitch)` in 777.
fn translate_move_entity_rot_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let id = r.varint()?;
    let (yaw, pitch) = (r.i8()?, r.i8()?);
    let on_ground = r.bool()?;
    let mut w = Writer::with_capacity(12);
    w.varint(id);
    w.bool(on_ground);
    w.i8(yaw);
    w.i8(pitch);
    Ok(w.data)
}

fn translate_teleport_entity_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let entity_id = r.varint()?;
    let x = r.f64()?;
    let y = r.f64()?;
    let z = r.f64()?;
    let yaw = r.u8()?;
    let pitch = r.u8()?;
    let on_ground = r.bool()?;

    let mut w = Writer::with_capacity(64);
    w.varint(entity_id);
    w.f64(x);
    w.f64(y);
    w.f64(z);
    w.f64(0.0);
    w.f64(0.0);
    w.f64(0.0);
    w.f32(f32::from(yaw) * 360.0 / 256.0);
    w.f32(f32::from(pitch) * 360.0 / 256.0);
    w.i32(0); // relative flags
    w.bool(on_ground);
    Ok(w.data)
}

/// Translate `ContainerSetContent` (`767 -> 777`), remapping modded item IDs.
///
/// Because 1.21.1 (`767`) data component patches are not length-prefixed per slot (and modded
/// servers can emit custom component types), encountering a slot with `added > 0` components
/// consumes the remainder of the buffer and pads all remaining slots (plus the carried slot)
/// with empty `0` slots so multi-slot packets never trigger a fatal `UnexpectedEof`.
pub fn translate_container_set_content_767_to_777(
    payload: &[u8],
    remap: &RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let window_id = r.u8()?;
    let state_id = r.varint()?;
    let slot_count = r.count(256)?;

    let mut w = Writer::with_capacity(payload.len());
    w.varint(i32::from(window_id)); // 777 uses VarInt container_id
    w.varint(state_id);
    w.varint(slot_count as i32);
    let mut synced = true;
    for _ in 0..slot_count {
        if synced {
            synced = translate_slot_767_to_777(&mut r, &mut w, remap, registry)?;
        } else {
            w.varint(0);
        }
    }
    if synced {
        let _ = translate_slot_767_to_777(&mut r, &mut w, remap, registry)?; // carried item
    } else {
        w.varint(0);
    }
    Ok(w.data)
}

/// Translate `ContainerSetSlot` (`767 -> 777`), remapping modded item IDs.
pub fn translate_container_set_slot_767_to_777(
    payload: &[u8],
    remap: &RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let window_id = r.i8()?;
    let state_id = r.varint()?;
    let slot = r.i16()?;

    let mut w = Writer::with_capacity(payload.len() + 4);
    w.varint(i32::from(window_id)); // 777 uses VarInt container_id
    w.varint(state_id);
    w.i16(slot);
    let _ = translate_slot_767_to_777(&mut r, &mut w, remap, registry)?;
    Ok(w.data)
}

/// Translate one 767 slot into 777 format.
///
/// Returns `Ok(true)` if the reader remains aligned at the next slot boundary, or `Ok(false)`
/// if unskippable `added > 0` component patches forced draining the remaining buffer.
fn translate_slot_767_to_777(
    r: &mut Reader<'_>,
    w: &mut Writer,
    remap: &RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<bool> {
    let count = r.varint()?;
    if count <= 0 {
        w.varint(0);
        return Ok(true);
    }
    let item_id = r.varint()?;
    let mapped_item = remap.remap_item(item_id, registry);
    let added = r.count(256)?;
    let removed = r.count(256)?;

    w.varint(count);
    w.varint(mapped_item);
    // Strip 767-specific data component patches (component IDs differ across 1.21.1 and 26.3)
    // when emitting the clean 777 slot representation.
    w.varint(0);
    w.varint(0);
    if added == 0 {
        // Removed component patches are plain VarInt component type IDs, so we can skip them
        // cleanly and keep parsing subsequent slots in multi-slot packets.
        for _ in 0..removed {
            let _ = r.varint()?;
        }
        Ok(true)
    } else {
        // Added component payloads are unframed and may use modded DataComponentTypes; drain
        // the remainder and let multi-slot callers pad trailing slots with empty (0) entries.
        let _ = r.take_rest();
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{ChannelFlow, ChannelSpec};
    use crate::translate::UpstreamTarget;
    use std::sync::Arc;

    #[test]
    fn remaps_block_update_and_add_entity_and_container_slot() {
        let mut reg = BridgeRegistry::new();
        reg.register_block_mapper("create".into(), Arc::new(|_| Some(777)));
        reg.register_item_mapper("create".into(), Arc::new(|_| Some(888)));
        reg.register_entity_mapper("create".into(), Arc::new(|_| Some(99)));

        let mut remap = RemapTable::new();
        remap.record_block_state(30_000, "create:cogwheel".into());
        remap.record_item(2_000, "create:wrench".into());
        remap.record_entity(200, "create:contraption".into());

        // BlockUpdate
        let mut bw = Writer::new();
        bw.i64(0x0011_2233_4455_6677);
        bw.varint(30_000);
        let out = translate_block_update_767_to_777(&bw.data, &remap, &reg).unwrap();
        let mut br = Reader::new(&out);
        assert_eq!(br.i64().unwrap(), 0x0011_2233_4455_6677);
        assert_eq!(br.varint().unwrap(), 777);

        // AddEntity
        let mut ew = Writer::new();
        ew.varint(42);
        ew.uuid(0x1234);
        ew.varint(200);
        ew.f64(1.0);
        ew.f64(64.0);
        ew.f64(2.0);
        ew.u8(0);
        ew.u8(0);
        ew.u8(0);
        ew.varint(0);
        ew.i16(0);
        ew.i16(0);
        ew.i16(0);
        let eout = translate_add_entity_767_to_777(&ew.data, &remap, &reg).unwrap();
        let mut er = Reader::new(&eout);
        assert_eq!(er.varint().unwrap(), 42);
        assert_eq!(er.uuid().unwrap(), 0x1234);
        assert_eq!(er.varint().unwrap(), 99);

        // ContainerSetSlot
        let mut sw = Writer::new();
        sw.i8(0); // window
        sw.varint(1); // state
        sw.i16(5); // slot
        sw.varint(1); // count
        sw.varint(2_000); // modded item id
        sw.varint(0); // added components
        sw.varint(0); // removed components
        let sout = translate_container_set_slot_767_to_777(&sw.data, &remap, &reg).unwrap();
        let mut sr = Reader::new(&sout);
        assert_eq!(sr.varint().unwrap(), 0);
        assert_eq!(sr.varint().unwrap(), 1);
        assert_eq!(sr.i16().unwrap(), 5);
        assert_eq!(sr.varint().unwrap(), 1);
        assert_eq!(sr.varint().unwrap(), 888);
    }

    #[test]
    fn dispatches_play_custom_payload_and_returns_c2s_reply() {
        let mut reg = BridgeRegistry::new();
        reg.register_play_channel(
            ChannelSpec::new("nf_demo:echo", "1", ChannelFlow::Bidirectional, true),
            Arc::new(|_session, data, reply| {
                reply.send("nf_demo:echo_reply", data);
                PayloadAction::Handled
            }),
        );

        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        ctx.state = ProtocolState::Play;

        let mut pw = Writer::new();
        pw.string("nf_demo:echo");
        pw.bytes(b"ping-play");

        let actions = translate_s2c(&mut ctx, s2c_767::CUSTOM_PAYLOAD, &pw.data, &reg).unwrap();
        assert!(actions.forward.is_empty());
        assert_eq!(actions.reply_to_sender.len(), 1);
        assert_eq!(actions.reply_to_sender[0].0, c2s_767::CUSTOM_PAYLOAD);
        let mut rr = Reader::new(&actions.reply_to_sender[0].1);
        assert_eq!(rr.string(256).unwrap(), "nf_demo:echo_reply");
        assert_eq!(rr.rest(), b"ping-play");
    }

    #[test]
    fn translates_c2s_movement_flags_and_chat_packet_ids() {
        let mut mw = Writer::new();
        mw.f64(10.0);
        mw.f64(64.0);
        mw.f64(-5.0);
        mw.u8(0x03); // on_ground + horizontal_collision

        let m_act = translate_c2s(c2s_777::MOVE_PLAYER_POS, &mw.data).unwrap();
        assert_eq!(m_act.forward[0].0, c2s_767::MOVE_PLAYER_POS);
        assert_eq!(m_act.forward[0].1.len(), 25);
        assert_eq!(m_act.forward[0].1[24], 1);

        let chat = translate_c2s(c2s_777::CHAT, b"hello\x00").unwrap();
        assert_eq!(chat.forward, vec![(c2s_767::CHAT, b"hello".to_vec())]);
    }

    #[test]
    fn translates_login_spawn_info_and_set_time_for_777() {
        let mut lw = Writer::new();
        lw.i32(7); // entity_id
        lw.bool(false); // hardcore
        lw.varint(1);
        lw.string("minecraft:overworld");
        lw.varint(20); // max_players
        lw.varint(10); // chunk_radius
        lw.varint(10); // simulation_distance
        lw.bool(false); // reduced_debug_info
        lw.bool(true); // show_death_screen
        lw.bool(false); // do_limited_crafting
        // SpawnInfo (767)
        lw.varint(0); // dim_type
        lw.string("minecraft:overworld");
        lw.i64(12345); // seed
        lw.u8(1); // creative
        lw.i8(-1); // previous_game_type = None
        lw.bool(false); // debug
        lw.bool(false); // flat
        lw.bool(false); // has_death
        lw.varint(0); // portal_cooldown
        lw.bool(false); // enforces_secure_chat

        let (lout, dim) = translate_login_767_to_777(&lw.data).unwrap();
        assert_eq!(dim, "minecraft:overworld");
        let mut lr = Reader::new(&lout);
        assert_eq!(lr.i32().unwrap(), 7);
        assert!(!lr.bool().unwrap());
        assert_eq!(lr.varint().unwrap(), 1);
        assert_eq!(lr.string(256).unwrap(), "minecraft:overworld");
        assert_eq!(lr.varint().unwrap(), 20);
        assert_eq!(lr.varint().unwrap(), 10);
        assert_eq!(lr.varint().unwrap(), 10);
        assert!(!lr.bool().unwrap());
        assert!(lr.bool().unwrap());
        assert!(!lr.bool().unwrap());
        assert_eq!(lr.varint().unwrap(), 0);
        assert_eq!(lr.string(256).unwrap(), "minecraft:overworld");
        assert_eq!(lr.i64().unwrap(), 12345);
        assert_eq!(lr.varint().unwrap(), 1); // VarInt game_type
        assert_eq!(lr.varint().unwrap(), 0); // OptVarInt None
        assert!(!lr.bool().unwrap());
        assert!(!lr.bool().unwrap());
        assert!(!lr.bool().unwrap());
        assert_eq!(lr.varint().unwrap(), 0);
        assert_eq!(lr.varint().unwrap(), 63); // sea_level
        assert!(!lr.bool().unwrap()); // online_mode
        assert!(!lr.bool().unwrap()); // enforces_secure_chat
        assert_eq!(lr.remaining(), 0);

        // SetTime (767 -> 777 ClockState list)
        let mut tw = Writer::new();
        tw.i64(1000);
        tw.i64(-6000); // frozen day_time
        let tout = translate_set_time_767_to_777(&tw.data).unwrap();
        let mut tr = Reader::new(&tout);
        assert_eq!(tr.i64().unwrap(), 1000);
        assert_eq!(tr.varint().unwrap(), 1);
        assert_eq!(tr.varint().unwrap(), 0);
        assert_eq!(tr.varlong().unwrap(), 6000);
        assert_eq!(tr.f32().unwrap(), 0.0);
        assert_eq!(tr.f32().unwrap(), 0.0);
        assert_eq!(tr.remaining(), 0);
    }

    #[test]
    fn container_set_content_handles_removed_and_added_component_patches_without_eof() {
        let mut reg = BridgeRegistry::new();
        reg.register_item_mapper("create".into(), Arc::new(|_| Some(888)));
        let mut remap = RemapTable::new();
        remap.record_item(2_000, "create:wrench".into());

        // 4 inventory slots + 1 carried slot:
        // slot 0: plain modded item
        // slot 1: removed-only component patches (stays aligned!)
        // slot 2: plain item after removed-only slot (still translated!)
        // slot 3: added component patch with arbitrary modded bytes (drains rest, pads carried)
        let mut pw = Writer::new();
        pw.u8(0); // window_id
        pw.varint(7); // state_id
        pw.varint(4); // slot_count

        // slot 0
        pw.varint(1);
        pw.varint(2_000);
        pw.varint(0);
        pw.varint(0);

        // slot 1 (added = 0, removed = 2)
        pw.varint(3);
        pw.varint(10);
        pw.varint(0);
        pw.varint(2);
        pw.varint(12); // removed component id 1
        pw.varint(15); // removed component id 2

        // slot 2 (plain item)
        pw.varint(5);
        pw.varint(42);
        pw.varint(0);
        pw.varint(0);

        // slot 3 (added = 1, removed = 0 + arbitrary unframed payload + trailing carried slot)
        pw.varint(1);
        pw.varint(2_000);
        pw.varint(1);
        pw.varint(0);
        pw.bytes(&[0x03, 0xDE, 0xAD, 0xBE, 0xEF, 0x01, 0x02]);

        let out = translate_container_set_content_767_to_777(&pw.data, &remap, &reg).unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), 0); // window_id
        assert_eq!(r.varint().unwrap(), 7); // state_id
        assert_eq!(r.varint().unwrap(), 4); // slot_count

        // slot 0
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.varint().unwrap(), 888);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);

        // slot 1
        assert_eq!(r.varint().unwrap(), 3);
        assert_eq!(r.varint().unwrap(), 10);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);

        // slot 2 (survived after removed-only slot 1; vanilla item 42 maps to 69 in 26.3)
        assert_eq!(r.varint().unwrap(), 5);
        assert_eq!(r.varint().unwrap(), 69);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);

        // slot 3 (item emitted with stripped components)
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.varint().unwrap(), 888);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);

        // carried slot (padded empty)
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn direct_palette_biomes_and_modded_16bit_blocks_translate_without_desync() {
        let mut reg = BridgeRegistry::new();
        // Target a Sunrise 26.3 block state ID >= 32_768 to verify 16-bit direct packing does not truncate.
        reg.register_block_mapper("create".into(), Arc::new(|_| Some(35_724)));
        let mut remap = RemapTable::new();
        remap.record_block_state(35_000, "create:brass_casing".into());

        // Build 1 chunk section:
        // - Blocks: 16-bit direct palette (4 values/long -> 1024 longs) with vanilla 767 dandelion (2_075 -> 3_813)
        //   and modded id 35_000 (-> 35_724).
        // - Biomes: 7-bit direct palette (9 values/long -> 8 longs for 64 biomes) with biome ids 0..64.
        let mut sec = Writer::new();
        sec.i16(4096); // non-empty block count

        // Blocks direct palette (16 bits)
        sec.u8(16);
        let mut block_longs = vec![0u64; 1024];
        for idx in 0..4096usize {
            let val: u64 = if idx % 2 == 0 { 2_075 } else { 35_000 };
            block_longs[idx / 4] |= val << ((idx % 4) * 16);
        }
        sec.varint(block_longs.len() as i32);
        for l in &block_longs {
            sec.i64(*l as i64);
        }

        // Biomes direct palette (7 bits -> 64 / 7 = 9 values/long -> 8 longs)
        sec.u8(7);
        let mut biome_longs = vec![0u64; 8];
        for idx in 0..64usize {
            let val = (idx + 60) as u64; // > 64 biomes!
            biome_longs[idx / 9] |= val << ((idx % 9) * 7);
        }
        sec.varint(biome_longs.len() as i32);
        for l in &biome_longs {
            sec.i64(*l as i64);
        }

        let out = translate_chunk_sections(
            &sec.data,
            1,
            crate::vanilla_map::SUNRISE_26_3_BLOCK_GLOBAL_BITS,
            7,
            &remap,
            &reg,
        )
        .unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.i16().unwrap(), 4096);
        assert_eq!(r.i16().unwrap(), 0); // fluids

        // Blocks: packed at Sunrise 26.3's 16-bit width (1024 longs, no length prefix in 777)
        assert_eq!(r.u8().unwrap(), 16);
        let out_block_longs = r.fixed_longs(1024).unwrap();
        for idx in 0..4096usize {
            let val = ((out_block_longs[idx / 4] as u64) >> ((idx % 4) * 16)) & ((1 << 16) - 1);
            let expected = if idx % 2 == 0 { 3_813 } else { 35_724 };
            assert_eq!(val, expected, "mismatch at block index {idx}");
        }

        // Biomes: 7 bits (8 longs, no length prefix in 777)
        assert_eq!(r.u8().unwrap(), 7);
        let out_biome_longs = r.fixed_longs(8).unwrap();
        assert_eq!(
            out_biome_longs.iter().map(|&v| v as u64).collect::<Vec<_>>(),
            biome_longs
        );
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn move_entity_packets_translate_to_777_vecdelta_and_field_order() {
        // MoveEntityPos: 767 (id, dx, dy, dz, on_ground) -> 777 (id, properties, dx, dy, dz)
        let mut pos_in = Writer::new();
        pos_in.varint(42);
        pos_in.i16(128);
        pos_in.i16(-64);
        pos_in.i16(512);
        pos_in.bool(true);
        let pos_out = translate_move_entity_pos_767_to_777(&pos_in.data).unwrap();
        let mut r = Reader::new(&pos_out);
        assert_eq!(r.varint().unwrap(), 42);
        assert_eq!(r.varint().unwrap(), 1); // steps=0, on_ground=true
        assert_eq!(r.i16().unwrap(), 128);
        assert_eq!(r.i16().unwrap(), -64);
        assert_eq!(r.i16().unwrap(), 512);
        assert_eq!(r.remaining(), 0);

        // MoveEntityPosRot: 767 (id, dx, dy, dz, yaw, pitch, on_ground) -> 777 (id, properties, dx, dy, dz, yaw, pitch)
        let mut pos_rot_in = Writer::new();
        pos_rot_in.varint(99);
        pos_rot_in.i16(10);
        pos_rot_in.i16(20);
        pos_rot_in.i16(-30);
        pos_rot_in.i8(-12);
        pos_rot_in.i8(34);
        pos_rot_in.bool(false);
        let pos_rot_out = translate_move_entity_pos_rot_767_to_777(&pos_rot_in.data).unwrap();
        let mut r = Reader::new(&pos_rot_out);
        assert_eq!(r.varint().unwrap(), 99);
        assert_eq!(r.varint().unwrap(), 0); // steps=0, on_ground=false
        assert_eq!(r.i16().unwrap(), 10);
        assert_eq!(r.i16().unwrap(), 20);
        assert_eq!(r.i16().unwrap(), -30);
        assert_eq!(r.i8().unwrap(), -12);
        assert_eq!(r.i8().unwrap(), 34);
        assert_eq!(r.remaining(), 0);

        // MoveEntityRot: 767 (id, yaw, pitch, on_ground) -> 777 (id, on_ground, yaw, pitch)
        let mut rot_in = Writer::new();
        rot_in.varint(7);
        rot_in.i8(64);
        rot_in.i8(-8);
        rot_in.bool(true);
        let rot_out = translate_move_entity_rot_767_to_777(&rot_in.data).unwrap();
        let mut r = Reader::new(&rot_out);
        assert_eq!(r.varint().unwrap(), 7);
        assert!(r.bool().unwrap());
        assert_eq!(r.i8().unwrap(), 64);
        assert_eq!(r.i8().unwrap(), -8);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn light_update_converts_bitset_longs_to_trimmed_le_bytes() {
        let mut pkt = Writer::new();
        pkt.varint(-3); // chunk_x
        pkt.varint(12); // chunk_z
        // sky_mask: bits 0 and 8 set -> 0x0101u64 -> LE bytes [0x01, 0x01]
        pkt.long_array(&[0x0101]);
        // block_mask: empty
        pkt.long_array(&[]);
        // empty_sky_mask: bit 3 set -> 0x08 -> LE bytes [0x08]
        pkt.long_array(&[0x08]);
        // empty_block_mask: all-zero long -> trims to []
        pkt.long_array(&[0]);
        // sky layers (2 x 2048 bytes) + block layers (0)
        pkt.varint(2);
        pkt.byte_array(&vec![0xFF; 2048]);
        pkt.byte_array(&vec![0xAA; 2048]);
        pkt.varint(0);

        let out = translate_light_update_767_to_777(&pkt.data).unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), -3);
        assert_eq!(r.varint().unwrap(), 12);
        assert_eq!(r.byte_array(64).unwrap(), vec![0x01, 0x01]);
        assert_eq!(r.byte_array(64).unwrap(), Vec::<u8>::new());
        assert_eq!(r.byte_array(64).unwrap(), vec![0x08]);
        assert_eq!(r.byte_array(64).unwrap(), Vec::<u8>::new());
        assert_eq!(r.varint().unwrap(), 2);
        assert_eq!(r.byte_array(2048).unwrap(), vec![0xFF; 2048]);
        assert_eq!(r.byte_array(2048).unwrap(), vec![0xAA; 2048]);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn strips_position_fields_from_777_accept_teleportation() {
        let mut w = Writer::new();
        w.varint(42);
        w.f64(1.0);
        w.f64(64.0);
        w.f64(-2.0);
        w.f32(90.0);
        w.f32(0.0);
        let actions = translate_c2s(c2s_777::ACCEPT_TELEPORTATION, &w.data).unwrap();
        assert_eq!(actions.forward.len(), 1);
        assert_eq!(actions.forward[0].0, c2s_767::ACCEPT_TELEPORTATION);
        let mut r = Reader::new(&actions.forward[0].1);
        assert_eq!(r.varint().unwrap(), 42);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn strips_last_seen_checksum_from_777_chat_and_signed_command() {
        let sample = vec![0x05, b'h', b'e', b'l', b'l', b'o', 0xAB];
        let chat = translate_c2s(c2s_777::CHAT, &sample).unwrap();
        assert_eq!(chat.forward, vec![(c2s_767::CHAT, sample[..6].to_vec())]);

        let cmd = translate_c2s(c2s_777::CHAT_COMMAND_SIGNED, &sample).unwrap();
        assert_eq!(
            cmd.forward,
            vec![(c2s_767::CHAT_COMMAND_SIGNED, sample[..6].to_vec())]
        );
    }

    #[test]
    fn strips_world_border_bool_from_777_use_item_on() {
        let mut w = Writer::new();
        w.varint(0); // hand
        w.i64(0x1122334455667788); // packed pos
        w.varint(1); // face
        w.f32(0.5);
        w.f32(0.5);
        w.f32(0.5);
        w.bool(false); // inside
        w.bool(true); // 777-only world_border
        w.varint(7); // sequence
        let actions = translate_c2s(c2s_777::USE_ITEM_ON, &w.data).unwrap();
        assert_eq!(actions.forward[0].0, c2s_767::USE_ITEM_ON);
        let mut r = Reader::new(&actions.forward[0].1);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.i64().unwrap(), 0x1122334455667788);
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.f32().unwrap(), 0.5);
        assert_eq!(r.f32().unwrap(), 0.5);
        assert_eq!(r.f32().unwrap(), 0.5);
        assert!(!r.bool().unwrap());
        assert_eq!(r.varint().unwrap(), 7);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn remaps_777_player_action_and_player_command_ordinals() {
        // PlayerAction: 0 -> 0, 1 -> drop, 3 (STOP_DESTROY) -> 2, 8 (STAB) -> drop
        let mut stop = Writer::new();
        stop.varint(3);
        stop.i64(0);
        stop.u8(1);
        stop.varint(9);
        let out = translate_c2s(c2s_777::PLAYER_ACTION, &stop.data).unwrap();
        let mut r = Reader::new(&out.forward[0].1);
        assert_eq!(r.varint().unwrap(), 2);

        let mut drop_dir = Writer::new();
        drop_dir.varint(1);
        drop_dir.i64(0);
        drop_dir.u8(1);
        drop_dir.varint(9);
        assert!(translate_c2s(c2s_777::PLAYER_ACTION, &drop_dir.data)
            .unwrap()
            .forward
            .is_empty());

        // PlayerCommand: 1 (START_SPRINTING in 777) -> 3 (START_SPRINTING in 767)
        let mut sprint = Writer::new();
        sprint.varint(10);
        sprint.varint(1);
        sprint.varint(0);
        let out = translate_c2s(c2s_777::PLAYER_COMMAND, &sprint.data).unwrap();
        let mut r = Reader::new(&out.forward[0].1);
        assert_eq!(r.varint().unwrap(), 10);
        assert_eq!(r.varint().unwrap(), 3);
        assert_eq!(r.varint().unwrap(), 0);
    }

    fn play_context() -> ConnectionTranslator {
        let mut ctx = ConnectionTranslator::new(UpstreamTarget::parse("127.0.0.1").unwrap());
        ctx.state = ProtocolState::Play;
        ctx.player_entity_id = 300;
        ctx
    }

    #[test]
    fn player_input_tells_the_server_when_sneaking_changes() {
        let mut ctx = play_context();
        let command = |action: u8| vec![(c2s_767::PLAYER_COMMAND, vec![0xAC, 0x02, action, 0])];
        // Forward only, then forward with sneak, the same again, then jump without sneak.
        for (flags, expected) in [
            (0b00_0001, Vec::new()),
            (0b10_0001, command(0)),
            (0b10_0001, Vec::new()),
            (0b01_0000, command(1)),
        ] {
            let actions = ctx.translate_c2s(c2s_777::PLAYER_INPUT, &[flags]).unwrap();
            assert_eq!(actions.forward, expected);
        }
    }

    #[test]
    fn attack_becomes_an_interact_that_says_whether_the_player_sneaks() {
        let mut ctx = play_context();
        let standing = ctx.translate_c2s(c2s_777::ATTACK, &[42]).unwrap();
        assert_eq!(standing.forward, vec![(c2s_767::INTERACT, vec![42, 1, 0])]);
        ctx.translate_c2s(c2s_777::PLAYER_INPUT, &[INPUT_SHIFT]).unwrap();
        let sneaking = ctx.translate_c2s(c2s_777::ATTACK, &[42]).unwrap();
        assert_eq!(sneaking.forward, vec![(c2s_767::INTERACT, vec![42, 1, 1])]);
    }

    #[test]
    fn interact_becomes_interact_at_and_interact() {
        let mut w = Writer::new();
        w.varint(42);
        w.varint(1); // off hand
        w.lp_vec3([0.25, 1.5, -0.5]);
        w.bool(true);
        let actions = translate_c2s(c2s_777::INTERACT, &w.data).unwrap();
        assert_eq!(actions.forward.len(), 2);
        assert_eq!(actions.forward[0].0, c2s_767::INTERACT);
        let mut r = Reader::new(&actions.forward[0].1);
        assert_eq!(r.varint().unwrap(), 42);
        assert_eq!(r.varint().unwrap(), 2);
        for expected in [0.25, 1.5, -0.5] {
            assert!((r.f32().unwrap() - expected).abs() < 1e-3);
        }
        assert_eq!(r.varint().unwrap(), 1);
        assert!(r.bool().unwrap());
        assert_eq!(r.remaining(), 0);
        assert_eq!(actions.forward[1], (c2s_767::INTERACT, vec![42, 0, 1, 1]));
    }

    #[test]
    fn punch_becomes_a_main_hand_swing() {
        let actions = translate_c2s(c2s_777::PUNCH, &[]).unwrap();
        assert_eq!(actions.forward, vec![(c2s_767::SWING, vec![0])]);
    }

    #[test]
    fn low_precision_vectors_read_back() {
        for v in [[0.0; 3], [0.5, -1.0, 0.25], [3.0, 2.0, -1.0], [-100.0, 7.5, 40.0]] {
            let mut w = Writer::new();
            w.lp_vec3(v);
            let mut r = Reader::new(&w.data);
            let back = r.lp_vec3().unwrap();
            assert_eq!(r.remaining(), 0);
            for axis in 0..3 {
                assert!((v[axis] - back[axis]).abs() < 0.01, "{v:?} read as {back:?}");
            }
        }
    }
}
