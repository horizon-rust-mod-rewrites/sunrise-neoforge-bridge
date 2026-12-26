//! Play state (`767 <-> 777`) packet ID and wire format translation, custom Play payload
//! dispatch via [`crate::api`], and modded block/item/entity remapping through
//! [`crate::remap::RemapTable`].

use crate::api::{BridgeRegistry, EntityInteractMode, PayloadAction, PayloadReply};
use crate::diag;
use crate::neoforge::{PayloadOutcome, CHANNEL_NEOFORGE_SPLIT};
use crate::remap::RemapTable;
use crate::translate::configuration::{
    translate_client_information_777_to_767, translate_resource_pack_push_767_to_777,
    translate_server_links_767_to_777, SUNRISE_MENU_DATA_CHANNEL,
    SUNRISE_MENU_EXTRA_LIVE_DATA_REVISION,
};
use crate::translate::{
    audio_fx, block_entities, containers, entity_data, gameplay, hud, particle, players, tags,
    ConnectionTranslator, DimensionInfo, ProtocolState, TranslationActions,
};
use crate::wire::{
    read_nbt_heightmaps, read_nbt_value, write_nbt_text, write_nbt_value, Reader, WireError,
    WireResult, Writer,
};

/// MC 1.21.1 (protocol 767) Clientbound Play packet IDs.
pub mod s2c_767 {
    pub const BUNDLE_DELIMITER: i32 = 0x00;
    pub const ADD_ENTITY: i32 = 0x01;
    pub const ANIMATE: i32 = 0x03;
    pub const BLOCK_CHANGED_ACK: i32 = 0x05;
    pub const BLOCK_DESTRUCTION: i32 = 0x06;
    pub const BLOCK_ENTITY_DATA: i32 = 0x07;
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
    pub const DISGUISED_CHAT: i32 = 0x1E;
    pub const ENTITY_EVENT: i32 = 0x1F;
    pub const FORGET_LEVEL_CHUNK: i32 = 0x21;
    pub const GAME_EVENT: i32 = 0x22;
    pub const HURT_ANIMATION: i32 = 0x24;
    pub const KEEP_ALIVE: i32 = 0x26;
    pub const LEVEL_CHUNK_WITH_LIGHT: i32 = 0x27;
    pub const LEVEL_EVENT: i32 = 0x28;
    pub const LEVEL_PARTICLES: i32 = 0x29;
    pub const LIGHT_UPDATE: i32 = 0x2A;
    pub const LOGIN: i32 = 0x2B;
    pub const MOVE_ENTITY_POS: i32 = 0x2E;
    pub const MOVE_ENTITY_POS_ROT: i32 = 0x2F;
    pub const MOVE_ENTITY_ROT: i32 = 0x30;
    pub const OPEN_SCREEN: i32 = 0x33;
    pub const OPEN_SIGN_EDITOR: i32 = 0x34;
    pub const PING: i32 = 0x35;
    pub const PONG_RESPONSE: i32 = 0x36;
    pub const PLAYER_ABILITIES: i32 = 0x38;
    pub const PLAYER_CHAT: i32 = 0x39;
    pub const PLAYER_INFO_REMOVE: i32 = 0x3D;
    pub const PLAYER_INFO_UPDATE: i32 = 0x3E;
    pub const PLAYER_POSITION: i32 = 0x40;
    pub const REMOVE_ENTITIES: i32 = 0x42;
    pub const RESOURCE_PACK_POP: i32 = 0x45;
    pub const RESOURCE_PACK_PUSH: i32 = 0x46;
    pub const RESPAWN: i32 = 0x47;
    pub const ROTATE_HEAD: i32 = 0x48;
    pub const SECTION_BLOCKS_UPDATE: i32 = 0x49;
    pub const SET_ACTION_BAR_TEXT: i32 = 0x4C;
    pub const SET_CAMERA: i32 = 0x52;
    pub const SET_HELD_SLOT: i32 = 0x53;
    pub const SET_CHUNK_CACHE_CENTER: i32 = 0x54;
    pub const SET_CHUNK_CACHE_RADIUS: i32 = 0x55;
    pub const SET_DEFAULT_SPAWN_POSITION: i32 = 0x56;
    pub const SET_ENTITY_DATA: i32 = 0x58;
    pub const SET_ENTITY_LINK: i32 = 0x59;
    pub const SET_ENTITY_MOTION: i32 = 0x5A;
    pub const SET_EQUIPMENT: i32 = 0x5B;
    pub const SET_EXPERIENCE: i32 = 0x5C;
    pub const SET_HEALTH: i32 = 0x5D;
    pub const SET_SIMULATION_DISTANCE: i32 = 0x62;
    pub const SET_SUBTITLE_TEXT: i32 = 0x63;
    pub const SET_TIME: i32 = 0x64;
    pub const START_CONFIGURATION: i32 = 0x69;
    pub const SYSTEM_CHAT: i32 = 0x6C;
    pub const TAB_LIST: i32 = 0x6D;
    pub const TAKE_ITEM_ENTITY: i32 = 0x6F;
    pub const TELEPORT_ENTITY: i32 = 0x70;
    pub const UPDATE_TAGS: i32 = 0x78;
    pub const SERVER_LINKS: i32 = 0x7B;
}

/// Sunrise 26.3 (protocol 777) Clientbound Play packet IDs (`sunrise-protocol/src/ids.rs`).
pub mod s2c_777 {
    pub const BUNDLE_DELIMITER: i32 = 0;
    pub const ADD_ENTITY: i32 = 1;
    pub const ANIMATE: i32 = 2;
    pub const BLOCK_CHANGED_ACK: i32 = 4;
    pub const BLOCK_DESTRUCTION: i32 = 5;
    pub const BLOCK_ENTITY_DATA: i32 = 6;
    pub const BLOCK_EVENT: i32 = 7;
    pub const BLOCK_UPDATE: i32 = 8;
    pub const CHANGE_DIFFICULTY: i32 = 10;
    pub const CHUNK_BATCH_FINISHED: i32 = 11;
    pub const CHUNK_BATCH_START: i32 = 12;
    pub const CONTAINER_CLOSE: i32 = 17;
    pub const CONTAINER_SET_CONTENT: i32 = 18;
    pub const CONTAINER_SET_DATA: i32 = 19;
    #[allow(dead_code)]
    pub const CONTAINER_SET_SLOT: i32 = 20;
    pub const CUSTOM_PAYLOAD: i32 = 24;
    pub const DISCONNECT: i32 = 32;
    pub const DISGUISED_CHAT: i32 = 33;
    pub const ENTITY_EVENT: i32 = 34;
    pub const FORGET_LEVEL_CHUNK: i32 = 38;
    pub const GAME_EVENT: i32 = 39;
    pub const HURT_ANIMATION: i32 = 43;
    pub const KEEP_ALIVE: i32 = 45;
    pub const LEVEL_CHUNK_WITH_LIGHT: i32 = 46;
    pub const LEVEL_EVENT: i32 = 47;
    pub const LEVEL_PARTICLES: i32 = 48;
    pub const LIGHT_UPDATE: i32 = 49;
    pub const LOGIN: i32 = 50;
    pub const MOVE_ENTITY_POS: i32 = 54;
    pub const MOVE_ENTITY_POS_ROT: i32 = 55;
    pub const MOVE_ENTITY_ROT: i32 = 57;
    pub const OPEN_SCREEN: i32 = 60;
    pub const OPEN_SIGN_EDITOR: i32 = 61;
    pub const PING: i32 = 62;
    pub const PONG_RESPONSE: i32 = 63;
    pub const PLAYER_ABILITIES: i32 = 65;
    pub const PLAYER_CHAT: i32 = 66;
    pub const PLAYER_INFO_REMOVE: i32 = 70;
    pub const PLAYER_INFO_UPDATE: i32 = 71;
    pub const PLAYER_POSITION: i32 = 73;
    pub const REMOVE_ENTITIES: i32 = 78;
    pub const RESOURCE_PACK_POP: i32 = 81;
    pub const RESOURCE_PACK_PUSH: i32 = 82;
    pub const RESPAWN: i32 = 84;
    pub const ROTATE_HEAD: i32 = 85;
    pub const SECTION_BLOCKS_UPDATE: i32 = 86;
    pub const SET_ACTION_BAR_TEXT: i32 = 89;
    pub const SET_CAMERA: i32 = 95;
    pub const SET_CHUNK_CACHE_CENTER: i32 = 96;
    pub const SET_CHUNK_CACHE_RADIUS: i32 = 97;
    #[allow(dead_code)]
    pub const SET_CURSOR_ITEM: i32 = 98;
    pub const SET_DEFAULT_SPAWN_POSITION: i32 = 99;
    pub const SET_ENTITY_DATA: i32 = 101;
    pub const SET_ENTITY_LINK: i32 = 102;
    pub const SET_ENTITY_MOTION: i32 = 103;
    pub const SET_EQUIPMENT: i32 = 104;
    pub const SET_EXPERIENCE: i32 = 105;
    pub const SET_HEALTH: i32 = 106;
    pub const SET_HELD_SLOT: i32 = 107;
    #[allow(dead_code)]
    pub const SET_PLAYER_INVENTORY: i32 = 110;
    pub const SET_SIMULATION_DISTANCE: i32 = 113;
    pub const SET_SUBTITLE_TEXT: i32 = 114;
    pub const SET_TIME: i32 = 115;
    pub const START_CONFIGURATION: i32 = 120;
    pub const SYSTEM_CHAT: i32 = 124;
    pub const TAB_LIST: i32 = 125;
    pub const TAKE_ITEM_ENTITY: i32 = 127;
    pub const TELEPORT_ENTITY: i32 = 128;
    pub const UPDATE_TAGS: i32 = 137;
    pub const SERVER_LINKS: i32 = 140;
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
    pub const CONTAINER_CLICK: i32 = 18;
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
    pub const RESOURCE_PACK: i32 = 50;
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
    pub const CONTAINER_CLICK: i32 = 0x0E;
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
    pub const PLAYER_INPUT: i32 = 0x26;
    pub const PONG: i32 = 0x27;
    pub const RESOURCE_PACK: i32 = 0x2B;
    pub const SET_CARRIED_ITEM: i32 = 0x2F;
    pub const SWING: i32 = 0x36;
    pub const USE_ITEM_ON: i32 = 0x38;
    pub const USE_ITEM: i32 = 0x39;
}

/// Translate C->S Play packets (`777 -> 767`).
pub fn translate_c2s(
    ctx: &mut ConnectionTranslator,
    packet_id: i32,
    payload: &[u8],
    registry: &BridgeRegistry,
) -> WireResult<TranslationActions> {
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
        c2s_777::ATTACK => {
            // Sunrise 777 split ATTACK out of INTERACT: (id: VarInt) -> 767 use_entity (type 1 = ATTACK).
            let mut r = Reader::new(payload);
            let entity_id = r.varint()?;
            let mut w = Writer::with_capacity(8);
            w.varint(entity_id);
            w.varint(1); // ATTACK
            w.bool(ctx.last_shift);
            Ok(TranslationActions::forward_one(c2s_767::INTERACT, w.data))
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
        c2s_777::CONTAINER_CLICK => {
            let out = containers::translate_container_click_777_to_767(
                payload,
                &ctx.containers,
                ctx.c2s_remap(),
            )?;
            Ok(TranslationActions::forward_one(
                c2s_767::CONTAINER_CLICK,
                out,
            ))
        }
        c2s_777::CONTAINER_CLOSE => {
            let mut r = Reader::new(payload);
            let container_id = r.varint()?;
            ctx.containers.close_container(container_id);
            let mut w = Writer::with_capacity(1);
            w.u8(container_id as u8);
            Ok(TranslationActions::forward_one(
                c2s_767::CONTAINER_CLOSE,
                w.data,
            ))
        }
        c2s_777::CUSTOM_PAYLOAD => Ok(TranslationActions::forward_one(
            c2s_767::CUSTOM_PAYLOAD,
            payload.to_vec(),
        )),
        c2s_777::INTERACT => {
            // Resolve single-packet vs dual-packet mode via registered hooks, defaulting to
            // INTERACT_AT for armor stands and INTERACT for all other entities (#38).
            let mut r = Reader::new(payload);
            let entity_id = r.varint()?;
            let hand = r.varint()?;
            let location = read_lp_vec3(&mut r)?;
            let sneaking = r.bool()?;

            let entity_type_767 = ctx.entities.get(&entity_id).copied();
            let resource_id = entity_type_767.and_then(|t| ctx.c2s_remap().entity_resource_name(t));
            let is_armor_stand = match resource_id.as_deref() {
                Some(name) => name == "minecraft:armor_stand" || name == "armor_stand",
                None => entity_type_767 == Some(crate::vanilla_registries::ENTITY_767_ARMOR_STAND),
            };
            let mode = resource_id
                .as_deref()
                .and_then(|name| registry.resolve_entity_interact_mode(name))
                .unwrap_or(if is_armor_stand {
                    EntityInteractMode::InteractAt
                } else {
                    EntityInteractMode::Interact
                });

            let mut forward = Vec::with_capacity(2);
            if matches!(mode, EntityInteractMode::InteractAt | EntityInteractMode::Both) {
                let mut interact_at = Writer::with_capacity(24);
                interact_at.varint(entity_id);
                interact_at.varint(2); // INTERACT_AT
                interact_at.f32(location[0] as f32);
                interact_at.f32(location[1] as f32);
                interact_at.f32(location[2] as f32);
                interact_at.varint(hand);
                interact_at.bool(sneaking);
                forward.push((c2s_767::INTERACT, interact_at.data));
            }
            if matches!(mode, EntityInteractMode::Interact | EntityInteractMode::Both) {
                let mut interact = Writer::with_capacity(12);
                interact.varint(entity_id);
                interact.varint(0); // INTERACT
                interact.varint(hand);
                interact.bool(sneaking);
                forward.push((c2s_767::INTERACT, interact.data));
            }

            Ok(TranslationActions {
                forward,
                ..TranslationActions::default()
            })
        }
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
        c2s_777::PLAYER_COMMAND => match translate_player_command_777_to_767(payload)? {
            Some(out) => Ok(TranslationActions::forward_one(
                c2s_767::PLAYER_COMMAND,
                out,
            )),
            None => Ok(TranslationActions::drop_packet()),
        },
        c2s_777::PLAYER_INPUT => {
            // Sunrise 777 flags: fwd=1, bwd=2, left=4, right=8, jump=16, shift=32, sprint=64.
            let mut r = Reader::new(payload);
            let flags = r.u8()?;
            let fwd = (flags & 1) != 0;
            let bwd = (flags & 2) != 0;
            let left = (flags & 4) != 0;
            let right = (flags & 8) != 0;
            let jump = (flags & 16) != 0;
            let shift = (flags & 32) != 0;

            let mut actions = TranslationActions::default();
            if shift != ctx.last_shift {
                ctx.last_shift = shift;
                let mut w = Writer::with_capacity(12);
                w.varint(ctx.player_entity_id);
                w.varint(if shift { 0 } else { 1 }); // 0 = PRESS_SHIFT_KEY, 1 = RELEASE_SHIFT_KEY
                w.varint(0);
                actions.forward.push((c2s_767::PLAYER_COMMAND, w.data));
            }
            if ctx.in_vehicle {
                // MC 1.21.1 `aho` (steer_vehicle): sideways (left=+1, right=-1), forward (fwd=+1, bwd=-1),
                // flags (bit 0 = jump, bit 1 = shift/unmount).
                let sideways = (i8::from(left) - i8::from(right)) as f32;
                let forward = (i8::from(fwd) - i8::from(bwd)) as f32;
                let steer_flags = (if jump { 1u8 } else { 0 }) | (if shift { 2u8 } else { 0 });
                let mut w = Writer::with_capacity(9);
                w.f32(sideways);
                w.f32(forward);
                w.u8(steer_flags);
                actions.forward.push((c2s_767::PLAYER_INPUT, w.data));
            }
            Ok(actions)
        }
        c2s_777::PONG => Ok(TranslationActions::forward_one(
            c2s_767::PONG,
            payload.to_vec(),
        )),
        c2s_777::PUNCH => {
            // Sunrise 777 PUNCH (Empty) -> MC 1.21.1 SWING (0x36, hand = main hand 0).
            let mut w = Writer::with_capacity(1);
            w.varint(0);
            Ok(TranslationActions::forward_one(c2s_767::SWING, w.data))
        }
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
        gameplay::ids_777::serverbound::MOVE_VEHICLE => {
            let out = gameplay::translate_move_vehicle_c2s_777_to_767(payload)?;
            Ok(TranslationActions::forward_one(
                gameplay::ids_767::serverbound::MOVE_VEHICLE,
                out,
            ))
        }
        gameplay::ids_777::serverbound::PADDLE_BOAT => {
            let out = gameplay::translate_paddle_boat_777_to_767(payload)?;
            Ok(TranslationActions::forward_one(
                gameplay::ids_767::serverbound::PADDLE_BOAT,
                out,
            ))
        }
        gameplay::ids_777::serverbound::SELECT_TRADE => {
            let out = gameplay::translate_select_trade_777_to_767(payload)?;
            Ok(TranslationActions::forward_one(
                gameplay::ids_767::serverbound::SELECT_TRADE,
                out,
            ))
        }
        gameplay::ids_777::serverbound::CONTAINER_BUTTON_CLICK => {
            let out = gameplay::translate_container_button_click_777_to_767(payload)?;
            Ok(TranslationActions::forward_one(
                gameplay::ids_767::serverbound::CONTAINER_BUTTON_CLICK,
                out,
            ))
        }
        gameplay::ids_777::serverbound::RENAME_ITEM => {
            let out = gameplay::translate_rename_item_777_to_767(payload)?;
            Ok(TranslationActions::forward_one(
                gameplay::ids_767::serverbound::RENAME_ITEM,
                out,
            ))
        }
        gameplay::ids_777::serverbound::SET_BEACON => {
            let out = gameplay::translate_set_beacon_777_to_767(payload, ctx.c2s_remap())?;
            Ok(TranslationActions::forward_one(
                gameplay::ids_767::serverbound::SET_BEACON,
                out,
            ))
        }
        gameplay::ids_777::serverbound::PLACE_RECIPE => {
            match gameplay::translate_place_recipe_777_to_767(payload, &ctx.recipe_book)? {
                Some(out) => Ok(TranslationActions::forward_one(
                    gameplay::ids_767::serverbound::PLACE_RECIPE,
                    out,
                )),
                None => Ok(TranslationActions::drop_packet()),
            }
        }
        gameplay::ids_777::serverbound::SET_CREATIVE_MODE_SLOT => {
            let out = gameplay::translate_set_creative_mode_slot_777_to_767(
                payload,
                ctx.c2s_remap(),
                registry,
            )?;
            Ok(TranslationActions::forward_one(
                gameplay::ids_767::serverbound::SET_CREATIVE_MODE_SLOT,
                out,
            ))
        }
        gameplay::ids_777::serverbound::PICK_ITEM_FROM_BLOCK => {
            match gameplay::translate_pick_item_from_block_777_to_767(
                payload,
                &ctx.recent_blocks,
                &ctx.containers,
                ctx.c2s_remap(),
            )? {
                Some(out) => Ok(TranslationActions::forward_one(
                    gameplay::ids_767::serverbound::PICK_ITEM,
                    out,
                )),
                None => Ok(TranslationActions::drop_packet()),
            }
        }
        gameplay::ids_777::serverbound::PICK_ITEM_FROM_ENTITY => {
            match gameplay::translate_pick_item_from_entity_777_to_767(
                payload,
                &ctx.entities,
                &ctx.containers,
                ctx.c2s_remap(),
            )? {
                Some(out) => Ok(TranslationActions::forward_one(
                    gameplay::ids_767::serverbound::PICK_ITEM,
                    out,
                )),
                None => Ok(TranslationActions::drop_packet()),
            }
        }
        c2s_777::RESOURCE_PACK => Ok(TranslationActions::forward_one(
            c2s_767::RESOURCE_PACK,
            payload.to_vec(),
        )),
        gameplay::ids_777::serverbound::SIGN_UPDATE => {
            let out = gameplay::translate_sign_update_777_to_767(payload)?;
            Ok(TranslationActions::forward_one(
                gameplay::ids_767::serverbound::SIGN_UPDATE,
                out,
            ))
        }
        gameplay::ids_777::serverbound::EDIT_BOOK => {
            let out = gameplay::translate_edit_book_777_to_767(payload)?;
            Ok(TranslationActions::forward_one(
                gameplay::ids_767::serverbound::EDIT_BOOK,
                out,
            ))
        }
        c2s_777::CLIENT_TICK_END | c2s_777::PLAYER_LOADED => Ok(TranslationActions::drop_packet()),
        _ => Ok(TranslationActions::drop_packet()),
    }
}

/// Decode Sunrise `777`'s compact `LpVec3` wire format (`sunrise-protocol/src/buf.rs`).
fn read_lp_vec3(r: &mut Reader<'_>) -> WireResult<[f64; 3]> {
    let lowest = u64::from(r.u8()?);
    if lowest == 0 {
        return Ok([0.0; 3]);
    }
    let middle = u64::from(r.u8()?);
    let highest = u64::from(r.u32()?);
    let buffer = (highest << 16) | (middle << 8) | lowest;
    let mut scale = lowest & 3;
    if (lowest & 4) == 4 {
        scale |= u64::from(r.varint()? as u32) << 2;
    }
    let s = scale as f64;
    let unpack = |v: u64| ((v & 32767) as f64).min(32766.0) * 2.0 / 32766.0 - 1.0;
    Ok([
        unpack(buffer >> 3) * s,
        unpack(buffer >> 18) * s,
        unpack(buffer >> 33) * s,
    ])
}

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
/// (`STOP_SLEEPING..=START_FALL_FLYING`) up by +2. Out-of-range actions are dropped.
fn translate_player_command_777_to_767(payload: &[u8]) -> WireResult<Option<Vec<u8>>> {
    let mut r = Reader::new(payload);
    let entity_id = r.varint()?;
    let action_777 = r.varint()?;
    let data = r.varint()?;
    if !(0..=6).contains(&action_777) {
        return Ok(None);
    }
    let mut w = Writer::with_capacity(payload.len());
    w.varint(entity_id);
    w.varint(action_777 + 2);
    w.varint(data);
    Ok(Some(w.data))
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
    // Phase-control packets bypass clientbound Play filters so extensions cannot drop or alter them.
    if packet_id == s2c_767::START_CONFIGURATION {
        return translate_s2c_unfiltered(ctx, packet_id, payload, registry);
    }
    let Some(filtered) = registry.filter_clientbound_play_packets(packet_id, &ctx.session, payload)
    else {
        let mut actions = translate_s2c_unfiltered(ctx, packet_id, payload, registry)?;
        if packet_id == s2c_767::RESPAWN {
            actions
                .lifecycle_events
                .push(crate::translate::LifecycleEvent::Respawn);
        }
        return Ok(actions);
    };
    let mut merged = TranslationActions {
        reply_to_sender: filtered.replies,
        ..TranslationActions::default()
    };
    let mut emitted_or_replied = !merged.reply_to_sender.is_empty();
    let mut last_err: Option<WireError> = None;
    for (pkt_id, pkt_payload) in filtered.packets {
        if pkt_id == s2c_767::START_CONFIGURATION {
            diag::warn_once(
                "filter_phase_control",
                "synthetic_start_configuration",
                "ignoring synthetic START_CONFIGURATION emitted by a clientbound Play filter",
            );
            continue;
        }
        match translate_s2c_unfiltered(ctx, pkt_id, &pkt_payload, registry) {
            Ok(step) => {
                emitted_or_replied = true;
                merged.forward.extend(step.forward);
                merged.reply_to_sender.extend(step.reply_to_sender);
                if step.set_compression.is_some() {
                    merged.set_compression = step.set_compression;
                }
                if step.next_state.is_some() {
                    merged.next_state = step.next_state;
                }
                if step.disconnect_reason.is_some() {
                    merged.disconnect_reason = step.disconnect_reason;
                }
                merged.probed_channels.extend(step.probed_channels);
                if step.biome_global_bits.is_some() {
                    merged.biome_global_bits = step.biome_global_bits;
                }
                if step.dimension_types.is_some() {
                    merged.dimension_types = step.dimension_types;
                }
                merged.lifecycle_events.extend(step.lifecycle_events);
            }
            Err(err) => {
                eprintln!(
                    "[nf-bridge] s2c filtered packet translation failed (source=0x{packet_id:02x}, emitted=0x{pkt_id:02x}, len={}): {err}",
                    pkt_payload.len()
                );
                last_err = Some(err);
            }
        }
    }
    if !emitted_or_replied {
        if let Some(err) = last_err {
            return Err(err);
        }
    }
    // Deliver respawn callback at the server-received RESPAWN boundary even if dropped by a filter,
    // and never for synthetic RESPAWN packets emitted from a filter on another packet ID.
    if packet_id == s2c_767::RESPAWN {
        merged
            .lifecycle_events
            .push(crate::translate::LifecycleEvent::Respawn);
    }
    Ok(merged)
}

fn translate_s2c_unfiltered(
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
            let (out, dim, entity_id, info) =
                translate_login_767_to_777(payload, &ctx.dimension_types)?;
            ctx.reset_dimension_state();
            ctx.c2s_play_remap = None;
            ctx.player_entity_id = entity_id;
            ctx.entities
                .insert(entity_id, crate::vanilla_registries::ENTITY_767_PLAYER);
            ctx.current_dimension = dim;
            ctx.section_count = (info.height / 16).max(1) as usize;
            Ok(TranslationActions::forward_one(s2c_777::LOGIN, out))
        }
        s2c_767::RESPAWN => {
            let (out, dim, info) = translate_respawn_767_to_777(payload, &ctx.dimension_types)?;
            ctx.current_dimension = dim;
            ctx.section_count = (info.height / 16).max(1) as usize;
            ctx.reset_dimension_state();
            ctx.entities.insert(
                ctx.player_entity_id,
                crate::vanilla_registries::ENTITY_767_PLAYER,
            );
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
            let mut r = Reader::new(payload);
            if let (Ok(chunk_x), Ok(chunk_z)) = (r.i32(), r.i32()) {
                invalidate_recent_blocks_in_chunk(&mut ctx.recent_blocks, chunk_x, chunk_z);
            }
            Ok(TranslationActions::forward_one(
                s2c_777::LEVEL_CHUNK_WITH_LIGHT,
                out,
            ))
        }
        s2c_767::BLOCK_UPDATE => {
            let out = translate_block_update_767_to_777(payload, &ctx.remap, registry)?;
            if let Ok((pos, state_767)) = (|| -> WireResult<(i64, u32)> {
                let mut r = Reader::new(payload);
                let pos = r.i64()?;
                let st = r.varint()?;
                Ok((pos, st.max(0) as u32))
            })() {
                record_recent_block(&mut ctx.recent_blocks, pos, state_767);
            }
            Ok(TranslationActions::forward_one(s2c_777::BLOCK_UPDATE, out))
        }
        s2c_767::SECTION_BLOCKS_UPDATE => {
            let out = translate_section_blocks_update_767_to_777(payload, &ctx.remap, registry)?;
            record_section_blocks(&mut ctx.recent_blocks, payload);
            Ok(TranslationActions::forward_one(
                s2c_777::SECTION_BLOCKS_UPDATE,
                out,
            ))
        }
        s2c_767::ADD_ENTITY => {
            let (out, entity_id, entity_type, is_placeholder) =
                translate_add_entity_with_info(payload, &ctx.session, &ctx.remap, registry)?;
            ctx.entities.insert(entity_id, entity_type);
            if is_placeholder {
                ctx.placeholder_entities.insert(entity_id);
            } else {
                ctx.placeholder_entities.remove(&entity_id);
            }
            Ok(TranslationActions::forward_one(s2c_777::ADD_ENTITY, out))
        }
        s2c_767::CONTAINER_SET_CONTENT => {
            let out = containers::translate_container_set_content_767_to_777(
                payload,
                &mut ctx.containers,
                &ctx.remap,
                registry,
            )?;
            Ok(TranslationActions::forward_one(
                s2c_777::CONTAINER_SET_CONTENT,
                out,
            ))
        }
        s2c_767::CONTAINER_SET_SLOT => {
            let (pkt_id_777, out) = containers::translate_container_set_slot_767_to_777(
                payload,
                &mut ctx.containers,
                &ctx.remap,
                registry,
            )?;
            Ok(TranslationActions::forward_one(pkt_id_777, out))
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

            match channel.as_str() {
                "minecraft:brand" => Ok(TranslationActions::forward_one(
                    s2c_777::CUSTOM_PAYLOAD,
                    payload.to_vec(),
                )),
                "neoforge:advanced_open_screen" => {
                    handle_neoforge_advanced_open_screen(data, &ctx.remap)
                }
                "neoforge:advanced_container_set_data" => {
                    handle_neoforge_advanced_container_set_data(data, ctx.menu_extra_revision)
                }
                "neoforge:advanced_add_entity" => {
                    let _ = decode_neoforge_advanced_add_entity(data);
                    Ok(TranslationActions::drop_packet())
                }
                "neoforge:sync_attachments" => Ok(TranslationActions::drop_packet()),
                _ => Ok(TranslationActions::drop_packet()),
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
            crate::translate::text::translate_text_component_bytes(payload)?,
        )),
        s2c_767::SYSTEM_CHAT => {
            let mut r = Reader::new(payload);
            let mut w = Writer::with_capacity(payload.len());
            crate::translate::text::translate_text_component_767_to_777(&mut r, &mut w)?;
            w.bool(r.bool()?);
            Ok(TranslationActions::forward_one(s2c_777::SYSTEM_CHAT, w.data))
        }
        s2c_767::SET_ACTION_BAR_TEXT => Ok(TranslationActions::forward_one(
            s2c_777::SET_ACTION_BAR_TEXT,
            crate::translate::text::translate_text_component_bytes(payload)?,
        )),
        s2c_767::TAB_LIST => {
            let mut r = Reader::new(payload);
            let mut w = Writer::with_capacity(payload.len());
            crate::translate::text::translate_text_component_767_to_777(&mut r, &mut w)?;
            crate::translate::text::translate_text_component_767_to_777(&mut r, &mut w)?;
            Ok(TranslationActions::forward_one(s2c_777::TAB_LIST, w.data))
        }
        s2c_767::CHUNK_BATCH_START => Ok(TranslationActions::forward_one(
            s2c_777::CHUNK_BATCH_START,
            payload.to_vec(),
        )),
        s2c_767::CHUNK_BATCH_FINISHED => Ok(TranslationActions::forward_one(
            s2c_777::CHUNK_BATCH_FINISHED,
            payload.to_vec(),
        )),
        s2c_767::FORGET_LEVEL_CHUNK => {
            if let Ok(packed) = Reader::new(payload).i64() {
                invalidate_recent_blocks_in_chunk(
                    &mut ctx.recent_blocks,
                    packed as i32,
                    (packed >> 32) as i32,
                );
            }
            Ok(TranslationActions::forward_one(
                s2c_777::FORGET_LEVEL_CHUNK,
                payload.to_vec(),
            ))
        }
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
        s2c_767::SET_SUBTITLE_TEXT => Ok(TranslationActions::forward_one(
            s2c_777::SET_SUBTITLE_TEXT,
            crate::translate::text::translate_text_component_bytes(payload)?,
        )),
        s2c_767::GAME_EVENT => Ok(TranslationActions::forward_one(
            s2c_777::GAME_EVENT,
            payload.to_vec(),
        )),
        s2c_767::CHANGE_DIFFICULTY => {
            let mut r = Reader::new(payload);
            let difficulty = r.u8()?;
            let locked = r.bool()?;
            let mut w = Writer::with_capacity(2);
            w.varint(i32::from(difficulty));
            w.bool(locked);
            Ok(TranslationActions::forward_one(
                s2c_777::CHANGE_DIFFICULTY,
                w.data,
            ))
        }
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
        s2c_767::SET_HELD_SLOT => {
            let mut r = Reader::new(payload);
            let slot = r.i8()?;
            let mut w = Writer::with_capacity(5);
            w.varint(i32::from(slot));
            Ok(TranslationActions::forward_one(
                s2c_777::SET_HELD_SLOT,
                w.data,
            ))
        }
        s2c_767::CONTAINER_CLOSE => {
            let mut r = Reader::new(payload);
            let window_id = r.u8()?;
            ctx.containers.close_container(i32::from(window_id));
            let mut w = Writer::with_capacity(2);
            w.varint(i32::from(window_id));
            Ok(TranslationActions::forward_one(
                s2c_777::CONTAINER_CLOSE,
                w.data,
            ))
        }
        s2c_767::CONTAINER_SET_DATA => {
            let mut r = Reader::new(payload);
            let window_id = r.u8()?;
            let property = r.i16()?;
            let value = r.i16()?;
            let mut w = Writer::with_capacity(6);
            w.varint(i32::from(window_id));
            w.i16(property);
            w.i16(value);
            Ok(TranslationActions::forward_one(
                s2c_777::CONTAINER_SET_DATA,
                w.data,
            ))
        }
        s2c_767::BLOCK_CHANGED_ACK => Ok(TranslationActions::forward_one(
            s2c_777::BLOCK_CHANGED_ACK,
            payload.to_vec(),
        )),
        s2c_767::BLOCK_DESTRUCTION => Ok(TranslationActions::forward_one(
            s2c_777::BLOCK_DESTRUCTION,
            payload.to_vec(),
        )),
        s2c_767::BLOCK_ENTITY_DATA => {
            match block_entities::translate_block_entity_data_767_to_777(payload, &ctx.remap)? {
                Some(out) => Ok(TranslationActions::forward_one(
                    s2c_777::BLOCK_ENTITY_DATA,
                    out,
                )),
                None => Ok(TranslationActions::drop_packet()),
            }
        }
        s2c_767::BLOCK_EVENT => {
            match translate_block_event_767_to_777(payload, &ctx.remap, registry)? {
                Some(out) => Ok(TranslationActions::forward_one(s2c_777::BLOCK_EVENT, out)),
                None => Ok(TranslationActions::drop_packet()),
            }
        }
        s2c_767::LEVEL_EVENT => {
            let out = translate_level_event_767_to_777(payload, &ctx.remap, registry)?;
            Ok(TranslationActions::forward_one(s2c_777::LEVEL_EVENT, out))
        }
        s2c_767::PLAYER_INFO_REMOVE => {
            let out = players::translate_player_info_remove_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                s2c_777::PLAYER_INFO_REMOVE,
                out,
            ))
        }
        s2c_767::PLAYER_INFO_UPDATE => {
            let out = players::translate_player_info_update_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                s2c_777::PLAYER_INFO_UPDATE,
                out,
            ))
        }
        s2c_767::PLAYER_CHAT => {
            let idx = ctx.chat_global_index;
            ctx.chat_global_index = ctx.chat_global_index.wrapping_add(1);
            let out = players::translate_player_chat_767_to_777(payload, idx)?;
            Ok(TranslationActions::forward_one(s2c_777::PLAYER_CHAT, out))
        }
        s2c_767::DISGUISED_CHAT => {
            let out = players::translate_disguised_chat_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                s2c_777::DISGUISED_CHAT,
                out,
            ))
        }
        s2c_767::SET_ENTITY_DATA => {
            let mut peek = Reader::new(payload);
            let entity_id = peek.varint()?;
            let entity_type = ctx.entities.get(&entity_id).copied();
            let is_placeholder = ctx.placeholder_entities.contains(&entity_id);
            let out = entity_data::translate_set_entity_data_767_to_777_with_placeholder(
                payload,
                entity_type,
                is_placeholder,
                &ctx.remap,
                registry,
            )?;
            Ok(TranslationActions::forward_one(
                s2c_777::SET_ENTITY_DATA,
                out,
            ))
        }
        s2c_767::SET_ENTITY_LINK => Ok(TranslationActions::forward_one(
            s2c_777::SET_ENTITY_LINK,
            payload.to_vec(),
        )),
        s2c_767::SET_EQUIPMENT => {
            let out =
                entity_data::translate_set_equipment_767_to_777(payload, &ctx.remap, registry)?;
            Ok(TranslationActions::forward_one(s2c_777::SET_EQUIPMENT, out))
        }
        s2c_767::REMOVE_ENTITIES => {
            let mut r = Reader::new(payload);
            let count = r.count(r.remaining())?;
            for _ in 0..count {
                let entity_id = r.varint()?;
                ctx.entities.remove(&entity_id);
                ctx.placeholder_entities.remove(&entity_id);
                if ctx.vehicle_entity_id == Some(entity_id) {
                    ctx.in_vehicle = false;
                    ctx.vehicle_entity_id = None;
                }
            }
            Ok(TranslationActions::forward_one(
                s2c_777::REMOVE_ENTITIES,
                payload.to_vec(),
            ))
        }
        s2c_767::RESOURCE_PACK_POP => Ok(TranslationActions::forward_one(
            s2c_777::RESOURCE_PACK_POP,
            payload.to_vec(),
        )),
        s2c_767::RESOURCE_PACK_PUSH => {
            let out = translate_resource_pack_push_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                s2c_777::RESOURCE_PACK_PUSH,
                out,
            ))
        }
        s2c_767::SERVER_LINKS => {
            let out = translate_server_links_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(s2c_777::SERVER_LINKS, out))
        }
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
        s2c_767::OPEN_SCREEN => match containers::translate_open_screen_767_to_777(payload, &ctx.remap)? {
            containers::OpenScreenOutcome::Forward(out) => {
                Ok(TranslationActions::forward_one(s2c_777::OPEN_SCREEN, out))
            }
            containers::OpenScreenOutcome::Unsupported { container_id } => Ok(TranslationActions {
                reply_to_sender: vec![(c2s_767::CONTAINER_CLOSE, vec![container_id as u8])],
                ..TranslationActions::default()
            }),
        },
        s2c_767::OPEN_SIGN_EDITOR => {
            let mut r = Reader::new(payload);
            let pos = r.i64()?;
            let is_front = r.bool()?;
            let mut w = Writer::with_capacity(9);
            w.i64(pos);
            // Verified in sunrise-protocol SignSide: 0 = back, 1 = front.
            w.varint(i32::from(is_front));
            Ok(TranslationActions::forward_one(
                s2c_777::OPEN_SIGN_EDITOR,
                w.data,
            ))
        }
        s2c_767::TAKE_ITEM_ENTITY => Ok(TranslationActions::forward_one(
            s2c_777::TAKE_ITEM_ENTITY,
            payload.to_vec(),
        )),
        s2c_767::UPDATE_TAGS => {
            let out = tags::translate_update_tags_767_to_777(payload, &ctx.remap, registry)?;
            Ok(TranslationActions::forward_one(s2c_777::UPDATE_TAGS, out))
        }
        gameplay::ids_767::clientbound::UPDATE_MOB_EFFECT => {
            match gameplay::translate_update_mob_effect_767_to_777(payload, &ctx.remap)? {
                Some(out) => Ok(TranslationActions::forward_one(
                    gameplay::ids_777::clientbound::UPDATE_MOB_EFFECT,
                    out,
                )),
                None => Ok(TranslationActions::drop_packet()),
            }
        }
        gameplay::ids_767::clientbound::REMOVE_MOB_EFFECT => {
            match gameplay::translate_remove_mob_effect_767_to_777(payload, &ctx.remap)? {
                Some(out) => Ok(TranslationActions::forward_one(
                    gameplay::ids_777::clientbound::REMOVE_MOB_EFFECT,
                    out,
                )),
                None => Ok(TranslationActions::drop_packet()),
            }
        }
        gameplay::ids_767::clientbound::UPDATE_ATTRIBUTES => {
            let out = gameplay::translate_update_attributes_767_to_777(payload, &ctx.remap)?;
            Ok(TranslationActions::forward_one(
                gameplay::ids_777::clientbound::UPDATE_ATTRIBUTES,
                out,
            ))
        }
        gameplay::ids_767::clientbound::SET_PASSENGERS => {
            let (out, vehicle_id, passengers) =
                gameplay::translate_set_passengers_767_to_777(payload)?;
            if passengers.contains(&ctx.player_entity_id) {
                ctx.in_vehicle = true;
                ctx.vehicle_entity_id = Some(vehicle_id);
            } else if ctx.vehicle_entity_id == Some(vehicle_id) {
                ctx.in_vehicle = false;
                ctx.vehicle_entity_id = None;
            }
            Ok(TranslationActions::forward_one(
                gameplay::ids_777::clientbound::SET_PASSENGERS,
                out,
            ))
        }
        gameplay::ids_767::clientbound::MOVE_VEHICLE => {
            let out = gameplay::translate_move_vehicle_s2c_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                gameplay::ids_777::clientbound::MOVE_VEHICLE,
                out,
            ))
        }
        gameplay::ids_767::clientbound::HORSE_SCREEN_OPEN => {
            let out = gameplay::translate_mount_screen_open_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                gameplay::ids_777::clientbound::MOUNT_SCREEN_OPEN,
                out,
            ))
        }
        gameplay::ids_767::clientbound::MERCHANT_OFFERS => {
            let out = gameplay::translate_merchant_offers_767_to_777(
                payload,
                &ctx.remap,
                registry,
            )?;
            Ok(TranslationActions::forward_one(
                gameplay::ids_777::clientbound::MERCHANT_OFFERS,
                out,
            ))
        }
        gameplay::ids_767::clientbound::OPEN_BOOK => {
            let out = gameplay::translate_open_book_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                gameplay::ids_777::clientbound::OPEN_BOOK,
                out,
            ))
        }
        gameplay::ids_767::clientbound::COMMANDS => {
            let out = gameplay::translate_commands_767_to_777(payload, &ctx.remap, registry)?;
            Ok(TranslationActions::forward_one(
                gameplay::ids_777::clientbound::COMMANDS,
                out,
            ))
        }
        gameplay::ids_767::clientbound::COMMAND_SUGGESTIONS => {
            let out = gameplay::translate_command_suggestions_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                gameplay::ids_777::clientbound::COMMAND_SUGGESTIONS,
                out,
            ))
        }
        gameplay::ids_767::clientbound::COOLDOWN => {
            let out = gameplay::translate_cooldown_767_to_777(payload, &ctx.remap)?;
            Ok(TranslationActions::forward_one(
                gameplay::ids_777::clientbound::COOLDOWN,
                out,
            ))
        }
        gameplay::ids_767::clientbound::PLAYER_COMBAT_KILL => {
            let out = gameplay::translate_player_combat_kill_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                gameplay::ids_777::clientbound::PLAYER_COMBAT_KILL,
                out,
            ))
        }
        gameplay::ids_767::clientbound::RECIPE => {
            let packets = gameplay::translate_recipe_book_767_to_777(payload, &mut ctx.recipe_book)?;
            Ok(TranslationActions {
                forward: packets,
                ..TranslationActions::default()
            })
        }
        s2c_767::LEVEL_PARTICLES => {
            let out = particle::translate_level_particles_767_to_777(payload, &ctx.remap, registry)?;
            Ok(TranslationActions::forward_one(
                s2c_777::LEVEL_PARTICLES,
                out,
            ))
        }
        audio_fx::ids_767::SOUND => {
            match audio_fx::translate_sound_767_to_777(payload, &ctx.remap)? {
                Some(out) => Ok(TranslationActions::forward_one(audio_fx::ids_777::SOUND, out)),
                None => Ok(TranslationActions::drop_packet()),
            }
        }
        audio_fx::ids_767::SOUND_ENTITY => {
            match audio_fx::translate_sound_entity_767_to_777(payload, &ctx.remap)? {
                Some(out) => Ok(TranslationActions::forward_one(
                    audio_fx::ids_777::SOUND_ENTITY,
                    out,
                )),
                None => Ok(TranslationActions::drop_packet()),
            }
        }
        audio_fx::ids_767::STOP_SOUND => {
            let out = audio_fx::translate_stop_sound_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                audio_fx::ids_777::STOP_SOUND,
                out,
            ))
        }
        audio_fx::ids_767::EXPLODE => {
            let packets = audio_fx::translate_explode_767_to_777(payload, &ctx.remap, registry)?;
            Ok(TranslationActions {
                forward: packets,
                ..TranslationActions::default()
            })
        }
        hud::ids_767::clientbound::ADD_EXPERIENCE_ORB => {
            let packets = hud::translate_add_experience_orb_767_to_777(payload)?;
            Ok(TranslationActions {
                forward: packets,
                ..TranslationActions::default()
            })
        }
        hud::ids_767::clientbound::BOSS_EVENT => {
            let out = hud::translate_boss_event_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                hud::ids_777::clientbound::BOSS_EVENT,
                out,
            ))
        }
        hud::ids_767::clientbound::CLEAR_TITLES => {
            let out = hud::translate_clear_titles_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                hud::ids_777::clientbound::CLEAR_TITLES,
                out,
            ))
        }
        hud::ids_767::clientbound::DAMAGE_EVENT => {
            let out = hud::translate_damage_event_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                hud::ids_777::clientbound::DAMAGE_EVENT,
                out,
            ))
        }
        hud::ids_767::clientbound::INITIALIZE_BORDER => {
            let out = hud::translate_initialize_border_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                hud::ids_777::clientbound::INITIALIZE_BORDER,
                out,
            ))
        }
        hud::ids_767::clientbound::MAP_ITEM_DATA => {
            let out = hud::translate_map_item_data_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                hud::ids_777::clientbound::MAP_ITEM_DATA,
                out,
            ))
        }
        hud::ids_767::clientbound::RESET_SCORE => {
            let out = hud::translate_reset_score_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                hud::ids_777::clientbound::RESET_SCORE,
                out,
            ))
        }
        hud::ids_767::clientbound::SET_BORDER_CENTER => {
            let out = hud::translate_set_border_center_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                hud::ids_777::clientbound::SET_BORDER_CENTER,
                out,
            ))
        }
        hud::ids_767::clientbound::SET_BORDER_LERP_SIZE => {
            let out = hud::translate_set_border_lerp_size_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                hud::ids_777::clientbound::SET_BORDER_LERP_SIZE,
                out,
            ))
        }
        hud::ids_767::clientbound::SET_BORDER_SIZE => {
            let out = hud::translate_set_border_size_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                hud::ids_777::clientbound::SET_BORDER_SIZE,
                out,
            ))
        }
        hud::ids_767::clientbound::SET_BORDER_WARNING_DELAY => {
            let out = hud::translate_set_border_warning_delay_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                hud::ids_777::clientbound::SET_BORDER_WARNING_DELAY,
                out,
            ))
        }
        hud::ids_767::clientbound::SET_BORDER_WARNING_DISTANCE => {
            let out = hud::translate_set_border_warning_distance_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                hud::ids_777::clientbound::SET_BORDER_WARNING_DISTANCE,
                out,
            ))
        }
        hud::ids_767::clientbound::SET_DISPLAY_OBJECTIVE => {
            let out = hud::translate_set_display_objective_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                hud::ids_777::clientbound::SET_DISPLAY_OBJECTIVE,
                out,
            ))
        }
        hud::ids_767::clientbound::SET_OBJECTIVE => {
            let out = hud::translate_set_objective_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                hud::ids_777::clientbound::SET_OBJECTIVE,
                out,
            ))
        }
        hud::ids_767::clientbound::SET_PLAYER_TEAM => {
            let out = hud::translate_set_player_team_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                hud::ids_777::clientbound::SET_PLAYER_TEAM,
                out,
            ))
        }
        hud::ids_767::clientbound::SET_SCORE => {
            let out = hud::translate_set_score_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                hud::ids_777::clientbound::SET_SCORE,
                out,
            ))
        }
        hud::ids_767::clientbound::SET_TITLE_TEXT => {
            let out = hud::translate_set_title_text_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                hud::ids_777::clientbound::SET_TITLE_TEXT,
                out,
            ))
        }
        hud::ids_767::clientbound::SET_TITLES_ANIMATION => {
            let out = hud::translate_set_titles_animation_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                hud::ids_777::clientbound::SET_TITLES_ANIMATION,
                out,
            ))
        }
        hud::ids_767::clientbound::UPDATE_ADVANCEMENTS => {
            let out = hud::translate_update_advancements_767_to_777(payload, &ctx.remap, registry)?;
            Ok(TranslationActions::forward_one(
                hud::ids_777::clientbound::UPDATE_ADVANCEMENTS,
                out,
            ))
        }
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

/// Bridge `neoforge:advanced_open_screen` (`window_id: VarInt, menu: VarInt, title: Component,
/// extra: ByteArray`) to Sunrise `OPEN_SCREEN` when `menu` resolves to a supported vanilla menu
/// (including runtime-overridden IDs); log and drop non-vanilla or malformed payloads safely.
fn handle_neoforge_advanced_open_screen(
    data: &[u8],
    remap: &RemapTable,
) -> WireResult<TranslationActions> {
    let mut r = Reader::new(data);
    let parsed = (|| -> WireResult<(i32, i32, Vec<u8>)> {
        let window_id = r.varint()?;
        let menu_767 = r.varint()?;
        let mut title_out = Writer::new();
        crate::translate::text::translate_text_component_767_to_777(&mut r, &mut title_out)?;
        let _extra = r.byte_array(8 * 1024 * 1024)?;
        Ok((window_id, menu_767, title_out.data))
    })();
    let (window_id, menu_767, title_bytes) = match parsed {
        Ok(fields) => fields,
        Err(err) => {
            eprintln!("[nf-bridge] dropping malformed neoforge:advanced_open_screen: {err:?}");
            return Ok(TranslationActions::drop_packet());
        }
    };
    if let Some(mapped_menu) = remap.remap_menu(menu_767).filter(|&m| m >= 0) {
        let mut w = Writer::with_capacity(title_bytes.len() + 10);
        w.varint(window_id);
        w.varint(mapped_menu);
        w.bytes(&title_bytes);
        Ok(TranslationActions::forward_one(s2c_777::OPEN_SCREEN, w.data))
    } else {
        diag::warn_once(
            "unsupported_menu",
            &format!("adv_menu_{menu_767}"),
            &format!(
                "dropping neoforge:advanced_open_screen for non-vanilla menu id {menu_767} (window {window_id}); sending CONTAINER_CLOSE"
            ),
        );
        Ok(TranslationActions {
            reply_to_sender: vec![(c2s_767::CONTAINER_CLOSE, vec![window_id as u8])],
            ..TranslationActions::default()
        })
    }
}

/// Bridge `neoforge:advanced_container_set_data` (`container_id: u8, data_id: i16, value: VarInt`)
/// to Sunrise `sunrise:menu_data` (`DataSlot`) when out of `i16` range and the client negotiated
/// `menu_extra_revision >= 2`; otherwise emit `CONTAINER_SET_DATA` clamped to `i16`.
fn handle_neoforge_advanced_container_set_data(
    data: &[u8],
    menu_extra_revision: u8,
) -> WireResult<TranslationActions> {
    let mut r = Reader::new(data);
    let container_id = r.u8()?;
    let data_id = r.i16()?;
    let value = r.varint()?;
    let out_of_i16 = value < i32::from(i16::MIN) || value > i32::from(i16::MAX);
    if out_of_i16 && menu_extra_revision >= SUNRISE_MENU_EXTRA_LIVE_DATA_REVISION && data_id >= 0 {
        let mut body = Writer::with_capacity(11);
        body.varint(i32::from(container_id));
        body.u16(data_id as u16);
        body.i32(value);
        let mut w = Writer::with_capacity(SUNRISE_MENU_DATA_CHANNEL.len() + body.data.len() + 4);
        w.string(SUNRISE_MENU_DATA_CHANNEL);
        w.bytes(&body.data);
        return Ok(TranslationActions::forward_one(
            s2c_777::CUSTOM_PAYLOAD,
            w.data,
        ));
    }
    if out_of_i16 {
        diag::warn_once(
            "container_data_clamped",
            &format!("container_{container_id}_{data_id}"),
            &format!(
                "clamping neoforge:advanced_container_set_data value {value} to i16 for container {container_id} slot {data_id} (menu_extra_revision={menu_extra_revision})"
            ),
        );
    }
    let clamped = value.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
    let mut w = Writer::with_capacity(9);
    w.varint(i32::from(container_id));
    w.i16(data_id);
    w.i16(clamped);
    Ok(TranslationActions::forward_one(
        s2c_777::CONTAINER_SET_DATA,
        w.data,
    ))
}

const MAX_RECENT_BLOCKS: usize = 4096;

fn record_recent_block(recent_blocks: &mut std::collections::HashMap<i64, u32>, pos: i64, state_767: u32) {
    if recent_blocks.len() >= MAX_RECENT_BLOCKS && !recent_blocks.contains_key(&pos) {
        if let Some(&first_key) = recent_blocks.keys().next() {
            recent_blocks.remove(&first_key);
        }
    }
    recent_blocks.insert(pos, state_767);
}

fn invalidate_recent_blocks_in_chunk(
    recent_blocks: &mut std::collections::HashMap<i64, u32>,
    chunk_x: i32,
    chunk_z: i32,
) {
    if recent_blocks.is_empty() {
        return;
    }
    recent_blocks.retain(|&pos, _| {
        let bx = (pos >> 38) as i32;
        let bz = ((pos << 26) >> 38) as i32;
        (bx >> 4) != chunk_x || (bz >> 4) != chunk_z
    });
}

fn record_section_blocks(recent_blocks: &mut std::collections::HashMap<i64, u32>, payload: &[u8]) {
    let mut r = Reader::new(payload);
    let Ok(section_pos) = r.i64() else {
        return;
    };
    let Ok(count) = r.count(4096) else {
        return;
    };
    let sec_x = (section_pos >> 42) as i64;
    let sec_y = (section_pos << 44 >> 44) as i64;
    let sec_z = (section_pos << 22 >> 42) as i64;
    for _ in 0..count {
        let Ok(entry) = r.varlong() else {
            return;
        };
        let entry = entry as u64;
        let local_pos = entry & 0xFFF;
        let state = (entry >> 12) as u32;
        let lx = ((local_pos >> 8) & 0xF) as i64;
        let lz = ((local_pos >> 4) & 0xF) as i64;
        let ly = (local_pos & 0xF) as i64;
        let bx = (sec_x << 4) | lx;
        let by = (sec_y << 4) | ly;
        let bz = (sec_z << 4) | lz;
        let packed = ((bx & 0x3FFFFFF) << 38) | ((bz & 0x3FFFFFF) << 12) | (by & 0xFFF);
        record_recent_block(recent_blocks, packed, state);
    }
}

/// Validate and consume `neoforge:advanced_add_entity` (`entity_id: VarInt, data: ByteArray`).
fn decode_neoforge_advanced_add_entity(data: &[u8]) -> WireResult<(i32, Vec<u8>)> {
    let mut r = Reader::new(data);
    let entity_id = r.varint()?;
    let extra = r.byte_array(8 * 1024 * 1024)?;
    Ok((entity_id, extra))
}

fn lookup_dimension_info(
    dimension_types: &[(String, DimensionInfo)],
    dim_type: i32,
    dimension: &str,
) -> DimensionInfo {
    if dim_type >= 0 {
        if let Some((_, info)) = dimension_types.get(dim_type as usize) {
            return *info;
        }
    }
    match dimension {
        "minecraft:the_nether" => DimensionInfo {
            min_y: 0,
            height: 256,
            sea_level: 32,
        },
        "minecraft:the_end" => DimensionInfo {
            min_y: 0,
            height: 256,
            sea_level: 0,
        },
        _ => DimensionInfo {
            min_y: -64,
            height: 384,
            sea_level: 63,
        },
    }
}

fn translate_spawn_info(
    r: &mut Reader<'_>,
    w: &mut Writer,
    dimension_types: &[(String, DimensionInfo)],
) -> WireResult<(String, DimensionInfo)> {
    let dim_type = r.varint()?;
    let dimension = r.string(256)?;
    let seed = r.i64()?;
    let game_type = r.u8()?;
    let prev_game_type = r.i8()?;
    let is_debug = r.bool()?;
    let is_flat = r.bool()?;
    let has_death = r.bool()?;
    let info = lookup_dimension_info(dimension_types, dim_type, &dimension);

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
    w.varint(info.sea_level);
    Ok((dimension, info))
}

/// Translate `Login` (JoinGame) from 767 to 777.
pub fn translate_login_767_to_777(
    payload: &[u8],
    dimension_types: &[(String, DimensionInfo)],
) -> WireResult<(Vec<u8>, String, i32, DimensionInfo)> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len() + 8);

    let entity_id = r.i32()?;
    w.i32(entity_id); // entity_id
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

    let (dimension, dim_info) = translate_spawn_info(&mut r, &mut w, dimension_types)?;
    // Sunrise 777 `Login` includes `online_mode: bool` right before `enforces_secure_chat`.
    w.bool(false);
    w.bool(r.bool()?); // enforces_secure_chat
    Ok((w.data, dimension, entity_id, dim_info))
}

/// Translate `Respawn` from 767 to 777.
pub fn translate_respawn_767_to_777(
    payload: &[u8],
    dimension_types: &[(String, DimensionInfo)],
) -> WireResult<(Vec<u8>, String, DimensionInfo)> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len() + 8);
    let (dimension, dim_info) = translate_spawn_info(&mut r, &mut w, dimension_types)?;
    w.u8(r.u8()?); // data_to_keep
    Ok((w.data, dimension, dim_info))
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

    // Block entities: remap type IDs, drop removed types (e.g. minecraft:bed), and translate NBT.
    let be_count = r.count(65536)?;
    let mut block_entities_out = Vec::with_capacity(be_count.min(256));
    for _ in 0..be_count {
        let packed_xz = r.u8()?; // packed xz
        let y = r.i16()?; // y
        let be_type_767 = r.varint()?; // type
        let nbt = read_nbt_value(&mut r)?;
        let Some(be_type_777) =
            block_entities::translate_block_entity_type_767_to_777(be_type_767)
        else {
            continue;
        };
        let translated_nbt = block_entities::translate_block_entity_nbt(be_type_767, nbt);
        let mut nw = Writer::new();
        write_nbt_value(&mut nw, &translated_nbt);
        block_entities_out.push((packed_xz, y, be_type_777, nw.data));
    }
    w.varint(block_entities_out.len() as i32);
    for (packed_xz, y, be_type_777, nbt_bytes) in block_entities_out {
        w.u8(packed_xz);
        w.i16(y);
        w.varint(be_type_777);
        w.bytes(&nbt_bytes);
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

/// Defensive upper bound on vertical chunk sections per chunk packet (`256 * 16 = 4096` blocks tall).
const MAX_CHUNK_SECTIONS: usize = 256;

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
    // The buffer holds only the serialized chunk sections, so drain it completely instead of
    // truncating at `section_count` if a modded dimension fell back to the default height.
    let max_sections = section_count.max(MAX_CHUNK_SECTIONS);
    let mut translated = 0usize;
    while r.remaining() > 0 {
        if translated >= max_sections {
            return Err(WireError::LimitExceeded("chunk section count"));
        }
        translated += 1;
        let non_empty_blocks = r.i16()?;
        let mut block_buf = Writer::new();
        let fluids_count = translate_paletted_767_to_777(
            &mut r,
            &mut block_buf,
            4096,
            4,
            8,
            block_global_bits,
            Some((remap, registry)),
        )?;
        w.i16(non_empty_blocks);
        w.i16(fluids_count);
        w.bytes(&block_buf.data);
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
) -> WireResult<i16> {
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
        let fluids_count = if block_remapper.is_some()
            && mapped >= 0
            && crate::vanilla_registries::is_fluid_bearing_block_state_777(mapped as u32)
        {
            entries as i16
        } else {
            0
        };
        return Ok(fluids_count);
    }

    if bits <= max_indirect {
        w.u8(bits);
        let palette_len = r.count(65536)?;
        w.varint(palette_len as i32);
        let mut palette_is_fluid = if block_remapper.is_some() {
            Vec::with_capacity(palette_len)
        } else {
            Vec::new()
        };
        for _ in 0..palette_len {
            let id = r.varint()?;
            let mapped = match block_remapper {
                Some((remap, reg)) if id >= 0 => remap.remap_block_state(id as u32, reg) as i32,
                _ => id,
            };
            if block_remapper.is_some() {
                palette_is_fluid.push(
                    mapped >= 0
                        && crate::vanilla_registries::is_fluid_bearing_block_state_777(
                            mapped as u32,
                        ),
                );
            }
            w.varint(mapped);
        }

        let effective_bits = bits.max(min_indirect);
        let values_per_long = 64 / (effective_bits as usize);
        let expected_longs = entries.div_ceil(values_per_long);
        let data_len = r.count(65536)?;
        let longs = r.fixed_longs(data_len)?;

        let mut fluids_count: i16 = 0;
        if block_remapper.is_some() && palette_is_fluid.iter().any(|&f| f) {
            let eff_bits_usize = effective_bits as usize;
            let mask = (1u64 << eff_bits_usize) - 1;
            for idx in 0..entries {
                let long_idx = idx / values_per_long;
                let bit_offset = (idx % values_per_long) * eff_bits_usize;
                let palette_idx = ((longs.get(long_idx).copied().unwrap_or(0) as u64)
                    >> bit_offset)
                    & mask;
                if palette_is_fluid
                    .get(palette_idx as usize)
                    .copied()
                    .unwrap_or(false)
                {
                    fluids_count += 1;
                }
            }
        }

        // 777 omits the VarInt length prefix on paletted data arrays (length is computed from bits).
        for i in 0..expected_longs {
            w.i64(*longs.get(i).unwrap_or(&0));
        }
        return Ok(fluids_count);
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
        return Ok(0);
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

    let mut fluids_count: i16 = 0;
    let mut out_longs = vec![0u64; expected_longs];
    for idx in 0..entries {
        let src_long_idx = idx / src_values_per_long;
        let src_bit_offset = (idx % src_values_per_long) * src_bits;
        let raw_val = ((longs.get(src_long_idx).copied().unwrap_or(0) as u64) >> src_bit_offset)
            & src_mask;
        let mapped_val = match block_remapper {
            Some((remap, reg)) => {
                let mapped = remap.remap_block_state(raw_val as u32, reg);
                if crate::vanilla_registries::is_fluid_bearing_block_state_777(mapped) {
                    fluids_count += 1;
                }
                u64::from(mapped)
            }
            None => raw_val,
        };
        let dst_long_idx = idx / dst_values_per_long;
        let dst_bit_offset = (idx % dst_values_per_long) * dst_bits_usize;
        out_longs[dst_long_idx] |= (mapped_val & dst_mask) << dst_bit_offset;
    }

    for long in out_longs {
        w.i64(long as i64);
    }
    Ok(fluids_count)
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

/// Translate `BlockEvent` (`767` `0x08` -> `777` `7`), remapping `block_id` through
/// [`RemapTable::remap_block_registry`] so both vanilla and modded blocks resolve.
fn translate_block_event_767_to_777(
    payload: &[u8],
    remap: &RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<Option<Vec<u8>>> {
    let mut r = Reader::new(payload);
    let pos = r.i64()?;
    let action_id = r.u8()?;
    let action_param = r.u8()?;
    let block_id = r.varint()?;
    let mapped_block = if block_id >= 0 {
        let Some(mapped) = remap.remap_block_registry_opt(block_id as u32, registry) else {
            return Ok(None);
        };
        mapped as i32
    } else {
        block_id
    };
    let mut w = Writer::with_capacity(payload.len() + 4);
    w.i64(pos);
    w.u8(action_id);
    w.u8(action_param);
    w.varint(mapped_block);
    Ok(Some(w.data))
}

/// Translate `LevelEvent` (`767` `0x28` -> `777` `47`), remapping `data` as a block state
/// when `event == 2001` (block break particles).
fn translate_level_event_767_to_777(
    payload: &[u8],
    remap: &RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let event = r.i32()?;
    let pos = r.i64()?;
    let data = r.i32()?;
    let global = r.bool()?;
    let mapped_data = if event == 2001 && data >= 0 {
        remap.remap_block_state(data as u32, registry) as i32
    } else {
        data
    };
    let mut w = Writer::with_capacity(17);
    w.i32(event);
    w.i64(pos);
    w.i32(mapped_data);
    w.bool(global);
    Ok(w.data)
}

/// Translate `AddEntity` (`767 -> 777`), remapping modded entity type IDs, remapping
/// `falling_block` block state data, and converting velocity to `LpVec3`.
#[cfg(test)]
pub fn translate_add_entity_767_to_777(
    payload: &[u8],
    remap: &RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<Vec<u8>> {
    let session = crate::api::SessionInfo::new("test:25565", "Tester", [0u8; 16]);
    translate_add_entity_with_info(payload, &session, remap, registry).map(|(out, _, _, _)| out)
}

fn translate_add_entity_with_info(
    payload: &[u8],
    session: &crate::api::SessionInfo,
    remap: &RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<(Vec<u8>, i32, i32, bool)> {
    let mut r = Reader::new(payload);
    let entity_id = r.varint()?;
    let uuid = r.uuid()?;
    let entity_type = r.varint()?;
    let outcome =
        remap.remap_entity_with_context(entity_type, Some(session), Some(entity_id), registry);
    let mapped_type = outcome.id_777;
    let x = r.f64()?;
    let y = r.f64()?;
    let z = r.f64()?;
    let pitch = r.u8()?;
    let yaw = r.u8()?;
    let head_yaw = r.u8()?;
    let data = r.varint()?;
    let mapped_data = if entity_type == crate::vanilla_registries::ENTITY_767_FALLING_BLOCK
        && data >= 0
    {
        remap.remap_block_state(data as u32, registry) as i32
    } else {
        data
    };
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
    w.varint(mapped_data);
    Ok((w.data, entity_id, entity_type, outcome.is_placeholder))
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
    let yaw = r.i8()?;
    let pitch = r.i8()?;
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

/// Translate `ContainerSetContent` (`767 -> 777`), remapping modded item IDs and
/// translating data component patches via [`crate::translate::item`].
///
/// If an unknown/modded component forces draining the remaining buffer, trailing slots
/// (plus the carried slot) are padded with empty `0` slots so multi-slot packets never
/// trigger a fatal `UnexpectedEof`.
#[cfg(test)]
pub fn translate_container_set_content_767_to_777(
    payload: &[u8],
    remap: &RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<Vec<u8>> {
    let mut cache = containers::ContainerShadowCache::new();
    containers::translate_container_set_content_767_to_777(payload, &mut cache, remap, registry)
}

/// Translate `ContainerSetSlot` (`767 -> 777`), remapping modded item IDs and components.
#[cfg(test)]
pub fn translate_container_set_slot_767_to_777(
    payload: &[u8],
    remap: &RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<(i32, Vec<u8>)> {
    let mut cache = containers::ContainerShadowCache::new();
    containers::translate_container_set_slot_767_to_777(payload, &mut cache, remap, registry)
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
        let (sid, sout) = translate_container_set_slot_767_to_777(&sw.data, &remap, &reg).unwrap();
        assert_eq!(sid, s2c_777::CONTAINER_SET_SLOT);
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
        ctx.set_state(ProtocolState::Play);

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
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        let mut mw = Writer::new();
        mw.f64(10.0);
        mw.f64(64.0);
        mw.f64(-5.0);
        mw.u8(0x03); // on_ground + horizontal_collision

        let m_act = translate_c2s(&mut ctx, c2s_777::MOVE_PLAYER_POS, &mw.data, &BridgeRegistry::new()).unwrap();
        assert_eq!(m_act.forward[0].0, c2s_767::MOVE_PLAYER_POS);
        assert_eq!(m_act.forward[0].1.len(), 25);
        assert_eq!(m_act.forward[0].1[24], 1);

        let chat = translate_c2s(&mut ctx, c2s_777::CHAT, b"hello\x00", &BridgeRegistry::new()).unwrap();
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

        let (lout, dim, entity_id, info) = translate_login_767_to_777(&lw.data, &[]).unwrap();
        assert_eq!(dim, "minecraft:overworld");
        assert_eq!(entity_id, 7);
        assert_eq!(info.sea_level, 63);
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

        // 5 inventory slots + 1 carried slot:
        // slot 0: plain modded item
        // slot 1: removed-only component patches (12 -> 16, 15 dropped; stays aligned!)
        // slot 2: vanilla item with valid added component (damage = 5; stays aligned!)
        // slot 3: plain item after added-component slot (still translated!)
        // slot 4: unknown modded component id 99 + arbitrary bytes (drains rest, pads carried)
        let mut pw = Writer::new();
        pw.u8(0); // window_id
        pw.varint(7); // state_id
        pw.varint(5); // slot_count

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
        pw.varint(12); // attribute_modifiers -> 16
        pw.varint(15); // hide_tooltip -> dropped

        // slot 2 (valid added damage = 5)
        pw.varint(5);
        pw.varint(42);
        pw.varint(1);
        pw.varint(0);
        pw.varint(3); // damage
        pw.varint(5);

        // slot 3 (plain item after valid component slot)
        pw.varint(2);
        pw.varint(42);
        pw.varint(0);
        pw.varint(0);

        // slot 4 (added = 1, unknown modded component id 99 + arbitrary bytes)
        pw.varint(1);
        pw.varint(2_000);
        pw.varint(1);
        pw.varint(0);
        pw.bytes(&[99, 0xDE, 0xAD, 0xBE, 0xEF, 0x01, 0x02]);

        let out = translate_container_set_content_767_to_777(&pw.data, &remap, &reg).unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), 0); // window_id
        assert_eq!(r.varint().unwrap(), 7); // state_id
        assert_eq!(r.varint().unwrap(), 5); // slot_count

        // slot 0
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.varint().unwrap(), 888);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);

        // slot 1 (12 -> 16, 15 dropped)
        assert_eq!(r.varint().unwrap(), 3);
        assert_eq!(r.varint().unwrap(), 10);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.varint().unwrap(), 16);

        // slot 2 (damage = 5 preserved; vanilla item 42 maps to 69 in 26.3)
        assert_eq!(r.varint().unwrap(), 5);
        assert_eq!(r.varint().unwrap(), 69);
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 3);
        assert_eq!(r.varint().unwrap(), 5);

        // slot 3 (survived after valid added component in slot 2!)
        assert_eq!(r.varint().unwrap(), 2);
        assert_eq!(r.varint().unwrap(), 69);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);

        // slot 4 (item emitted with 0 components after unknown modded id 99)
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
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        let mut w = Writer::new();
        w.varint(42);
        w.f64(1.0);
        w.f64(64.0);
        w.f64(-2.0);
        w.f32(90.0);
        w.f32(0.0);
        let actions = translate_c2s(&mut ctx, c2s_777::ACCEPT_TELEPORTATION, &w.data, &BridgeRegistry::new()).unwrap();
        assert_eq!(actions.forward.len(), 1);
        assert_eq!(actions.forward[0].0, c2s_767::ACCEPT_TELEPORTATION);
        let mut r = Reader::new(&actions.forward[0].1);
        assert_eq!(r.varint().unwrap(), 42);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn strips_last_seen_checksum_from_777_chat_and_signed_command() {
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        let sample = vec![0x05, b'h', b'e', b'l', b'l', b'o', 0xAB];
        let chat = translate_c2s(&mut ctx, c2s_777::CHAT, &sample, &BridgeRegistry::new()).unwrap();
        assert_eq!(chat.forward, vec![(c2s_767::CHAT, sample[..6].to_vec())]);

        let cmd = translate_c2s(&mut ctx, c2s_777::CHAT_COMMAND_SIGNED, &sample, &BridgeRegistry::new()).unwrap();
        assert_eq!(
            cmd.forward,
            vec![(c2s_767::CHAT_COMMAND_SIGNED, sample[..6].to_vec())]
        );
    }

    #[test]
    fn strips_world_border_bool_from_777_use_item_on() {
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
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
        let actions = translate_c2s(&mut ctx, c2s_777::USE_ITEM_ON, &w.data, &BridgeRegistry::new()).unwrap();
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
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        // PlayerAction: 0 -> 0, 1 -> drop, 3 (STOP_DESTROY) -> 2, 8 (STAB) -> drop
        let mut stop = Writer::new();
        stop.varint(3);
        stop.i64(0);
        stop.u8(1);
        stop.varint(9);
        let out = translate_c2s(&mut ctx, c2s_777::PLAYER_ACTION, &stop.data, &BridgeRegistry::new()).unwrap();
        let mut r = Reader::new(&out.forward[0].1);
        assert_eq!(r.varint().unwrap(), 2);

        let mut drop_dir = Writer::new();
        drop_dir.varint(1);
        drop_dir.i64(0);
        drop_dir.u8(1);
        drop_dir.varint(9);
        assert!(translate_c2s(&mut ctx, c2s_777::PLAYER_ACTION, &drop_dir.data, &BridgeRegistry::new())
            .unwrap()
            .forward
            .is_empty());

        // PlayerCommand: 0 -> 2, 1 -> 3, 6 -> 8; out-of-range -1 and 7 -> drop.
        for (action_777, expected_767) in [(0, Some(2)), (1, Some(3)), (6, Some(8)), (-1, None), (7, None)] {
            let mut cmd = Writer::new();
            cmd.varint(10);
            cmd.varint(action_777);
            cmd.varint(0);
            let out = translate_c2s(&mut ctx, c2s_777::PLAYER_COMMAND, &cmd.data, &BridgeRegistry::new()).unwrap();
            match expected_767 {
                Some(exp) => {
                    assert_eq!(out.forward.len(), 1);
                    assert_eq!(out.forward[0].0, c2s_767::PLAYER_COMMAND);
                    let mut r = Reader::new(&out.forward[0].1);
                    assert_eq!(r.varint().unwrap(), 10);
                    assert_eq!(r.varint().unwrap(), exp);
                    assert_eq!(r.varint().unwrap(), 0);
                }
                None => assert!(out.forward.is_empty(), "expected drop for action {action_777}"),
            }
        }
    }

    #[test]
    fn routes_set_simulation_distance_0x62_and_set_subtitle_text_0x63() {
        let reg = BridgeRegistry::new();
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        ctx.set_state(ProtocolState::Play);

        let mut sim = Writer::new();
        sim.varint(12);
        let sim_act = translate_s2c(&mut ctx, 0x62, &sim.data, &reg).unwrap();
        assert_eq!(sim_act.forward, vec![(s2c_777::SET_SIMULATION_DISTANCE, sim.data)]);

        let mut sub = Writer::new();
        write_nbt_text(&mut sub, "Wave 1A");
        let sub_act = translate_s2c(&mut ctx, 0x63, &sub.data, &reg).unwrap();
        assert_eq!(sub_act.forward, vec![(s2c_777::SET_SUBTITLE_TEXT, sub.data)]);
    }

    #[test]
    fn teleport_entity_preserves_negative_yaw_and_pitch() {
        let mut w = Writer::new();
        w.varint(77);
        w.f64(1.5);
        w.f64(64.0);
        w.f64(-3.25);
        w.i8(-64); // -90.0 deg
        w.i8(-32); // -45.0 deg
        w.bool(true);

        let out = translate_teleport_entity_767_to_777(&w.data).unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), 77);
        assert_eq!(r.f64().unwrap(), 1.5);
        assert_eq!(r.f64().unwrap(), 64.0);
        assert_eq!(r.f64().unwrap(), -3.25);
        assert_eq!(r.f64().unwrap(), 0.0);
        assert_eq!(r.f64().unwrap(), 0.0);
        assert_eq!(r.f64().unwrap(), 0.0);
        assert!((r.f32().unwrap() - (-90.0)).abs() < 1e-4);
        assert!((r.f32().unwrap() - (-45.0)).abs() < 1e-4);
        assert_eq!(r.i32().unwrap(), 0);
        assert!(r.bool().unwrap());
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn converts_five_type_width_mismatches_including_high_window_ids_and_sign_side() {
        let reg = BridgeRegistry::new();
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        ctx.set_state(ProtocolState::Play);

        // 1. S2C CONTAINER_CLOSE (0x12 -> 17): u8(200) -> VarInt(200)
        let close_s2c = translate_s2c(&mut ctx, s2c_767::CONTAINER_CLOSE, &[200], &reg).unwrap();
        assert_eq!(close_s2c.forward.len(), 1);
        assert_eq!(close_s2c.forward[0].0, s2c_777::CONTAINER_CLOSE);
        let mut r = Reader::new(&close_s2c.forward[0].1);
        assert_eq!(r.varint().unwrap(), 200);
        assert_eq!(r.remaining(), 0);

        // 1b. C2S CONTAINER_CLOSE (19 -> 0x0F): VarInt(200) -> u8(200)
        let mut cw = Writer::new();
        cw.varint(200);
        let close_c2s = translate_c2s(&mut ctx, c2s_777::CONTAINER_CLOSE, &cw.data, &BridgeRegistry::new()).unwrap();
        assert_eq!(close_c2s.forward, vec![(c2s_767::CONTAINER_CLOSE, vec![200])]);

        // 2. S2C CONTAINER_SET_DATA (0x14 -> 19): u8(200), i16, i16 -> VarInt(200), i16, i16
        let mut dw = Writer::new();
        dw.u8(200);
        dw.i16(3);
        dw.i16(-12);
        let data_act = translate_s2c(&mut ctx, s2c_767::CONTAINER_SET_DATA, &dw.data, &reg).unwrap();
        assert_eq!(data_act.forward[0].0, s2c_777::CONTAINER_SET_DATA);
        let mut r = Reader::new(&data_act.forward[0].1);
        assert_eq!(r.varint().unwrap(), 200);
        assert_eq!(r.i16().unwrap(), 3);
        assert_eq!(r.i16().unwrap(), -12);
        assert_eq!(r.remaining(), 0);

        // 3. S2C SET_HELD_SLOT (0x53 -> 107): i8 -> VarInt
        let held_act = translate_s2c(&mut ctx, s2c_767::SET_HELD_SLOT, &[5], &reg).unwrap();
        assert_eq!(held_act.forward[0].0, s2c_777::SET_HELD_SLOT);
        let mut r = Reader::new(&held_act.forward[0].1);
        assert_eq!(r.varint().unwrap(), 5);
        assert_eq!(r.remaining(), 0);

        // 4. S2C CHANGE_DIFFICULTY (0x0B -> 10): u8, bool -> VarInt, bool
        let mut diff_w = Writer::new();
        diff_w.u8(3); // Hard
        diff_w.bool(true);
        let diff_act = translate_s2c(&mut ctx, s2c_767::CHANGE_DIFFICULTY, &diff_w.data, &reg).unwrap();
        assert_eq!(diff_act.forward[0].0, s2c_777::CHANGE_DIFFICULTY);
        let mut r = Reader::new(&diff_act.forward[0].1);
        assert_eq!(r.varint().unwrap(), 3);
        assert!(r.bool().unwrap());
        assert_eq!(r.remaining(), 0);

        // 5. S2C OPEN_SIGN_EDITOR (0x34 -> 61): pos, bool -> pos, SignSide VarInt (1=front, 0=back)
        for (is_front, expected_varint) in [(true, 1), (false, 0)] {
            let mut sw = Writer::new();
            sw.i64(0x0102_0304_0506_0708);
            sw.bool(is_front);
            let sign_act = translate_s2c(&mut ctx, s2c_767::OPEN_SIGN_EDITOR, &sw.data, &reg).unwrap();
            assert_eq!(sign_act.forward[0].0, s2c_777::OPEN_SIGN_EDITOR);
            let mut r = Reader::new(&sign_act.forward[0].1);
            assert_eq!(r.i64().unwrap(), 0x0102_0304_0506_0708);
            assert_eq!(r.varint().unwrap(), expected_varint);
            assert_eq!(r.remaining(), 0);
        }
    }

    #[test]
    fn split_state_reconfiguration_keeps_c2s_in_play_and_avoids_query_race() {
        use crate::translate::configuration::{
            encode_sunrise_payloads_query, s2c_767 as cfg_s2c, SunrisePayloadState,
        };

        let reg = BridgeRegistry::new();
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        ctx.set_state(ProtocolState::Play);

        // Seed an incomplete neoforge:split fragment to ensure reset_split clears it.
        let mut frag = Writer::new();
        frag.varint(4);
        frag.u8(1); // First
        frag.bytes(b"abc");
        ctx.negotiator.feed_split_part(&frag.data).unwrap();

        // S2C StartConfiguration transitions ONLY s2c_state and appends sunrise:payloads Query.
        let start_act = ctx
            .translate_s2c(s2c_767::START_CONFIGURATION, &[], &reg)
            .unwrap();
        assert_eq!(ctx.s2c_state, ProtocolState::Configuration);
        assert_eq!(ctx.c2s_state, ProtocolState::Play);
        assert_eq!(
            start_act.forward,
            vec![
                (s2c_777::START_CONFIGURATION, Vec::new()),
                encode_sunrise_payloads_query(),
                crate::translate::configuration::encode_menu_extra_query(),
            ]
        );
        assert_eq!(
            ctx.sunrise_payloads,
            SunrisePayloadState::AwaitingOffer {
                pending_finish: None,
            }
        );

        // Partial split buffer must have been cleared (a Last fragment now errors).
        let mut last = Writer::new();
        last.varint(2);
        last.u8(2);
        last.u8(b'z');
        assert!(ctx.negotiator.feed_split_part(&last.data).is_err());

        // In-flight C2S Play packet must still route to play::translate_c2s (CHAT strips checksum).
        let chat = ctx.translate_c2s(c2s_777::CHAT, b"hi\x00", &reg).unwrap();
        assert_eq!(chat.forward, vec![(c2s_767::CHAT, b"hi".to_vec())]);

        // Early FinishConfiguration from server is held in pending_finish.
        let held = ctx
            .translate_s2c(cfg_s2c::FINISH_CONFIGURATION, &[], &reg)
            .unwrap();
        assert!(held.forward.is_empty());
        assert_eq!(
            ctx.sunrise_payloads,
            SunrisePayloadState::AwaitingOffer {
                pending_finish: Some(Vec::new()),
            }
        );

        // C2S ConfigurationAcknowledged transitions c2s_state without clobbering pending_finish
        // or sending a duplicate sunrise:payloads Query.
        let ack = ctx
            .translate_c2s(c2s_777::CONFIGURATION_ACKNOWLEDGED, &[], &reg)
            .unwrap();
        assert_eq!(ctx.c2s_state, ProtocolState::Configuration);
        assert!(ack.reply_to_sender.is_empty());
        assert_eq!(
            ctx.sunrise_payloads,
            SunrisePayloadState::AwaitingOffer {
                pending_finish: Some(Vec::new()),
            }
        );
    }

    #[test]
    fn login_and_respawn_apply_dynamic_section_count_sea_level_and_reset_state() {
        let reg = BridgeRegistry::new();
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        ctx.set_state(ProtocolState::Play);
        ctx.dimension_types = vec![
            (
                "mod:tall".to_owned(),
                DimensionInfo {
                    min_y: -128,
                    height: 512,
                    sea_level: 100,
                },
            ),
            (
                "minecraft:the_nether".to_owned(),
                DimensionInfo {
                    min_y: 0,
                    height: 256,
                    sea_level: 32,
                },
            ),
            (
                "minecraft:the_end".to_owned(),
                DimensionInfo {
                    min_y: 0,
                    height: 256,
                    sea_level: 0,
                },
            ),
        ];

        let write_spawn = |w: &mut Writer, dim_type: i32, dim: &str| {
            w.varint(dim_type);
            w.string(dim);
            w.i64(42);
            w.u8(0);
            w.i8(-1);
            w.bool(false);
            w.bool(false);
            w.bool(false);
            w.varint(0);
        };

        // Seed stale state (e.g. from before a StartConfiguration reconfiguration).
        ctx.entities.insert(999, 10);
        ctx.in_vehicle = true;
        ctx.vehicle_entity_id = Some(888);
        ctx.last_shift = true;

        // LOGIN into modded 512-tall dimension -> 32 sections, sea_level 100, entity_id 123.
        let mut lw = Writer::new();
        lw.i32(123);
        lw.bool(false);
        lw.varint(1);
        lw.string("mod:tall");
        lw.varint(20);
        lw.varint(10);
        lw.varint(10);
        lw.bool(false);
        lw.bool(true);
        lw.bool(false);
        write_spawn(&mut lw, 0, "mod:tall");
        lw.bool(false);

        let login_act = translate_s2c(&mut ctx, s2c_767::LOGIN, &lw.data, &reg).unwrap();
        assert_eq!(ctx.player_entity_id, 123);
        assert_eq!(ctx.entities.len(), 1);
        assert_eq!(
            ctx.entities.get(&123),
            Some(&crate::vanilla_registries::ENTITY_767_PLAYER)
        );
        assert!(!ctx.in_vehicle);
        assert_eq!(ctx.vehicle_entity_id, None);
        assert!(!ctx.last_shift);
        assert_eq!(ctx.current_dimension, "mod:tall");
        assert_eq!(ctx.section_count, 32);
        let mut r = Reader::new(&login_act.forward[0].1);
        assert_eq!(r.i32().unwrap(), 123);
        let _ = r.bool().unwrap();
        let _ = r.varint().unwrap();
        let _ = r.string(256).unwrap();
        let _ = r.varint().unwrap();
        let _ = r.varint().unwrap();
        let _ = r.varint().unwrap();
        let _ = r.bool().unwrap();
        let _ = r.bool().unwrap();
        let _ = r.bool().unwrap();
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.string(256).unwrap(), "mod:tall");
        let _ = r.i64().unwrap();
        let _ = r.varint().unwrap();
        let _ = r.varint().unwrap();
        let _ = r.bool().unwrap();
        let _ = r.bool().unwrap();
        let _ = r.bool().unwrap();
        let _ = r.varint().unwrap();
        assert_eq!(r.varint().unwrap(), 100); // sea_level

        // Populate dimension-scoped state before RESPAWN.
        ctx.entities.insert(55, 10);
        ctx.in_vehicle = true;
        ctx.last_shift = true;

        // RESPAWN into Nether -> 16 sections, sea_level 32, non-player dimension state cleared.
        let mut rw = Writer::new();
        write_spawn(&mut rw, 1, "minecraft:the_nether");
        rw.u8(0);
        let resp_act = translate_s2c(&mut ctx, s2c_767::RESPAWN, &rw.data, &reg).unwrap();
        assert_eq!(ctx.current_dimension, "minecraft:the_nether");
        assert_eq!(ctx.section_count, 16);
        assert!(!ctx.entities.contains_key(&55));
        assert_eq!(
            ctx.entities.get(&123),
            Some(&crate::vanilla_registries::ENTITY_767_PLAYER)
        );
        assert_eq!(ctx.entities.len(), 1);
        assert!(!ctx.in_vehicle);
        assert!(!ctx.last_shift);
        let mut r = Reader::new(&resp_act.forward[0].1);
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.string(256).unwrap(), "minecraft:the_nether");
        let _ = r.i64().unwrap();
        let _ = r.varint().unwrap();
        let _ = r.varint().unwrap();
        let _ = r.bool().unwrap();
        let _ = r.bool().unwrap();
        let _ = r.bool().unwrap();
        let _ = r.varint().unwrap();
        assert_eq!(r.varint().unwrap(), 32);

        // RESPAWN into End via name fallback (out-of-range dim_type) -> 16 sections, sea_level 0.
        let mut ew = Writer::new();
        write_spawn(&mut ew, 99, "minecraft:the_end");
        ew.u8(0);
        let end_act = translate_s2c(&mut ctx, s2c_767::RESPAWN, &ew.data, &reg).unwrap();
        assert_eq!(ctx.section_count, 16);
        let mut r = Reader::new(&end_act.forward[0].1);
        assert_eq!(r.varint().unwrap(), 99);
        assert_eq!(r.string(256).unwrap(), "minecraft:the_end");
        let _ = r.i64().unwrap();
        let _ = r.varint().unwrap();
        let _ = r.varint().unwrap();
        let _ = r.bool().unwrap();
        let _ = r.bool().unwrap();
        let _ = r.bool().unwrap();
        let _ = r.varint().unwrap();
        assert_eq!(r.varint().unwrap(), 0);
    }

    #[test]
    fn rewrites_legacy_text_events_in_play_text_packets() {
        use crate::wire::{read_nbt_value, write_nbt_value, NbtValue};
        use std::collections::BTreeMap;

        let make_legacy = |label: &str| -> Vec<u8> {
            let mut click = BTreeMap::new();
            click.insert("action".to_owned(), NbtValue::String("open_url".to_owned()));
            click.insert("value".to_owned(), NbtValue::String("https://example.com".to_owned()));
            let mut hover = BTreeMap::new();
            hover.insert("action".to_owned(), NbtValue::String("show_text".to_owned()));
            hover.insert("contents".to_owned(), NbtValue::String("tip".to_owned()));
            let mut root = BTreeMap::new();
            root.insert("text".to_owned(), NbtValue::String(label.to_owned()));
            root.insert("clickEvent".to_owned(), NbtValue::Compound(click));
            root.insert("hoverEvent".to_owned(), NbtValue::Compound(hover));
            let mut w = Writer::new();
            write_nbt_value(&mut w, &NbtValue::Compound(root));
            w.data
        };

        let assert_rewritten = |r: &mut Reader<'_>, expected_label: &str| {
            let NbtValue::Compound(m) = read_nbt_value(r).unwrap() else {
                panic!("expected compound");
            };
            assert_eq!(m.get("text"), Some(&NbtValue::String(expected_label.to_owned())));
            assert!(!m.contains_key("clickEvent"));
            assert!(!m.contains_key("hoverEvent"));
            let Some(NbtValue::Compound(click)) = m.get("click_event") else {
                panic!("expected click_event");
            };
            assert_eq!(click.get("url"), Some(&NbtValue::String("https://example.com".to_owned())));
            let Some(NbtValue::Compound(hover)) = m.get("hover_event") else {
                panic!("expected hover_event");
            };
            assert_eq!(hover.get("value"), Some(&NbtValue::String("tip".to_owned())));
        };

        let reg = BridgeRegistry::new();
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        ctx.set_state(ProtocolState::Play);

        // DISCONNECT
        let disc = translate_s2c(&mut ctx, s2c_767::DISCONNECT, &make_legacy("bye"), &reg).unwrap();
        assert_eq!(disc.forward[0].0, s2c_777::DISCONNECT);
        let mut r = Reader::new(&disc.forward[0].1);
        assert_rewritten(&mut r, "bye");
        assert_eq!(r.remaining(), 0);

        // SYSTEM_CHAT (with trailing overlay bool)
        let mut chat_in = make_legacy("chat");
        chat_in.push(1);
        let chat = translate_s2c(&mut ctx, s2c_767::SYSTEM_CHAT, &chat_in, &reg).unwrap();
        assert_eq!(chat.forward[0].0, s2c_777::SYSTEM_CHAT);
        let mut r = Reader::new(&chat.forward[0].1);
        assert_rewritten(&mut r, "chat");
        assert!(r.bool().unwrap());
        assert_eq!(r.remaining(), 0);

        // SET_ACTION_BAR_TEXT
        let ab = translate_s2c(&mut ctx, s2c_767::SET_ACTION_BAR_TEXT, &make_legacy("bar"), &reg).unwrap();
        assert_eq!(ab.forward[0].0, s2c_777::SET_ACTION_BAR_TEXT);
        let mut r = Reader::new(&ab.forward[0].1);
        assert_rewritten(&mut r, "bar");
        assert_eq!(r.remaining(), 0);

        // TAB_LIST (header + footer)
        let mut tab_in = make_legacy("hdr");
        tab_in.extend_from_slice(&make_legacy("ftr"));
        let tab = translate_s2c(&mut ctx, s2c_767::TAB_LIST, &tab_in, &reg).unwrap();
        assert_eq!(tab.forward[0].0, s2c_777::TAB_LIST);
        let mut r = Reader::new(&tab.forward[0].1);
        assert_rewritten(&mut r, "hdr");
        assert_rewritten(&mut r, "ftr");
        assert_eq!(r.remaining(), 0);

        // SET_SUBTITLE_TEXT
        let sub = translate_s2c(&mut ctx, s2c_767::SET_SUBTITLE_TEXT, &make_legacy("sub"), &reg).unwrap();
        assert_eq!(sub.forward[0].0, s2c_777::SET_SUBTITLE_TEXT);
        let mut r = Reader::new(&sub.forward[0].1);
        assert_rewritten(&mut r, "sub");
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn translates_attack_interact_and_punch_packets() {
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        ctx.last_shift = true;

        // ATTACK (1 -> 0x16, type=1, sneaking=ctx.last_shift)
        let mut atk = Writer::new();
        atk.varint(55);
        let atk_act = translate_c2s(&mut ctx, c2s_777::ATTACK, &atk.data, &BridgeRegistry::new()).unwrap();
        assert_eq!(atk_act.forward.len(), 1);
        assert_eq!(atk_act.forward[0].0, c2s_767::INTERACT);
        let mut r = Reader::new(&atk_act.forward[0].1);
        assert_eq!(r.varint().unwrap(), 55);
        assert_eq!(r.varint().unwrap(), 1); // ATTACK
        assert!(r.bool().unwrap()); // sneaking
        assert_eq!(r.remaining(), 0);

        // INTERACT (26 -> single INTERACT by default for non-armor-stand entities; #38)
        let test_reg = BridgeRegistry::new();
        let mut inter = Writer::new();
        inter.varint(9); // entity_id
        inter.varint(1); // off-hand
        inter.lp_vec3([0.25, 1.0, -0.5]);
        inter.bool(false); // secondary / sneaking
        let inter_act = translate_c2s(&mut ctx, c2s_777::INTERACT, &inter.data, &test_reg).unwrap();
        assert_eq!(inter_act.forward.len(), 1);
        assert_eq!(inter_act.forward[0].0, c2s_767::INTERACT);
        let mut r = Reader::new(&inter_act.forward[0].1);
        assert_eq!(r.varint().unwrap(), 9);
        assert_eq!(r.varint().unwrap(), 0); // INTERACT
        assert_eq!(r.varint().unwrap(), 1); // hand
        assert!(!r.bool().unwrap()); // sneaking
        assert_eq!(r.remaining(), 0);

        // Armor stand emits INTERACT_AT only.
        ctx.entities.insert(9, crate::vanilla_registries::ENTITY_767_ARMOR_STAND);
        let stand_act = translate_c2s(&mut ctx, c2s_777::INTERACT, &inter.data, &test_reg).unwrap();
        assert_eq!(stand_act.forward.len(), 1);
        let mut sr = Reader::new(&stand_act.forward[0].1);
        assert_eq!(sr.varint().unwrap(), 9);
        assert_eq!(sr.varint().unwrap(), 2); // INTERACT_AT
        assert!((sr.f32().unwrap() - 0.25).abs() < 1e-3);
        assert!((sr.f32().unwrap() - 1.0).abs() < 1e-3);
        assert!((sr.f32().unwrap() - (-0.5)).abs() < 1e-3);
        assert_eq!(sr.varint().unwrap(), 1); // hand
        assert!(!sr.bool().unwrap()); // sneaking
        assert_eq!(sr.remaining(), 0);

        // Registered EntityInteractMode::Both emits INTERACT_AT followed by INTERACT.
        ctx.entities.insert(9, 124); // zombie
        let mut both_reg = BridgeRegistry::new();
        both_reg.register_entity_interact_mode(
            "minecraft".to_owned(),
            Arc::new(|_| Some(EntityInteractMode::Both)),
        );
        let both_act = translate_c2s(&mut ctx, c2s_777::INTERACT, &inter.data, &both_reg).unwrap();
        assert_eq!(both_act.forward.len(), 2);
        assert_eq!(Reader::new(&both_act.forward[0].1).varint().unwrap(), 9);
        assert_eq!(Reader::new(&both_act.forward[1].1).varint().unwrap(), 9);

        // INTERACT with zero LpVec3 (`[0x00]`)
        ctx.entities
            .insert(12, crate::vanilla_registries::ENTITY_767_ARMOR_STAND);
        let mut inter_zero = Writer::new();
        inter_zero.varint(12);
        inter_zero.varint(0);
        inter_zero.lp_vec3([0.0, 0.0, 0.0]);
        inter_zero.bool(true);
        let iz_act = translate_c2s(&mut ctx, c2s_777::INTERACT, &inter_zero.data, &BridgeRegistry::new()).unwrap();
        assert_eq!(iz_act.forward.len(), 1);
        let mut r = Reader::new(&iz_act.forward[0].1);
        assert_eq!(r.varint().unwrap(), 12);
        assert_eq!(r.varint().unwrap(), 2);
        assert_eq!(r.f32().unwrap(), 0.0);
        assert_eq!(r.f32().unwrap(), 0.0);
        assert_eq!(r.f32().unwrap(), 0.0);
        assert_eq!(r.varint().unwrap(), 0);
        assert!(r.bool().unwrap());

        // PUNCH (46 Empty -> SWING 0x36 hand=0)
        let punch_act = translate_c2s(&mut ctx, c2s_777::PUNCH, &[], &BridgeRegistry::new()).unwrap();
        assert_eq!(punch_act.forward.len(), 1);
        assert_eq!(punch_act.forward[0].0, c2s_767::SWING);
        let mut r = Reader::new(&punch_act.forward[0].1);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn player_input_tracks_shift_edges_and_emits_steer_vehicle_when_mounted() {
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        ctx.player_entity_id = 42;

        // No shift, not mounted -> empty forward.
        let idle = translate_c2s(&mut ctx, c2s_777::PLAYER_INPUT, &[0], &BridgeRegistry::new()).unwrap();
        assert!(idle.forward.is_empty());

        // Press shift (bit 5 = 32) -> emits PLAYER_COMMAND 0 (PRESS_SHIFT_KEY).
        let press = translate_c2s(&mut ctx, c2s_777::PLAYER_INPUT, &[32], &BridgeRegistry::new()).unwrap();
        assert_eq!(press.forward.len(), 1);
        assert_eq!(press.forward[0].0, c2s_767::PLAYER_COMMAND);
        let mut r = Reader::new(&press.forward[0].1);
        assert_eq!(r.varint().unwrap(), 42);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);
        assert!(ctx.last_shift);

        // Hold shift -> no duplicate PLAYER_COMMAND emitted.
        let hold = translate_c2s(&mut ctx, c2s_777::PLAYER_INPUT, &[32], &BridgeRegistry::new()).unwrap();
        assert!(hold.forward.is_empty());

        // Release shift -> emits PLAYER_COMMAND 1 (RELEASE_SHIFT_KEY).
        let rel = translate_c2s(&mut ctx, c2s_777::PLAYER_INPUT, &[0], &BridgeRegistry::new()).unwrap();
        assert_eq!(rel.forward.len(), 1);
        assert_eq!(rel.forward[0].0, c2s_767::PLAYER_COMMAND);
        let mut r = Reader::new(&rel.forward[0].1);
        assert_eq!(r.varint().unwrap(), 42);
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.varint().unwrap(), 0);
        assert!(!ctx.last_shift);

        // Mounted: fwd(1) + left(4) + jump(16) + shift(32) = 53
        // -> PLAYER_COMMAND PRESS_SHIFT_KEY + steer_vehicle(sideways=+1.0, forward=+1.0, flags=0x03).
        ctx.in_vehicle = true;
        let steer = translate_c2s(&mut ctx, c2s_777::PLAYER_INPUT, &[1 | 4 | 16 | 32], &BridgeRegistry::new()).unwrap();
        assert_eq!(steer.forward.len(), 2);
        assert_eq!(steer.forward[0].0, c2s_767::PLAYER_COMMAND);
        assert_eq!(steer.forward[1].0, c2s_767::PLAYER_INPUT);
        let mut r = Reader::new(&steer.forward[1].1);
        assert_eq!(r.f32().unwrap(), 1.0); // left = +1.0
        assert_eq!(r.f32().unwrap(), 1.0); // forward = +1.0
        assert_eq!(r.u8().unwrap(), 0x03); // jump(1) | shift(2)
        assert_eq!(r.remaining(), 0);

        // Mounted: bwd(2) + right(8) = 10 -> RELEASE_SHIFT_KEY + steer_vehicle(sideways=-1.0, forward=-1.0, flags=0x00).
        let steer_back = translate_c2s(&mut ctx, c2s_777::PLAYER_INPUT, &[2 | 8], &BridgeRegistry::new()).unwrap();
        assert_eq!(steer_back.forward.len(), 2);
        assert_eq!(steer_back.forward[0].0, c2s_767::PLAYER_COMMAND);
        let mut r = Reader::new(&steer_back.forward[1].1);
        assert_eq!(r.f32().unwrap(), -1.0); // right = -1.0
        assert_eq!(r.f32().unwrap(), -1.0); // backward = -1.0
        assert_eq!(r.u8().unwrap(), 0x00);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn routes_open_screen_and_container_lifecycle_through_play_translator() {
        let reg = BridgeRegistry::new();
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        ctx.set_state(ProtocolState::Play);

        // OPEN_SCREEN (0x33 -> 60)
        let mut open = Writer::new();
        open.varint(3);
        open.varint(12); // crafting
        write_nbt_text(&mut open, "Workbench");
        let open_act = translate_s2c(&mut ctx, s2c_767::OPEN_SCREEN, &open.data, &reg).unwrap();
        assert_eq!(open_act.forward.len(), 1);
        assert_eq!(open_act.forward[0].0, s2c_777::OPEN_SCREEN);
        let mut r = Reader::new(&open_act.forward[0].1);
        assert_eq!(r.varint().unwrap(), 3);
        assert_eq!(r.varint().unwrap(), 12);

        // CONTAINER_SET_CONTENT populates cache for container 3 with enchanted item 42 (-> 69 in 777).
        let mut slot_767 = Writer::new();
        slot_767.varint(1);
        slot_767.varint(42);
        slot_767.varint(1); // added: damage = 9
        slot_767.varint(0);
        slot_767.varint(3);
        slot_767.varint(9);

        let mut content = Writer::new();
        content.u8(3);
        content.varint(5);
        content.varint(1);
        content.bytes(&slot_767.data);
        content.varint(0); // carried empty
        let _ = translate_s2c(&mut ctx, s2c_767::CONTAINER_SET_CONTENT, &content.data, &reg).unwrap();

        // CONTAINER_CLICK resolves hashed (69, 1) back to exact full 767 bytes with damage=9.
        let mut click = Writer::new();
        click.varint(3);
        click.varint(5);
        click.i16(0);
        click.i8(0);
        click.varint(0); // PICKUP
        click.varint(1);
        click.i16(0);
        click.bool(false); // slot cleared
        click.bool(true); // carried has (69, 1)
        click.varint(69);
        click.varint(1);
        click.varint(0);
        click.varint(0);
        let click_act = translate_c2s(&mut ctx, c2s_777::CONTAINER_CLICK, &click.data, &BridgeRegistry::new()).unwrap();
        assert_eq!(click_act.forward.len(), 1);
        assert_eq!(click_act.forward[0].0, c2s_767::CONTAINER_CLICK);
        let mut cr = Reader::new(&click_act.forward[0].1);
        assert_eq!(cr.u8().unwrap(), 3);
        assert_eq!(cr.varint().unwrap(), 5);
        assert_eq!(cr.i16().unwrap(), 0);
        assert_eq!(cr.i8().unwrap(), 0);
        assert_eq!(cr.varint().unwrap(), 0);
        assert_eq!(cr.varint().unwrap(), 1);
        assert_eq!(cr.i16().unwrap(), 0);
        assert_eq!(cr.varint().unwrap(), 0);
        assert_eq!(cr.rest(), slot_767.data.as_slice());

        // C2S CONTAINER_CLOSE removes container 3 from cache.
        let mut close = Writer::new();
        close.varint(3);
        let _ = translate_c2s(&mut ctx, c2s_777::CONTAINER_CLOSE, &close.data, &BridgeRegistry::new()).unwrap();
        let after_close = translate_c2s(&mut ctx, c2s_777::CONTAINER_CLICK, &click.data, &BridgeRegistry::new()).unwrap();
        let mut acr = Reader::new(&after_close.forward[0].1);
        let _ = acr.u8().unwrap();
        let _ = acr.varint().unwrap();
        let _ = acr.i16().unwrap();
        let _ = acr.i8().unwrap();
        let _ = acr.varint().unwrap();
        let _ = acr.varint().unwrap();
        let _ = acr.i16().unwrap();
        let _ = acr.varint().unwrap();
        // Uncached fallback emits empty patch (0 added, 0 removed), NOT damage=9.
        assert_eq!(acr.varint().unwrap(), 1);
        assert_eq!(acr.varint().unwrap(), 42);
        assert_eq!(acr.varint().unwrap(), 0);
        assert_eq!(acr.varint().unwrap(), 0);
        assert_eq!(acr.remaining(), 0);
    }

    #[test]
    fn phase3_entity_lifecycle_falling_block_metadata_and_respawn() {
        let reg = BridgeRegistry::new();
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        ctx.set_state(ProtocolState::Play);

        let write_spawn = |w: &mut Writer| {
            w.varint(0);
            w.string("minecraft:overworld");
            w.i64(1);
            w.u8(0);
            w.i8(-1);
            w.bool(false);
            w.bool(false);
            w.bool(false);
            w.varint(0);
        };

        // 1. LOGIN registers player entity ID as ENTITY_767_PLAYER.
        let mut lw = Writer::new();
        lw.i32(7);
        lw.bool(false);
        lw.varint(1);
        lw.string("minecraft:overworld");
        lw.varint(20);
        lw.varint(10);
        lw.varint(10);
        lw.bool(false);
        lw.bool(true);
        lw.bool(false);
        write_spawn(&mut lw);
        lw.bool(false);
        let _ = translate_s2c(&mut ctx, s2c_767::LOGIN, &lw.data, &reg).unwrap();
        assert_eq!(
            ctx.entities.get(&7),
            Some(&crate::vanilla_registries::ENTITY_767_PLAYER)
        );

        // 2. ADD_ENTITY for falling_block remaps block state data (dandelion 2075 -> 3813) and tracks type.
        let mut fb = Writer::new();
        fb.varint(50);
        fb.uuid(0xAABB);
        fb.varint(crate::vanilla_registries::ENTITY_767_FALLING_BLOCK);
        fb.f64(0.0);
        fb.f64(64.0);
        fb.f64(0.0);
        fb.u8(0);
        fb.u8(0);
        fb.u8(0);
        fb.varint(2_075); // dandelion state in 767
        fb.i16(0);
        fb.i16(0);
        fb.i16(0);
        let fb_act = translate_s2c(&mut ctx, s2c_767::ADD_ENTITY, &fb.data, &reg).unwrap();
        assert_eq!(fb_act.forward[0].0, s2c_777::ADD_ENTITY);
        assert_eq!(
            ctx.entities.get(&50),
            Some(&crate::vanilla_registries::ENTITY_767_FALLING_BLOCK)
        );
        let mut fbr = Reader::new(&fb_act.forward[0].1);
        assert_eq!(fbr.varint().unwrap(), 50);
        assert_eq!(fbr.uuid().unwrap(), 0xAABB);
        let _ = fbr.varint().unwrap(); // mapped entity type
        let _ = (fbr.f64().unwrap(), fbr.f64().unwrap(), fbr.f64().unwrap());
        assert_eq!(fbr.u8().unwrap(), 0); // zero LpVec3
        let _ = (fbr.u8().unwrap(), fbr.u8().unwrap(), fbr.u8().unwrap());
        assert_eq!(fbr.varint().unwrap(), 3_813); // dandelion state in 777
        assert_eq!(fbr.remaining(), 0);

        // 3. ADD_ENTITY for AgeableMob (22 = cow) -> SET_ENTITY_DATA index 17 shifts to 18.
        let mut cow = Writer::new();
        cow.varint(60);
        cow.uuid(0xCCDD);
        cow.varint(22);
        cow.f64(1.0);
        cow.f64(64.0);
        cow.f64(1.0);
        cow.u8(0);
        cow.u8(0);
        cow.u8(0);
        cow.varint(0);
        cow.i16(0);
        cow.i16(0);
        cow.i16(0);
        let _ = translate_s2c(&mut ctx, s2c_767::ADD_ENTITY, &cow.data, &reg).unwrap();

        let mut cow_meta = Writer::new();
        cow_meta.varint(60);
        cow_meta.u8(17); // AgeableMob index >= 17 shifts +1
        cow_meta.varint(0); // Byte serializer
        cow_meta.i8(1);
        cow_meta.u8(0xFF);
        let meta_act =
            translate_s2c(&mut ctx, s2c_767::SET_ENTITY_DATA, &cow_meta.data, &reg).unwrap();
        assert_eq!(meta_act.forward[0].0, s2c_777::SET_ENTITY_DATA);
        let mut mr = Reader::new(&meta_act.forward[0].1);
        assert_eq!(mr.varint().unwrap(), 60);
        assert_eq!(mr.u8().unwrap(), 18); // shifted +1
        assert_eq!(mr.varint().unwrap(), 0);
        assert_eq!(mr.i8().unwrap(), 1);
        assert_eq!(mr.u8().unwrap(), 0xFF);
        assert_eq!(mr.remaining(), 0);

        // 4. REMOVE_ENTITIES evicts 60; subsequent SET_ENTITY_DATA leaves index 17 unshifted.
        let mut rem = Writer::new();
        rem.varint(1);
        rem.varint(60);
        let rem_act = translate_s2c(&mut ctx, s2c_767::REMOVE_ENTITIES, &rem.data, &reg).unwrap();
        assert_eq!(rem_act.forward, vec![(s2c_777::REMOVE_ENTITIES, rem.data)]);
        assert!(!ctx.entities.contains_key(&60));
        assert!(ctx.entities.contains_key(&50));

        let unshifted =
            translate_s2c(&mut ctx, s2c_767::SET_ENTITY_DATA, &cow_meta.data, &reg).unwrap();
        let mut ur = Reader::new(&unshifted.forward[0].1);
        assert_eq!(ur.varint().unwrap(), 60);
        assert_eq!(ur.u8().unwrap(), 17);
        assert_eq!(ur.varint().unwrap(), 0);
        assert_eq!(ur.i8().unwrap(), 1);
        assert_eq!(ur.u8().unwrap(), 0xFF);
        assert_eq!(ur.remaining(), 0);

        // 5. RESPAWN clears non-player entities (50) and keeps player entity (7).
        let mut rw = Writer::new();
        write_spawn(&mut rw);
        rw.u8(0);
        let _ = translate_s2c(&mut ctx, s2c_767::RESPAWN, &rw.data, &reg).unwrap();
        assert!(!ctx.entities.contains_key(&50));
        assert_eq!(
            ctx.entities.get(&7),
            Some(&crate::vanilla_registries::ENTITY_767_PLAYER)
        );

        let mut player_meta = Writer::new();
        player_meta.varint(7);
        player_meta.u8(18); // main_hand (Byte) -> 15 (HUMANOID_ARM = 42)
        player_meta.varint(0);
        player_meta.i8(1);
        player_meta.u8(0xFF);
        let p_act =
            translate_s2c(&mut ctx, s2c_767::SET_ENTITY_DATA, &player_meta.data, &reg).unwrap();
        assert_eq!(p_act.forward[0].0, s2c_777::SET_ENTITY_DATA);
        let mut pr = Reader::new(&p_act.forward[0].1);
        assert_eq!(pr.varint().unwrap(), 7);
        assert_eq!(pr.u8().unwrap(), 15);
        assert_eq!(pr.varint().unwrap(), 42);
        assert_eq!(pr.varint().unwrap(), 1);
        assert_eq!(pr.u8().unwrap(), 0xFF);
        assert_eq!(pr.remaining(), 0);
    }

    #[test]
    fn phase3_player_chat_monotonic_global_index_and_player_list_routing() {
        use crate::wire::{read_nbt_value, write_nbt_value, NbtValue};
        use std::collections::BTreeMap;

        let reg = BridgeRegistry::new();
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        ctx.set_state(ProtocolState::Play);

        // PLAYER_CHAT packet (unsigned, no unsigned_content, PASS_THROUGH, registry ChatType 1).
        let mut chat = Writer::new();
        chat.uuid(0x0102);
        chat.varint(0);
        chat.bool(false);
        chat.string("hi");
        chat.i64(100);
        chat.i64(200);
        chat.varint(0);
        chat.bool(false);
        chat.varint(0);
        chat.varint(1);
        write_nbt_text(&mut chat, "Alice");
        chat.bool(false);

        for expected_idx in [0, 1, 2] {
            let act = translate_s2c(&mut ctx, s2c_767::PLAYER_CHAT, &chat.data, &reg).unwrap();
            assert_eq!(act.forward[0].0, s2c_777::PLAYER_CHAT);
            let mut r = Reader::new(&act.forward[0].1);
            assert_eq!(r.varint().unwrap(), expected_idx);
            assert_eq!(r.uuid().unwrap(), 0x0102);
        }
        assert_eq!(ctx.chat_global_index, 3);

        // DISGUISED_CHAT routes and rewrites legacy text component.
        let mut click = BTreeMap::new();
        click.insert("action".to_owned(), NbtValue::String("run_command".to_owned()));
        click.insert("value".to_owned(), NbtValue::String("/help".to_owned()));
        let mut msg = BTreeMap::new();
        msg.insert("text".to_owned(), NbtValue::String("click".to_owned()));
        msg.insert("clickEvent".to_owned(), NbtValue::Compound(click));
        let mut dchat = Writer::new();
        write_nbt_value(&mut dchat, &NbtValue::Compound(msg));
        dchat.varint(1);
        write_nbt_text(&mut dchat, "Bot");
        dchat.bool(false);
        let d_act = translate_s2c(&mut ctx, s2c_767::DISGUISED_CHAT, &dchat.data, &reg).unwrap();
        assert_eq!(d_act.forward[0].0, s2c_777::DISGUISED_CHAT);
        let mut dr = Reader::new(&d_act.forward[0].1);
        let NbtValue::Compound(m) = read_nbt_value(&mut dr).unwrap() else {
            panic!("expected compound");
        };
        assert!(m.contains_key("click_event"));
        assert!(!m.contains_key("clickEvent"));

        // PLAYER_INFO_UPDATE & PLAYER_INFO_REMOVE route cleanly.
        let mut upd = Writer::new();
        upd.u8(0x08); // UPDATE_LISTED
        upd.varint(1);
        upd.uuid(0xABCD);
        upd.bool(true);
        let upd_act = translate_s2c(&mut ctx, s2c_767::PLAYER_INFO_UPDATE, &upd.data, &reg).unwrap();
        assert_eq!(upd_act.forward, vec![(s2c_777::PLAYER_INFO_UPDATE, upd.data)]);

        let mut rm = Writer::new();
        rm.varint(1);
        rm.uuid(0xABCD);
        let rm_act = translate_s2c(&mut ctx, s2c_767::PLAYER_INFO_REMOVE, &rm.data, &reg).unwrap();
        assert_eq!(rm_act.forward, vec![(s2c_777::PLAYER_INFO_REMOVE, rm.data)]);
    }

    #[test]
    fn phase3_block_event_level_event_and_set_equipment() {
        let reg = BridgeRegistry::new();
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        ctx.set_state(ProtocolState::Play);

        // BLOCK_EVENT: minecraft:chain (309 -> 400).
        let mut be = Writer::new();
        be.i64(0x0102_0304_0506_0708);
        be.u8(1);
        be.u8(2);
        be.varint(309);
        let be_act = translate_s2c(&mut ctx, s2c_767::BLOCK_EVENT, &be.data, &reg).unwrap();
        assert_eq!(be_act.forward[0].0, s2c_777::BLOCK_EVENT);
        let mut ber = Reader::new(&be_act.forward[0].1);
        assert_eq!(ber.i64().unwrap(), 0x0102_0304_0506_0708);
        assert_eq!(ber.u8().unwrap(), 1);
        assert_eq!(ber.u8().unwrap(), 2);
        assert_eq!(ber.varint().unwrap(), 400);
        assert_eq!(ber.remaining(), 0);

        // LEVEL_EVENT 2001 remaps dandelion state 2075 -> 3813.
        let mut le = Writer::new();
        le.i32(2001);
        le.i64(0x1122);
        le.i32(2_075);
        le.bool(false);
        let le_act = translate_s2c(&mut ctx, s2c_767::LEVEL_EVENT, &le.data, &reg).unwrap();
        assert_eq!(le_act.forward[0].0, s2c_777::LEVEL_EVENT);
        let mut ler = Reader::new(&le_act.forward[0].1);
        assert_eq!(ler.i32().unwrap(), 2001);
        assert_eq!(ler.i64().unwrap(), 0x1122);
        assert_eq!(ler.i32().unwrap(), 3_813);
        assert!(!ler.bool().unwrap());
        assert_eq!(ler.remaining(), 0);

        // Non-2001 LEVEL_EVENT preserves data verbatim.
        let mut le2 = Writer::new();
        le2.i32(1000);
        le2.i64(0x1122);
        le2.i32(2_075);
        le2.bool(true);
        let le2_act = translate_s2c(&mut ctx, s2c_767::LEVEL_EVENT, &le2.data, &reg).unwrap();
        assert_eq!(le2_act.forward, vec![(s2c_777::LEVEL_EVENT, le2.data)]);

        // SET_EQUIPMENT routes and translates slot item ID (42 -> 69 in 777).
        let mut eq = Writer::new();
        eq.varint(77);
        eq.u8(0); // mainhand, last entry
        eq.varint(1); // count
        eq.varint(42); // 767 item ID
        eq.varint(0); // added
        eq.varint(0); // removed
        let eq_act = translate_s2c(&mut ctx, s2c_767::SET_EQUIPMENT, &eq.data, &reg).unwrap();
        assert_eq!(eq_act.forward[0].0, s2c_777::SET_EQUIPMENT);
        let mut eqr = Reader::new(&eq_act.forward[0].1);
        assert_eq!(eqr.varint().unwrap(), 77);
        assert_eq!(eqr.u8().unwrap(), 0);
        assert_eq!(eqr.varint().unwrap(), 1);
        assert_eq!(eqr.varint().unwrap(), 69);
        assert_eq!(eqr.varint().unwrap(), 0);
        assert_eq!(eqr.varint().unwrap(), 0);
        assert_eq!(eqr.remaining(), 0);
    }

    #[test]
    fn phase3_chunk_block_entities_and_block_entity_data() {
        use crate::wire::{read_nbt_value, write_nbt_value, NbtValue};
        use std::collections::BTreeMap;

        let reg = BridgeRegistry::new();
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        ctx.set_state(ProtocolState::Play);
        ctx.section_count = 0;

        // Build sign NBT with JSON legacy clickEvent text.
        let mut front = BTreeMap::new();
        front.insert(
            "messages".to_owned(),
            NbtValue::List(vec![NbtValue::String(
                r#"{"text":"Hello","clickEvent":{"action":"run_command","value":"/hi"}}"#.to_owned(),
            )]),
        );
        let mut sign_nbt = BTreeMap::new();
        sign_nbt.insert("front_text".to_owned(), NbtValue::Compound(front));
        let sign_nbt = NbtValue::Compound(sign_nbt);

        // LEVEL_CHUNK_WITH_LIGHT with 4 block entities:
        // 1) shulker_box (23 -> 24)
        // 2) bed (24 -> skipped!)
        // 3) sign (7 -> 7, JSON text rewritten)
        // 4) unmapped modded block entity (44 -> skipped, must not collide with 777 vault=44)
        let mut chunk = Writer::new();
        chunk.i32(0); // x
        chunk.i32(0); // z
        chunk.u8(0); // empty heightmaps NBT (TAG_End)
        chunk.byte_array(&[]); // 0 sections
        chunk.varint(4); // be_count = 4
        // shulker_box
        chunk.u8(0x12);
        chunk.i16(64);
        chunk.varint(23);
        write_nbt_value(&mut chunk, &NbtValue::Compound(BTreeMap::new()));
        // bed (removed in 777)
        chunk.u8(0x34);
        chunk.i16(65);
        chunk.varint(24);
        write_nbt_value(&mut chunk, &NbtValue::Compound(BTreeMap::new()));
        // sign
        chunk.u8(0x56);
        chunk.i16(66);
        chunk.varint(7);
        write_nbt_value(&mut chunk, &sign_nbt);
        // unmapped modded block entity (44)
        chunk.u8(0x78);
        chunk.i16(67);
        chunk.varint(44);
        write_nbt_value(&mut chunk, &NbtValue::Compound(BTreeMap::new()));
        // Empty light masks & layers
        chunk.long_array(&[]);
        chunk.long_array(&[]);
        chunk.long_array(&[]);
        chunk.long_array(&[]);
        chunk.varint(0);
        chunk.varint(0);

        let chunk_act =
            translate_s2c(&mut ctx, s2c_767::LEVEL_CHUNK_WITH_LIGHT, &chunk.data, &reg).unwrap();
        assert_eq!(chunk_act.forward[0].0, s2c_777::LEVEL_CHUNK_WITH_LIGHT);
        let mut cr = Reader::new(&chunk_act.forward[0].1);
        assert_eq!(cr.i32().unwrap(), 0);
        assert_eq!(cr.i32().unwrap(), 0);
        assert_eq!(cr.varint().unwrap(), 0); // 0 heightmaps
        assert_eq!(cr.byte_array(16).unwrap(), Vec::<u8>::new()); // 0 sections
        assert_eq!(cr.varint().unwrap(), 2); // bed + modded 44 skipped -> count adjusted 4 -> 2
        // Entry 1: shulker_box remapped 23 -> 24
        assert_eq!(cr.u8().unwrap(), 0x12);
        assert_eq!(cr.i16().unwrap(), 64);
        assert_eq!(cr.varint().unwrap(), 24);
        assert_eq!(
            read_nbt_value(&mut cr).unwrap(),
            NbtValue::Compound(BTreeMap::new())
        );
        // Entry 2: sign stays 7 and JSON clickEvent -> click_event
        assert_eq!(cr.u8().unwrap(), 0x56);
        assert_eq!(cr.i16().unwrap(), 66);
        assert_eq!(cr.varint().unwrap(), 7);
        let NbtValue::Compound(out_sign) = read_nbt_value(&mut cr).unwrap() else {
            panic!("expected sign compound");
        };
        let Some(NbtValue::Compound(out_front)) = out_sign.get("front_text") else {
            panic!("expected front_text");
        };
        let Some(NbtValue::List(msgs)) = out_front.get("messages") else {
            panic!("expected messages list");
        };
        let NbtValue::Compound(line0) = &msgs[0] else {
            panic!("expected rewritten compound line");
        };
        assert_eq!(line0.get("text"), Some(&NbtValue::String("Hello".to_owned())));
        assert!(line0.contains_key("click_event"));
        assert!(!line0.contains_key("clickEvent"));

        // BLOCK_ENTITY_DATA: shulker_box (23 -> 24) forwarded; bed (24) and modded (44) dropped.
        let mut bed = Writer::new();
        bed.i64(0x1234);
        bed.varint(24);
        write_nbt_value(&mut bed, &NbtValue::Compound(BTreeMap::new()));
        let bed_act = translate_s2c(&mut ctx, s2c_767::BLOCK_ENTITY_DATA, &bed.data, &reg).unwrap();
        assert!(bed_act.forward.is_empty());

        let mut modded = Writer::new();
        modded.i64(0x4321);
        modded.varint(44);
        write_nbt_value(&mut modded, &NbtValue::Compound(BTreeMap::new()));
        let mod_act =
            translate_s2c(&mut ctx, s2c_767::BLOCK_ENTITY_DATA, &modded.data, &reg).unwrap();
        assert!(mod_act.forward.is_empty());

        let mut shulker = Writer::new();
        shulker.i64(0x5678);
        shulker.varint(23);
        write_nbt_value(&mut shulker, &NbtValue::End); // upgraded to empty compound
        let sh_act =
            translate_s2c(&mut ctx, s2c_767::BLOCK_ENTITY_DATA, &shulker.data, &reg).unwrap();
        assert_eq!(sh_act.forward.len(), 1);
        assert_eq!(sh_act.forward[0].0, s2c_777::BLOCK_ENTITY_DATA);
        let mut sr = Reader::new(&sh_act.forward[0].1);
        assert_eq!(sr.i64().unwrap(), 0x5678);
        assert_eq!(sr.varint().unwrap(), 24);
        assert_eq!(
            read_nbt_value(&mut sr).unwrap(),
            NbtValue::Compound(BTreeMap::new())
        );
        assert_eq!(sr.remaining(), 0);
    }

    #[test]
    fn phase4_set_passengers_tracks_vehicle_state_and_unrelated_vehicles() {
        let reg = BridgeRegistry::new();
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        ctx.set_state(ProtocolState::Play);
        ctx.player_entity_id = 42;

        // Mount player 42 onto vehicle 100.
        let mut mount = Writer::new();
        mount.varint(100);
        mount.varint(2);
        mount.varint(7);
        mount.varint(42);
        let mount_act = translate_s2c(
            &mut ctx,
            gameplay::ids_767::clientbound::SET_PASSENGERS,
            &mount.data,
            &reg,
        )
        .unwrap();
        assert_eq!(
            mount_act.forward,
            vec![(
                gameplay::ids_777::clientbound::SET_PASSENGERS,
                mount.data.clone()
            )]
        );
        assert!(ctx.in_vehicle);
        assert_eq!(ctx.vehicle_entity_id, Some(100));

        // Unrelated vehicle 200 updates passengers -> local player remains mounted on 100.
        let mut other = Writer::new();
        other.varint(200);
        other.varint(0);
        let _ = translate_s2c(
            &mut ctx,
            gameplay::ids_767::clientbound::SET_PASSENGERS,
            &other.data,
            &reg,
        )
        .unwrap();
        assert!(ctx.in_vehicle);
        assert_eq!(ctx.vehicle_entity_id, Some(100));

        // Vehicle 100 removes player 42 -> dismounts cleanly.
        let mut dismount = Writer::new();
        dismount.varint(100);
        dismount.varint(1);
        dismount.varint(7);
        let _ = translate_s2c(
            &mut ctx,
            gameplay::ids_767::clientbound::SET_PASSENGERS,
            &dismount.data,
            &reg,
        )
        .unwrap();
        assert!(!ctx.in_vehicle);
        assert_eq!(ctx.vehicle_entity_id, None);

        // Re-mount then verify reset_dimension_state clears both fields.
        let _ = translate_s2c(
            &mut ctx,
            gameplay::ids_767::clientbound::SET_PASSENGERS,
            &mount.data,
            &reg,
        )
        .unwrap();
        assert!(ctx.in_vehicle);
        assert_eq!(ctx.vehicle_entity_id, Some(100));
        ctx.reset_dimension_state();
        assert!(!ctx.in_vehicle);
        assert_eq!(ctx.vehicle_entity_id, None);
    }

    #[test]
    fn phase4_recipe_init_remove_and_place_recipe_round_trip() {
        let reg = BridgeRegistry::new();
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        ctx.set_state(ProtocolState::Play);

        // INIT (state 0) registers "minecraft:oak_planks" and "minecraft:stick".
        let mut init = Writer::new();
        init.varint(0);
        for _ in 0..8 {
            init.bool(false);
        }
        init.varint(1);
        init.string("minecraft:oak_planks");
        init.varint(1);
        init.string("minecraft:stick");

        let init_act = translate_s2c(
            &mut ctx,
            gameplay::ids_767::clientbound::RECIPE,
            &init.data,
            &reg,
        )
        .unwrap();
        assert_eq!(init_act.forward.len(), 2);
        assert_eq!(
            init_act.forward[0].0,
            gameplay::ids_777::clientbound::RECIPE_BOOK_SETTINGS
        );
        assert_eq!(
            init_act.forward[1],
            (
                gameplay::ids_777::clientbound::RECIPE_BOOK_ADD,
                vec![0x00, 0x01]
            )
        );
        assert_eq!(ctx.recipe_book.lookup(1), Some("minecraft:oak_planks"));
        assert_eq!(ctx.recipe_book.lookup(2), Some("minecraft:stick"));

        // PLACE_RECIPE for display_id 1 emits 767 PLACE_RECIPE ("minecraft:oak_planks").
        let mut place = Writer::new();
        place.varint(0);
        place.varint(1);
        place.bool(true);
        let place_act = translate_c2s(
            &mut ctx,
            gameplay::ids_777::serverbound::PLACE_RECIPE,
            &place.data,
            &reg,
        )
        .unwrap();
        assert_eq!(place_act.forward.len(), 1);
        assert_eq!(
            place_act.forward[0].0,
            gameplay::ids_767::serverbound::PLACE_RECIPE
        );
        let mut pr = Reader::new(&place_act.forward[0].1);
        assert_eq!(pr.i8().unwrap(), 0);
        assert_eq!(pr.string(256).unwrap(), "minecraft:oak_planks");
        assert!(pr.bool().unwrap());
        assert_eq!(pr.remaining(), 0);

        // REMOVE (state 2) removes "minecraft:oak_planks" and emits RECIPE_BOOK_REMOVE([1]).
        let mut rem = Writer::new();
        rem.varint(2);
        for _ in 0..8 {
            rem.bool(false);
        }
        rem.varint(1);
        rem.string("minecraft:oak_planks");
        let rem_act = translate_s2c(
            &mut ctx,
            gameplay::ids_767::clientbound::RECIPE,
            &rem.data,
            &reg,
        )
        .unwrap();
        assert_eq!(rem_act.forward.len(), 2);
        assert_eq!(
            rem_act.forward[0].0,
            gameplay::ids_777::clientbound::RECIPE_BOOK_SETTINGS
        );
        assert_eq!(
            rem_act.forward[1].0,
            gameplay::ids_777::clientbound::RECIPE_BOOK_REMOVE
        );
        let mut rr = Reader::new(&rem_act.forward[1].1);
        assert_eq!(rr.varint().unwrap(), 1);
        assert_eq!(rr.varint().unwrap(), 1);
        assert_eq!(rr.remaining(), 0);

        // Removed recipe display_id is now dropped cleanly by PLACE_RECIPE.
        let dropped = translate_c2s(
            &mut ctx,
            gameplay::ids_777::serverbound::PLACE_RECIPE,
            &place.data,
            &reg,
        )
        .unwrap();
        assert!(dropped.forward.is_empty());

        // Dimension reset clears remaining recipe_book entries.
        ctx.reset_dimension_state();
        assert!(ctx.recipe_book.is_empty());
    }

    #[test]
    fn phase4_update_tags_routes_in_play_and_remaps_ids() {
        let reg = BridgeRegistry::new();
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        ctx.set_state(ProtocolState::Play);

        let mut w = Writer::new();
        w.varint(1);
        w.string("minecraft:block");
        w.varint(1);
        w.string("minecraft:mineable/pickaxe");
        w.varint(1);
        w.varint(147); // maps to 200 in 777

        let act = translate_s2c(&mut ctx, s2c_767::UPDATE_TAGS, &w.data, &reg).unwrap();
        assert_eq!(act.forward.len(), 1);
        assert_eq!(act.forward[0].0, s2c_777::UPDATE_TAGS);
        let mut r = Reader::new(&act.forward[0].1);
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.string(256).unwrap(), "minecraft:block");
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.string(256).unwrap(), "minecraft:mineable/pickaxe");
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.varint().unwrap(), 200);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn phase4_neoforge_play_payloads_and_addon_override() {
        use crate::api::{ChannelFlow, ChannelSpec};
        use std::sync::Arc;

        let make_payload = |channel: &str, body: &[u8]| {
            let mut w = Writer::new();
            w.string(channel);
            w.bytes(body);
            w.data
        };

        let mut reg = BridgeRegistry::new();
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        ctx.set_state(ProtocolState::Play);
        ctx.remap.record_menu(30, "minecraft:furnace".into());
        ctx.remap.record_menu(31, "mymod:crusher".into());

        // 1. neoforge:advanced_open_screen with canonical vanilla menu (12 -> 12) emits OPEN_SCREEN.
        let mut aos_vanilla = Writer::new();
        aos_vanilla.varint(4);
        aos_vanilla.varint(12);
        write_nbt_text(&mut aos_vanilla, "Crafting");
        aos_vanilla.byte_array(&[1, 2, 3]);
        let aos_act = translate_s2c(
            &mut ctx,
            s2c_767::CUSTOM_PAYLOAD,
            &make_payload("neoforge:advanced_open_screen", &aos_vanilla.data),
            &reg,
        )
        .unwrap();
        assert_eq!(aos_act.forward.len(), 1);
        assert_eq!(aos_act.forward[0].0, s2c_777::OPEN_SCREEN);
        let mut ar = Reader::new(&aos_act.forward[0].1);
        assert_eq!(ar.varint().unwrap(), 4);
        assert_eq!(ar.varint().unwrap(), 12);
        assert_eq!(read_nbt_value(&mut ar).unwrap().to_plain_text(), "Crafting");
        assert_eq!(ar.remaining(), 0);

        // 1b. Shifted vanilla menu (30 -> minecraft:furnace -> 14) also emits OPEN_SCREEN.
        let mut aos_shifted = Writer::new();
        aos_shifted.varint(5);
        aos_shifted.varint(30);
        write_nbt_text(&mut aos_shifted, "Furnace");
        aos_shifted.byte_array(&[]);
        let shifted_act = translate_s2c(
            &mut ctx,
            s2c_767::CUSTOM_PAYLOAD,
            &make_payload("neoforge:advanced_open_screen", &aos_shifted.data),
            &reg,
        )
        .unwrap();
        assert_eq!(shifted_act.forward[0].0, s2c_777::OPEN_SCREEN);
        let mut sr = Reader::new(&shifted_act.forward[0].1);
        assert_eq!(sr.varint().unwrap(), 5);
        assert_eq!(sr.varint().unwrap(), 14);

        // 1c. Modded menu (31 -> mymod:crusher) is safely dropped.
        let mut aos_modded = Writer::new();
        aos_modded.varint(6);
        aos_modded.varint(31);
        write_nbt_text(&mut aos_modded, "Crusher");
        aos_modded.byte_array(&[0xAA]);
        let modded_act = translate_s2c(
            &mut ctx,
            s2c_767::CUSTOM_PAYLOAD,
            &make_payload("neoforge:advanced_open_screen", &aos_modded.data),
            &reg,
        )
        .unwrap();
        assert!(modded_act.forward.is_empty());

        // 1d. Malformed neoforge:advanced_open_screen is safely dropped without error.
        let bad_aos = translate_s2c(
            &mut ctx,
            s2c_767::CUSTOM_PAYLOAD,
            &make_payload("neoforge:advanced_open_screen", &[0x01]),
            &reg,
        )
        .unwrap();
        assert!(bad_aos.forward.is_empty());

        // 2. neoforge:advanced_container_set_data clamps > i16::MAX and < i16::MIN.
        for (input_val, expected_i16) in [
            (1234, 1234i16),
            (i32::from(i16::MAX) + 500, i16::MAX),
            (i32::from(i16::MIN) - 500, i16::MIN),
        ] {
            let mut acd = Writer::new();
            acd.u8(9);
            acd.i16(2);
            acd.varint(input_val);
            let act = translate_s2c(
                &mut ctx,
                s2c_767::CUSTOM_PAYLOAD,
                &make_payload("neoforge:advanced_container_set_data", &acd.data),
                &reg,
            )
            .unwrap();
            assert_eq!(act.forward.len(), 1);
            assert_eq!(act.forward[0].0, s2c_777::CONTAINER_SET_DATA);
            let mut cr = Reader::new(&act.forward[0].1);
            assert_eq!(cr.varint().unwrap(), 9);
            assert_eq!(cr.i16().unwrap(), 2);
            assert_eq!(cr.i16().unwrap(), expected_i16);
            assert_eq!(cr.remaining(), 0);
        }

        // 3. neoforge:advanced_add_entity is safely consumed.
        let mut aae = Writer::new();
        aae.varint(88);
        aae.byte_array(&[9, 8, 7]);
        let aae_act = translate_s2c(
            &mut ctx,
            s2c_767::CUSTOM_PAYLOAD,
            &make_payload("neoforge:advanced_add_entity", &aae.data),
            &reg,
        )
        .unwrap();
        assert!(aae_act.forward.is_empty());

        // 4. neoforge:sync_attachments is safely consumed.
        let sync_act = translate_s2c(
            &mut ctx,
            s2c_767::CUSTOM_PAYLOAD,
            &make_payload("neoforge:sync_attachments", &[1, 2, 3, 4]),
            &reg,
        )
        .unwrap();
        assert!(sync_act.forward.is_empty());

        // 5. Addon register_play_channel overrides built-in NeoForge payload handling.
        reg.register_play_channel(
            ChannelSpec::new("neoforge:sync_attachments", "1", ChannelFlow::Clientbound, true),
            Arc::new(|_session, data, reply| {
                assert_eq!(data, &[0xDE, 0xAD]);
                reply.send("addon:ack", &[0x01]);
                PayloadAction::Handled
            }),
        );
        let override_act = translate_s2c(
            &mut ctx,
            s2c_767::CUSTOM_PAYLOAD,
            &make_payload("neoforge:sync_attachments", &[0xDE, 0xAD]),
            &reg,
        )
        .unwrap();
        assert!(override_act.forward.is_empty());
        assert_eq!(override_act.reply_to_sender.len(), 1);
        assert_eq!(override_act.reply_to_sender[0].0, c2s_767::CUSTOM_PAYLOAD);
        let mut or = Reader::new(&override_act.reply_to_sender[0].1);
        assert_eq!(or.string(256).unwrap(), "addon:ack");
        assert_eq!(or.rest(), &[0x01]);
    }

    #[test]
    fn phase4_block_event_uses_remap_block_registry_for_modded_block() {
        use std::sync::Arc;

        let mut reg = BridgeRegistry::new();
        reg.register_block_mapper(
            "create".into(),
            Arc::new(|id| (id == "create:mechanical_bearing").then_some(512)),
        );
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        ctx.set_state(ProtocolState::Play);
        ctx.remap
            .record_block_registry(1_200, "create:mechanical_bearing".into());

        let mut be = Writer::new();
        be.i64(0x2233);
        be.u8(0);
        be.u8(1);
        be.varint(1_200);
        let act = translate_s2c(&mut ctx, s2c_767::BLOCK_EVENT, &be.data, &reg).unwrap();
        assert_eq!(act.forward[0].0, s2c_777::BLOCK_EVENT);
        let mut r = Reader::new(&act.forward[0].1);
        assert_eq!(r.i64().unwrap(), 0x2233);
        assert_eq!(r.u8().unwrap(), 0);
        assert_eq!(r.u8().unwrap(), 1);
        assert_eq!(r.varint().unwrap(), 512);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn phase4_s2c_and_c2s_gameplay_routing_smoke() {
        let reg = BridgeRegistry::new();
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        ctx.set_state(ProtocolState::Play);
        ctx.remap.record_mob_effect(40, "minecraft:poison".into());

        // S2C UPDATE_MOB_EFFECT (0x76 -> 135)
        let mut eff = Writer::new();
        eff.varint(9);
        eff.varint(40);
        eff.varint(1);
        eff.varint(100);
        eff.i8(2);
        let eff_act = translate_s2c(
            &mut ctx,
            gameplay::ids_767::clientbound::UPDATE_MOB_EFFECT,
            &eff.data,
            &reg,
        )
        .unwrap();
        assert_eq!(
            eff_act.forward[0].0,
            gameplay::ids_777::clientbound::UPDATE_MOB_EFFECT
        );
        let mut er = Reader::new(&eff_act.forward[0].1);
        assert_eq!(er.varint().unwrap(), 9);
        assert_eq!(er.varint().unwrap(), 18); // poisoned in 777
        assert_eq!(er.varint().unwrap(), 1);
        assert_eq!(er.varint().unwrap(), 100);
        assert_eq!(er.i8().unwrap(), 2);

        // S2C MOVE_VEHICLE (0x31 -> 58)
        let mut mv_s2c = Writer::new();
        mv_s2c.f64(1.0);
        mv_s2c.f64(64.0);
        mv_s2c.f64(-2.0);
        mv_s2c.f32(90.0);
        mv_s2c.f32(0.0);
        let mv_s2c_act = translate_s2c(
            &mut ctx,
            gameplay::ids_767::clientbound::MOVE_VEHICLE,
            &mv_s2c.data,
            &reg,
        )
        .unwrap();
        assert_eq!(
            mv_s2c_act.forward,
            vec![(gameplay::ids_777::clientbound::MOVE_VEHICLE, mv_s2c.data.clone())]
        );

        // C2S MOVE_VEHICLE (34 -> 0x1E, strips trailing on_ground bool)
        let mut mv_c2s = Writer::new();
        mv_c2s.bytes(&mv_s2c.data);
        mv_c2s.bool(true);
        let mv_c2s_act = translate_c2s(
            &mut ctx,
            gameplay::ids_777::serverbound::MOVE_VEHICLE,
            &mv_c2s.data,
            &reg,
        )
        .unwrap();
        assert_eq!(
            mv_c2s_act.forward,
            vec![(gameplay::ids_767::serverbound::MOVE_VEHICLE, mv_s2c.data)]
        );

        // C2S SIGN_UPDATE (62 -> 0x35, reorders front flag before lines)
        let mut sign = Writer::new();
        sign.i64(0x4455);
        sign.string("a");
        sign.string("b");
        sign.string("c");
        sign.string("d");
        sign.varint(1); // front
        let sign_act = translate_c2s(
            &mut ctx,
            gameplay::ids_777::serverbound::SIGN_UPDATE,
            &sign.data,
            &reg,
        )
        .unwrap();
        assert_eq!(
            sign_act.forward[0].0,
            gameplay::ids_767::serverbound::SIGN_UPDATE
        );
        let mut sr = Reader::new(&sign_act.forward[0].1);
        assert_eq!(sr.i64().unwrap(), 0x4455);
        assert!(sr.bool().unwrap());
        assert_eq!(sr.string(384).unwrap(), "a");
        assert_eq!(sr.string(384).unwrap(), "b");
        assert_eq!(sr.string(384).unwrap(), "c");
        assert_eq!(sr.string(384).unwrap(), "d");
        assert_eq!(sr.remaining(), 0);

        // C2S PICK_ITEM_FROM_BLOCK (36) and PICK_ITEM_FROM_ENTITY (37) drop cleanly when unknown.
        let pick_block = translate_c2s(
            &mut ctx,
            gameplay::ids_777::serverbound::PICK_ITEM_FROM_BLOCK,
            &[0; 9],
            &reg,
        )
        .unwrap();
        assert!(pick_block.forward.is_empty());
        let pick_entity = translate_c2s(
            &mut ctx,
            gameplay::ids_777::serverbound::PICK_ITEM_FROM_ENTITY,
            &[1, 0],
            &reg,
        )
        .unwrap();
        assert!(pick_entity.forward.is_empty());
    }

    #[test]
    fn chunk_section_fluids_count_covers_air_water_indirect_and_direct_palettes() {
        // Exact block state IDs verified against mc-reports/{1.21.1,26.3}/generated/reports/blocks.json:
        const AIR_767: i32 = 0; // -> 0 (non-fluid)
        const STONE_767: i32 = 1; // -> 1 (non-fluid)
        const WATER_767: i32 = 80; // level=0 -> 89 (fluid)
        const LAVA_767: i32 = 96; // level=0 -> 105 (fluid)
        const OAK_SLAB_WATERLOGGED_767: i32 = 11_164; // type=bottom,waterlogged=true -> 15_179 (fluid)
        const OAK_SLAB_DRY_767: i32 = 11_165; // type=bottom,waterlogged=false -> 15_180 (non-fluid)
        const KELP_767: i32 = 12_760; // age=0 -> 18_419 (fluid)
        const MODDED_767: u32 = 35_000; // -> 35_724 (non-fluid)

        const STONE_777: u64 = 1;
        const WATER_777: u64 = 89;
        const LAVA_777: u64 = 105;
        const OAK_SLAB_WATERLOGGED_777: i32 = 15_179;
        const OAK_SLAB_DRY_777: i32 = 15_180;
        const KELP_777: i32 = 18_419;
        const MODDED_777: u64 = 35_724;

        let mut reg = BridgeRegistry::new();
        reg.register_block_mapper("create".into(), Arc::new(|_| Some(MODDED_777 as u32)));
        let mut remap = RemapTable::new();
        remap.record_block_state(MODDED_767, "create:brass_casing".into());

        let write_single_biome = |w: &mut Writer| {
            w.u8(0);
            w.varint(0);
            w.varint(0);
        };

        let mut raw = Writer::new();

        // Section 1: single-valued air (0) -> fluids_count == 0
        raw.i16(0);
        raw.u8(0);
        raw.varint(AIR_767);
        raw.varint(0);
        write_single_biome(&mut raw);

        // Section 2: single-valued water (80 -> 89) -> fluids_count == 4096
        raw.i16(4096);
        raw.u8(0);
        raw.varint(WATER_767);
        raw.varint(0);
        write_single_biome(&mut raw);

        // Section 3: indirect 4-bit palette with stone, water, waterlogged slab, lava, dry slab, kelp
        // Counts: 1000 stone + 500 water + 300 waterlogged slab + 200 lava + 1900 dry slab + 196 kelp
        // Expected fluids_count = 500 + 300 + 200 + 196 = 1196
        let palette = [
            STONE_767,
            WATER_767,
            OAK_SLAB_WATERLOGGED_767,
            LAVA_767,
            OAK_SLAB_DRY_767,
            KELP_767,
        ];
        raw.i16(4096);
        raw.u8(4);
        raw.varint(palette.len() as i32);
        for id in palette {
            raw.varint(id);
        }
        let mut indirect_longs = vec![0u64; 4096usize.div_ceil(16)];
        for idx in 0..4096usize {
            let p_idx: u64 = match idx {
                0..1000 => 0,
                1000..1500 => 1,
                1500..1800 => 2,
                1800..2000 => 3,
                2000..3900 => 4,
                _ => 5,
            };
            indirect_longs[idx / 16] |= p_idx << ((idx % 16) * 4);
        }
        raw.varint(indirect_longs.len() as i32);
        for l in &indirect_longs {
            raw.i64(*l as i64);
        }
        write_single_biome(&mut raw);

        // Section 4: direct 16-bit palette mixing stone, water, lava, modded state
        // Expected fluids_count = 1024 water + 1024 lava = 2048
        raw.i16(4096);
        raw.u8(16);
        let mut direct_longs = vec![0u64; 4096usize.div_ceil(4)];
        for idx in 0..4096usize {
            let raw_state: u64 = match idx % 4 {
                0 => STONE_767 as u64,
                1 => WATER_767 as u64,
                2 => LAVA_767 as u64,
                _ => MODDED_767 as u64,
            };
            direct_longs[idx / 4] |= raw_state << ((idx % 4) * 16);
        }
        raw.varint(direct_longs.len() as i32);
        for l in &direct_longs {
            raw.i64(*l as i64);
        }
        write_single_biome(&mut raw);

        let out = translate_chunk_sections(
            &raw.data,
            4,
            crate::vanilla_map::SUNRISE_26_3_BLOCK_GLOBAL_BITS,
            6,
            &remap,
            &reg,
        )
        .unwrap();

        let mut r = Reader::new(&out);

        // Verify Section 1 (single-valued air)
        assert_eq!(r.i16().unwrap(), 0);
        assert_eq!(r.i16().unwrap(), 0);
        assert_eq!(r.u8().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.u8().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);

        // Verify Section 2 (single-valued water)
        assert_eq!(r.i16().unwrap(), 4096);
        assert_eq!(r.i16().unwrap(), 4096);
        assert_eq!(r.u8().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), WATER_777 as i32);
        assert_eq!(r.u8().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);

        // Verify Section 3 (indirect 4-bit palette)
        assert_eq!(r.i16().unwrap(), 4096);
        assert_eq!(r.i16().unwrap(), 1196);
        assert_eq!(r.u8().unwrap(), 4);
        assert_eq!(r.varint().unwrap(), 6);
        assert_eq!(r.varint().unwrap(), STONE_777 as i32);
        assert_eq!(r.varint().unwrap(), WATER_777 as i32);
        assert_eq!(r.varint().unwrap(), OAK_SLAB_WATERLOGGED_777);
        assert_eq!(r.varint().unwrap(), LAVA_777 as i32);
        assert_eq!(r.varint().unwrap(), OAK_SLAB_DRY_777);
        assert_eq!(r.varint().unwrap(), KELP_777);
        let out_indirect_longs = r.fixed_longs(indirect_longs.len()).unwrap();
        assert_eq!(
            out_indirect_longs
                .iter()
                .map(|&v| v as u64)
                .collect::<Vec<_>>(),
            indirect_longs
        );
        assert_eq!(r.u8().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);

        // Verify Section 4 (direct 16-bit palette)
        assert_eq!(r.i16().unwrap(), 4096);
        assert_eq!(r.i16().unwrap(), 2048);
        assert_eq!(r.u8().unwrap(), 16);
        let out_direct_longs = r.fixed_longs(direct_longs.len()).unwrap();
        for idx in 0..4096usize {
            let val = ((out_direct_longs[idx / 4] as u64) >> ((idx % 4) * 16)) & 0xFFFF;
            let expected = match idx % 4 {
                0 => STONE_777,
                1 => WATER_777,
                2 => LAVA_777,
                _ => MODDED_777,
            };
            assert_eq!(val, expected, "direct section mismatch at index {idx}");
        }
        assert_eq!(r.u8().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn phase5_s2c_audio_particle_and_hud_routing_smoke() {
        let reg = BridgeRegistry::new();
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        ctx.set_state(ProtocolState::Play);

        // LEVEL_PARTICLES (0x29 -> 48)
        let mut lp = Writer::new();
        lp.bool(true); // long_distance
        lp.f64(1.0);
        lp.f64(64.0);
        lp.f64(-2.0);
        lp.f32(0.1);
        lp.f32(0.2);
        lp.f32(0.3);
        lp.f32(0.05);
        lp.i32(4);
        lp.varint(4); // cloud (767: 4 -> 777: 11)
        let act = translate_s2c(&mut ctx, s2c_767::LEVEL_PARTICLES, &lp.data, &reg).unwrap();
        assert_eq!(act.forward.len(), 1);
        assert_eq!(act.forward[0].0, s2c_777::LEVEL_PARTICLES);
        let mut lpr = Reader::new(&act.forward[0].1);
        assert_eq!(lpr.varint().unwrap(), 11);

        // SOUND (0x68 -> 119): mapped vanilla ID emits; unknown ID drops
        let mut snd = Writer::new();
        snd.varint(576 + 1); // entity.generic.explode -> 703
        snd.varint(4);
        snd.i32(0);
        snd.i32(512);
        snd.i32(0);
        snd.f32(1.0);
        snd.f32(1.0);
        snd.i64(7);
        let act = translate_s2c(&mut ctx, audio_fx::ids_767::SOUND, &snd.data, &reg).unwrap();
        assert_eq!(act.forward.len(), 1);
        assert_eq!(act.forward[0].0, audio_fx::ids_777::SOUND);
        let mut sr = Reader::new(&act.forward[0].1);
        assert_eq!(sr.varint().unwrap(), 703 + 1);

        let mut snd_unknown = Writer::new();
        snd_unknown.varint(9999 + 1);
        snd_unknown.varint(0);
        snd_unknown.i32(0);
        snd_unknown.i32(0);
        snd_unknown.i32(0);
        snd_unknown.f32(1.0);
        snd_unknown.f32(1.0);
        snd_unknown.i64(0);
        let act =
            translate_s2c(&mut ctx, audio_fx::ids_767::SOUND, &snd_unknown.data, &reg).unwrap();
        assert!(act.forward.is_empty());

        // SOUND_ENTITY (0x67 -> 118): mapped emits; unknown drops
        let mut se = Writer::new();
        se.varint(576 + 1);
        se.varint(5);
        se.varint(42);
        se.f32(1.0);
        se.f32(1.0);
        se.i64(9);
        let act = translate_s2c(&mut ctx, audio_fx::ids_767::SOUND_ENTITY, &se.data, &reg).unwrap();
        assert_eq!(act.forward.len(), 1);
        assert_eq!(act.forward[0].0, audio_fx::ids_777::SOUND_ENTITY);

        let mut se_unknown = Writer::new();
        se_unknown.varint(9999 + 1);
        se_unknown.varint(5);
        se_unknown.varint(42);
        se_unknown.f32(1.0);
        se_unknown.f32(1.0);
        se_unknown.i64(9);
        let act = translate_s2c(
            &mut ctx,
            audio_fx::ids_767::SOUND_ENTITY,
            &se_unknown.data,
            &reg,
        )
        .unwrap();
        assert!(act.forward.is_empty());

        // STOP_SOUND (0x6A -> 121)
        let act = translate_s2c(&mut ctx, audio_fx::ids_767::STOP_SOUND, &[0x00], &reg).unwrap();
        assert_eq!(act.forward, vec![(audio_fx::ids_777::STOP_SOUND, vec![0x00])]);

        // EXPLODE (0x20 -> 36 + BLOCK_UPDATE 8)
        let mut ex = Writer::new();
        ex.f64(1.0);
        ex.f64(64.0);
        ex.f64(2.0);
        ex.f32(4.0);
        ex.varint(1);
        ex.i8(1);
        ex.i8(0);
        ex.i8(0);
        ex.f32(0.0);
        ex.f32(0.0);
        ex.f32(0.0);
        ex.varint(1); // DESTROY
        ex.varint(22); // explosion
        ex.varint(21); // explosion_emitter
        ex.varint(576 + 1);
        let act = translate_s2c(&mut ctx, audio_fx::ids_767::EXPLODE, &ex.data, &reg).unwrap();
        assert_eq!(act.forward.len(), 2);
        assert_eq!(act.forward[0].0, audio_fx::ids_777::EXPLODE);
        assert_eq!(act.forward[1].0, audio_fx::ids_777::BLOCK_UPDATE);

        // ADD_EXPERIENCE_ORB (0x02 -> ADD_ENTITY 1 + SET_ENTITY_DATA 101)
        let mut orb = Writer::new();
        orb.varint(77);
        orb.f64(3.0);
        orb.f64(65.0);
        orb.f64(4.0);
        orb.i16(17);
        let act = translate_s2c(
            &mut ctx,
            hud::ids_767::clientbound::ADD_EXPERIENCE_ORB,
            &orb.data,
            &reg,
        )
        .unwrap();
        assert_eq!(act.forward.len(), 2);
        assert_eq!(act.forward[0].0, hud::ids_777::clientbound::ADD_ENTITY);
        assert_eq!(act.forward[1].0, hud::ids_777::clientbound::SET_ENTITY_DATA);

        // BOSS_EVENT (0x0A -> 9)
        let mut boss = Writer::new();
        boss.uuid(0x1122);
        boss.varint(1); // REMOVE
        let act = translate_s2c(
            &mut ctx,
            hud::ids_767::clientbound::BOSS_EVENT,
            &boss.data,
            &reg,
        )
        .unwrap();
        assert_eq!(
            act.forward,
            vec![(hud::ids_777::clientbound::BOSS_EVENT, boss.data)]
        );

        // CLEAR_TITLES (0x0F -> 14)
        let act = translate_s2c(
            &mut ctx,
            hud::ids_767::clientbound::CLEAR_TITLES,
            &[1],
            &reg,
        )
        .unwrap();
        assert_eq!(
            act.forward,
            vec![(hud::ids_777::clientbound::CLEAR_TITLES, vec![1])]
        );

        // DAMAGE_EVENT (0x1A -> 25)
        let mut dmg = Writer::new();
        dmg.varint(5);
        dmg.varint(2);
        dmg.varint(0);
        dmg.varint(0);
        dmg.bool(false);
        let act = translate_s2c(
            &mut ctx,
            hud::ids_767::clientbound::DAMAGE_EVENT,
            &dmg.data,
            &reg,
        )
        .unwrap();
        assert_eq!(
            act.forward,
            vec![(hud::ids_777::clientbound::DAMAGE_EVENT, dmg.data)]
        );

        // INITIALIZE_BORDER (0x25 -> 44) & remaining border packets
        let mut init_b = Writer::new();
        init_b.f64(0.0);
        init_b.f64(0.0);
        init_b.f64(60_000_000.0);
        init_b.f64(60_000_000.0);
        init_b.varlong(0);
        init_b.varint(29_999_984);
        init_b.varint(5);
        init_b.varint(15);
        let act = translate_s2c(
            &mut ctx,
            hud::ids_767::clientbound::INITIALIZE_BORDER,
            &init_b.data,
            &reg,
        )
        .unwrap();
        assert_eq!(
            act.forward[0].0,
            hud::ids_777::clientbound::INITIALIZE_BORDER
        );

        let mut bc = Writer::new();
        bc.f64(0.0);
        bc.f64(0.0);
        assert_eq!(
            translate_s2c(
                &mut ctx,
                hud::ids_767::clientbound::SET_BORDER_CENTER,
                &bc.data,
                &reg,
            )
            .unwrap()
            .forward[0]
                .0,
            hud::ids_777::clientbound::SET_BORDER_CENTER
        );

        let mut bl = Writer::new();
        bl.f64(10.0);
        bl.f64(20.0);
        bl.varlong(100);
        assert_eq!(
            translate_s2c(
                &mut ctx,
                hud::ids_767::clientbound::SET_BORDER_LERP_SIZE,
                &bl.data,
                &reg,
            )
            .unwrap()
            .forward[0]
                .0,
            hud::ids_777::clientbound::SET_BORDER_LERP_SIZE
        );

        let mut bs = Writer::new();
        bs.f64(50.0);
        assert_eq!(
            translate_s2c(
                &mut ctx,
                hud::ids_767::clientbound::SET_BORDER_SIZE,
                &bs.data,
                &reg,
            )
            .unwrap()
            .forward[0]
                .0,
            hud::ids_777::clientbound::SET_BORDER_SIZE
        );

        assert_eq!(
            translate_s2c(
                &mut ctx,
                hud::ids_767::clientbound::SET_BORDER_WARNING_DELAY,
                &[5],
                &reg,
            )
            .unwrap()
            .forward[0]
                .0,
            hud::ids_777::clientbound::SET_BORDER_WARNING_DELAY
        );

        assert_eq!(
            translate_s2c(
                &mut ctx,
                hud::ids_767::clientbound::SET_BORDER_WARNING_DISTANCE,
                &[5],
                &reg,
            )
            .unwrap()
            .forward[0]
                .0,
            hud::ids_777::clientbound::SET_BORDER_WARNING_DISTANCE
        );

        // MAP_ITEM_DATA (0x2C -> 52)
        let mut map = Writer::new();
        map.varint(1);
        map.i8(0);
        map.bool(false);
        map.bool(false);
        map.u8(0);
        assert_eq!(
            translate_s2c(
                &mut ctx,
                hud::ids_767::clientbound::MAP_ITEM_DATA,
                &map.data,
                &reg,
            )
            .unwrap()
            .forward[0]
                .0,
            hud::ids_777::clientbound::MAP_ITEM_DATA
        );

        // Scoreboards & teams
        let mut disp = Writer::new();
        disp.varint(1);
        disp.string("obj");
        assert_eq!(
            translate_s2c(
                &mut ctx,
                hud::ids_767::clientbound::SET_DISPLAY_OBJECTIVE,
                &disp.data,
                &reg,
            )
            .unwrap()
            .forward[0]
                .0,
            hud::ids_777::clientbound::SET_DISPLAY_OBJECTIVE
        );

        let mut obj = Writer::new();
        obj.string("obj");
        obj.i8(1); // REMOVE
        assert_eq!(
            translate_s2c(
                &mut ctx,
                hud::ids_767::clientbound::SET_OBJECTIVE,
                &obj.data,
                &reg,
            )
            .unwrap()
            .forward[0]
                .0,
            hud::ids_777::clientbound::SET_OBJECTIVE
        );

        let mut team = Writer::new();
        team.string("red");
        team.i8(1); // REMOVE
        assert_eq!(
            translate_s2c(
                &mut ctx,
                hud::ids_767::clientbound::SET_PLAYER_TEAM,
                &team.data,
                &reg,
            )
            .unwrap()
            .forward[0]
                .0,
            hud::ids_777::clientbound::SET_PLAYER_TEAM
        );

        let mut score = Writer::new();
        score.string("Steve");
        score.string("obj");
        score.varint(10);
        score.bool(false);
        score.bool(false);
        assert_eq!(
            translate_s2c(
                &mut ctx,
                hud::ids_767::clientbound::SET_SCORE,
                &score.data,
                &reg,
            )
            .unwrap()
            .forward[0]
                .0,
            hud::ids_777::clientbound::SET_SCORE
        );

        let mut reset_score = Writer::new();
        reset_score.string("Steve");
        reset_score.bool(false);
        assert_eq!(
            translate_s2c(
                &mut ctx,
                hud::ids_767::clientbound::RESET_SCORE,
                &reset_score.data,
                &reg,
            )
            .unwrap()
            .forward[0]
                .0,
            hud::ids_777::clientbound::RESET_SCORE
        );

        // Titles
        let mut title = Writer::new();
        write_nbt_text(&mut title, "Hi");
        assert_eq!(
            translate_s2c(
                &mut ctx,
                hud::ids_767::clientbound::SET_TITLE_TEXT,
                &title.data,
                &reg,
            )
            .unwrap()
            .forward[0]
                .0,
            hud::ids_777::clientbound::SET_TITLE_TEXT
        );

        let mut anim = Writer::new();
        anim.i32(10);
        anim.i32(40);
        anim.i32(10);
        assert_eq!(
            translate_s2c(
                &mut ctx,
                hud::ids_767::clientbound::SET_TITLES_ANIMATION,
                &anim.data,
                &reg,
            )
            .unwrap()
            .forward[0]
                .0,
            hud::ids_777::clientbound::SET_TITLES_ANIMATION
        );

        // UPDATE_ADVANCEMENTS (0x74 -> 133)
        let mut adv = Writer::new();
        adv.bool(true); // reset
        adv.varint(0); // added
        adv.varint(0); // removed
        adv.varint(0); // progress
        let act = translate_s2c(
            &mut ctx,
            hud::ids_767::clientbound::UPDATE_ADVANCEMENTS,
            &adv.data,
            &reg,
        )
        .unwrap();
        assert_eq!(
            act.forward,
            vec![(
                hud::ids_777::clientbound::UPDATE_ADVANCEMENTS,
                vec![1, 0, 0, 0, 0],
            )]
        );
    }

    #[test]
    fn play_filters_see_767_payloads_in_both_directions() {
        use std::sync::Mutex;

        let seen = Arc::new(Mutex::new(Vec::new()));
        let mut reg = BridgeRegistry::new();
        // A server mod's extra byte after RotateHead's own fields. The filter takes it off.
        let extra = Arc::clone(&seen);
        reg.register_clientbound_play_filter(
            s2c_767::ROTATE_HEAD,
            Arc::new(move |_, payload| {
                extra.lock().unwrap().push(payload[2]);
                Some(payload[..2].to_vec())
            }),
        );
        // Two filters on one packet: the second sees what the first left.
        reg.register_serverbound_play_filter(
            c2s_767::SET_CARRIED_ITEM,
            Arc::new(|_, payload| Some(vec![payload[0], payload[1] + 1])),
        );
        reg.register_serverbound_play_filter(
            c2s_767::SET_CARRIED_ITEM,
            Arc::new(|_, payload| (payload[1] == 4).then(|| vec![0, 8])),
        );
        let mut ctx = ConnectionTranslator::new(UpstreamTarget::parse("127.0.0.1").unwrap());
        ctx.set_state(ProtocolState::Play);

        let head = ctx.translate_s2c(s2c_767::ROTATE_HEAD, &[9, 32, 1], &reg).unwrap();
        assert_eq!(head.forward, vec![(s2c_777::ROTATE_HEAD, vec![9, 32])]);
        assert_eq!(*seen.lock().unwrap(), vec![1]);

        for (slot, expected) in [(2, 3), (3, 8)] {
            let sent = ctx.translate_c2s(c2s_777::SET_CARRIED_ITEM, &[0, slot], &reg).unwrap();
            assert_eq!(sent.forward, vec![(c2s_767::SET_CARRIED_ITEM, vec![0, expected])]);
        }
        let other = ctx.translate_c2s(c2s_777::KEEP_ALIVE, &[0; 8], &reg).unwrap();
        assert_eq!(other.forward, vec![(c2s_767::KEEP_ALIVE, vec![0; 8])]);
    }

    #[test]
    fn chunk_sections_translate_all_sections_even_when_taller_than_section_count() {
        let (remap, reg) = (RemapTable::new(), BridgeRegistry::new());
        for height in [16i16, 24, 32] {
            let mut sections = Writer::new();
            for index in 0..height {
                sections.i16(index);
                for value in [0, 3] {
                    // Single-valued palette: block (air = 0), then biome (3).
                    sections.u8(0);
                    sections.varint(value);
                    sections.varint(0);
                }
            }
            let out = translate_chunk_sections(&sections.data, 24, 16, 6, &remap, &reg).unwrap();
            let mut r = Reader::new(&out);
            for index in 0..height {
                assert_eq!(r.i16().unwrap(), index);
                assert_eq!(r.i16().unwrap(), 0); // fluids_count
                assert_eq!(r.u8().unwrap(), 0);
                assert_eq!(r.varint().unwrap(), 0); // block palette
                assert_eq!(r.u8().unwrap(), 0);
                assert_eq!(r.varint().unwrap(), 3); // biome palette
            }
            assert_eq!(r.remaining(), 0);
        }
    }

    #[test]
    fn placeholder_entity_metadata_sanitized_in_play_s2c() {
        let mut ctx = ConnectionTranslator::new(UpstreamTarget::parse("127.0.0.1").unwrap());
        ctx.set_state(ProtocolState::Play);
        ctx.remap.record_entity(250, "modx:boss".into());
        let mut reg = BridgeRegistry::new();
        reg.register_entity_mapper(
            "modx".to_owned(),
            Arc::new(|_| Some(crate::api::entity_placeholders::ARMOR_STAND)),
        );

        // ADD_ENTITY for modded entity 77 (type 250 -> armor_stand placeholder).
        let mut add = Writer::new();
        add.varint(77);
        add.uuid(0x11);
        add.varint(250);
        add.f64(0.0);
        add.f64(64.0);
        add.f64(0.0);
        add.i8(0);
        add.i8(0);
        add.i8(0);
        add.varint(0);
        add.i16(0);
        add.i16(0);
        add.i16(0);
        let _ = ctx.translate_s2c(s2c_767::ADD_ENTITY, &add.data, &reg).unwrap();
        assert!(ctx.placeholder_entities.contains(&77));

        // SET_ENTITY_DATA keeps base idx 0 BYTE (0) and strips subclass idx 15 INT (1).
        let mut meta = Writer::new();
        meta.varint(77);
        meta.u8(0);
        meta.varint(0); // BYTE
        meta.i8(0x01);
        meta.u8(15);
        meta.varint(1); // INT
        meta.varint(99);
        meta.u8(0xFF);
        let act = ctx
            .translate_s2c(s2c_767::SET_ENTITY_DATA, &meta.data, &reg)
            .unwrap();
        let mut r = Reader::new(&act.forward[0].1);
        assert_eq!(r.varint().unwrap(), 77);
        assert_eq!(r.u8().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0); // BYTE
        assert_eq!(r.i8().unwrap(), 0x01);
        assert_eq!(r.u8().unwrap(), 0xFF);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn open_screen_and_advanced_open_screen_reply_container_close_on_modded_menu() {
        let mut ctx = ConnectionTranslator::new(UpstreamTarget::parse("127.0.0.1").unwrap());
        ctx.set_state(ProtocolState::Play);
        ctx.remap.record_menu(31, "mymod:crusher".into());
        let reg = BridgeRegistry::new();

        let mut open = Writer::new();
        open.varint(6);
        open.varint(31);
        write_nbt_text(&mut open, "Crusher");
        let act = ctx
            .translate_s2c(s2c_767::OPEN_SCREEN, &open.data, &reg)
            .unwrap();
        assert!(act.forward.is_empty());
        assert_eq!(act.reply_to_sender, vec![(c2s_767::CONTAINER_CLOSE, vec![6])]);

        let mut adv = Writer::new();
        adv.varint(8);
        adv.varint(31);
        write_nbt_text(&mut adv, "AdvCrusher");
        adv.byte_array(&[0xAA]);
        let mut payload = Writer::new();
        payload.string("neoforge:advanced_open_screen");
        payload.bytes(&adv.data);
        let adv_act = ctx
            .translate_s2c(s2c_767::CUSTOM_PAYLOAD, &payload.data, &reg)
            .unwrap();
        assert!(adv_act.forward.is_empty());
        assert_eq!(
            adv_act.reply_to_sender,
            vec![(c2s_767::CONTAINER_CLOSE, vec![8])]
        );
    }

    #[test]
    fn start_configuration_retains_play_state_until_ack_and_queues_lifecycle_event() {
        let mut ctx = ConnectionTranslator::new(UpstreamTarget::parse("127.0.0.1").unwrap());
        ctx.set_state(ProtocolState::Play);
        ctx.entities.insert(5, 10);
        ctx.placeholder_entities.insert(5);
        ctx.recent_blocks.insert(123, 1);
        ctx.remap.record_item(2_500, "mymod:x".into());
        ctx.dimension_types.push((
            "minecraft:overworld".into(),
            crate::translate::DimensionInfo {
                min_y: -64,
                height: 384,
                sea_level: 63,
            },
        ));
        ctx.menu_extra_revision = 3;
        ctx.containers
            .set_slot(0, 5, containers::CachedSlot::empty());

        let reg = BridgeRegistry::new();
        let act = ctx
            .translate_s2c(s2c_767::START_CONFIGURATION, &[], &reg)
            .unwrap();
        // S2C-only/Configuration state clears immediately; callback is queued for post-lock dispatch.
        assert!(ctx.placeholder_entities.is_empty());
        assert!(ctx.dimension_types.is_empty());
        assert_eq!(ctx.menu_extra_revision, 0);
        assert_eq!(ctx.remap.item_resource_name(2_500), None);
        assert_eq!(
            act.lifecycle_events,
            vec![crate::translate::LifecycleEvent::StartConfiguration]
        );
        // Play caches and c2s_play_remap stay intact until C2S acknowledges Configuration.
        assert_eq!(ctx.entities.get(&5), Some(&10));
        assert_eq!(ctx.recent_blocks.get(&123), Some(&1));
        assert_eq!(
            ctx.c2s_remap().item_resource_name(2_500).as_deref(),
            Some("mymod:x")
        );
        // Emits START_CONFIGURATION + both proactive queries (sunrise:payloads + sunrise:menu_extra).
        assert_eq!(act.forward.len(), 3);
        assert_eq!(act.forward[0].0, s2c_777::START_CONFIGURATION);

        // Once the client sends CONFIGURATION_ACKNOWLEDGED, Play caches and snapshot clear.
        let ack = ctx
            .translate_c2s(c2s_777::CONFIGURATION_ACKNOWLEDGED, &[], &reg)
            .unwrap();
        assert_eq!(
            ack.forward,
            vec![(c2s_767::CONFIGURATION_ACKNOWLEDGED, Vec::new())]
        );
        assert_eq!(ctx.c2s_state, ProtocolState::Configuration);
        assert!(ctx.entities.is_empty());
        assert!(ctx.recent_blocks.is_empty());
        assert!(ctx.c2s_play_remap.is_none());
        assert_eq!(ctx.c2s_remap().item_resource_name(2_500), None);
    }

    #[test]
    fn remove_entities_clears_vehicle_state_only_for_active_vehicle() {
        let mut ctx = ConnectionTranslator::new(UpstreamTarget::parse("127.0.0.1").unwrap());
        ctx.set_state(ProtocolState::Play);
        let reg = BridgeRegistry::new();

        ctx.in_vehicle = true;
        ctx.vehicle_entity_id = Some(44);
        ctx.entities.insert(44, 10);
        ctx.entities.insert(99, 10);
        ctx.placeholder_entities.insert(99);

        // Removing unrelated entity 99 leaves vehicle state intact.
        let mut rem_other = Writer::new();
        rem_other.varint(1);
        rem_other.varint(99);
        let _ = ctx
            .translate_s2c(s2c_767::REMOVE_ENTITIES, &rem_other.data, &reg)
            .unwrap();
        assert!(ctx.in_vehicle);
        assert_eq!(ctx.vehicle_entity_id, Some(44));
        assert!(!ctx.placeholder_entities.contains(&99));

        // Removing vehicle entity 44 clears in_vehicle and vehicle_entity_id.
        let mut rem_veh = Writer::new();
        rem_veh.varint(1);
        rem_veh.varint(44);
        let _ = ctx
            .translate_s2c(s2c_767::REMOVE_ENTITIES, &rem_veh.data, &reg)
            .unwrap();
        assert!(!ctx.in_vehicle);
        assert_eq!(ctx.vehicle_entity_id, None);
    }

    #[test]
    fn advanced_container_set_data_forwards_i32_via_menu_data_when_negotiated() {
        let reg = BridgeRegistry::new();
        let mut ctx = ConnectionTranslator::new(UpstreamTarget::parse("127.0.0.1").unwrap());
        ctx.set_state(ProtocolState::Play);

        let make_acd = |val: i32| {
            let mut body = Writer::new();
            body.u8(7);
            body.i16(3);
            body.varint(val);
            let mut pkt = Writer::new();
            pkt.string("neoforge:advanced_container_set_data");
            pkt.bytes(&body.data);
            pkt.data
        };

        // Without negotiation (rev 0), out-of-i16 clamps and increments diagnostic counter.
        crate::diag::reset_key("container_data_clamped", "container_7_3");
        let clamped = ctx
            .translate_s2c(s2c_767::CUSTOM_PAYLOAD, &make_acd(100_000), &reg)
            .unwrap();
        assert_eq!(clamped.forward[0].0, s2c_777::CONTAINER_SET_DATA);
        assert_eq!(
            crate::diag::count("container_data_clamped", "container_7_3"),
            1
        );

        // With menu_extra_revision >= 2, full i32 forwards on sunrise:menu_data.
        ctx.menu_extra_revision = 2;
        let live = ctx
            .translate_s2c(s2c_767::CUSTOM_PAYLOAD, &make_acd(100_000), &reg)
            .unwrap();
        assert_eq!(live.forward[0].0, s2c_777::CUSTOM_PAYLOAD);
        let mut r = Reader::new(&live.forward[0].1);
        assert_eq!(
            r.string(256).unwrap(),
            crate::translate::configuration::SUNRISE_MENU_DATA_CHANNEL
        );
        assert_eq!(r.varint().unwrap(), 7);
        assert_eq!(r.u16().unwrap(), 3);
        assert_eq!(r.i32().unwrap(), 100_000);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn creative_mode_slot_passes_active_registry_and_remap_table() {
        let mut ctx = ConnectionTranslator::new(UpstreamTarget::parse("127.0.0.1").unwrap());
        ctx.set_state(ProtocolState::Play);
        // Shift item 1 -> 557 via frozen registry.
        ctx.remap.record_item(557, "minecraft:stone".into());
        let mut reg = BridgeRegistry::new();
        reg.register_item_mapper("modc".to_owned(), Arc::new(|_| Some(888)));
        let stone_777 = crate::vanilla_registries::vanilla_item_name_to_777("minecraft:stone")
            .unwrap();

        let mut creative = Writer::new();
        creative.i16(36);
        creative.varint(4); // count
        creative.varint(stone_777); // 777 stone
        creative.varint(0);
        creative.varint(0);
        let act = ctx
            .translate_c2s(
                gameplay::ids_777::serverbound::SET_CREATIVE_MODE_SLOT,
                &creative.data,
                &reg,
            )
            .unwrap();
        assert_eq!(act.forward.len(), 1);
        assert_eq!(
            act.forward[0].0,
            gameplay::ids_767::serverbound::SET_CREATIVE_MODE_SLOT
        );
        let mut r = Reader::new(&act.forward[0].1);
        assert_eq!(r.i16().unwrap(), 36);
        assert_eq!(r.varint().unwrap(), 4);
        assert_eq!(r.varint().unwrap(), 557); // reverse-remapped via active RemapTable!
    }

    #[test]
    fn set_entity_link_and_play_resource_packs_and_server_links_translate() {
        let mut ctx = ConnectionTranslator::new(UpstreamTarget::parse("127.0.0.1").unwrap());
        ctx.set_state(ProtocolState::Play);
        let reg = BridgeRegistry::new();

        // SET_ENTITY_LINK (0x59 -> 102)
        let mut link = Writer::new();
        link.i32(10);
        link.i32(20);
        let link_act = ctx
            .translate_s2c(s2c_767::SET_ENTITY_LINK, &link.data, &reg)
            .unwrap();
        assert_eq!(link_act.forward, vec![(s2c_777::SET_ENTITY_LINK, link.data)]);

        // RESOURCE_PACK_POP (0x45 -> 81)
        let mut pop = Writer::new();
        pop.bool(true);
        pop.uuid(0xABCD);
        let pop_act = ctx
            .translate_s2c(s2c_767::RESOURCE_PACK_POP, &pop.data, &reg)
            .unwrap();
        assert_eq!(pop_act.forward, vec![(s2c_777::RESOURCE_PACK_POP, pop.data)]);

        // RESOURCE_PACK_PUSH (0x46 -> 82) rewrites legacy prompt text component.
        let mut click = std::collections::BTreeMap::new();
        click.insert("action".to_owned(), crate::wire::NbtValue::String("open_url".into()));
        click.insert("value".to_owned(), crate::wire::NbtValue::String("https://rp.example".into()));
        let mut prompt = std::collections::BTreeMap::new();
        prompt.insert("text".to_owned(), crate::wire::NbtValue::String("Use RP".into()));
        prompt.insert("clickEvent".to_owned(), crate::wire::NbtValue::Compound(click.clone()));
        let mut push = Writer::new();
        push.uuid(0x1234);
        push.string("https://rp.example/a.zip");
        push.string("deadbeef");
        push.bool(false);
        push.bool(true);
        crate::wire::write_nbt_value(&mut push, &crate::wire::NbtValue::Compound(prompt));
        let push_act = ctx
            .translate_s2c(s2c_767::RESOURCE_PACK_PUSH, &push.data, &reg)
            .unwrap();
        assert_eq!(push_act.forward[0].0, s2c_777::RESOURCE_PACK_PUSH);
        let mut pr = Reader::new(&push_act.forward[0].1);
        let _ = pr.uuid().unwrap();
        assert_eq!(pr.string(256).unwrap(), "https://rp.example/a.zip");
        assert_eq!(pr.string(40).unwrap(), "deadbeef");
        assert!(!pr.bool().unwrap());
        assert!(pr.bool().unwrap());
        let crate::wire::NbtValue::Compound(pm) = crate::wire::read_nbt_value(&mut pr).unwrap()
        else {
            panic!("expected prompt compound");
        };
        assert!(!pm.contains_key("clickEvent"));
        assert!(pm.contains_key("click_event"));

        // SERVER_LINKS (0x7B -> 140) rewrites custom link label.
        let mut label = std::collections::BTreeMap::new();
        label.insert("text".to_owned(), crate::wire::NbtValue::String("Docs".into()));
        label.insert("clickEvent".to_owned(), crate::wire::NbtValue::Compound(click));
        let mut links = Writer::new();
        links.varint(1);
        links.bool(false);
        crate::wire::write_nbt_value(&mut links, &crate::wire::NbtValue::Compound(label));
        links.string("https://docs.example");
        let links_act = ctx
            .translate_s2c(s2c_767::SERVER_LINKS, &links.data, &reg)
            .unwrap();
        assert_eq!(links_act.forward[0].0, s2c_777::SERVER_LINKS);
        let mut lr = Reader::new(&links_act.forward[0].1);
        assert_eq!(lr.varint().unwrap(), 1);
        assert!(!lr.bool().unwrap());
        let crate::wire::NbtValue::Compound(lm) = crate::wire::read_nbt_value(&mut lr).unwrap()
        else {
            panic!("expected label compound");
        };
        assert!(lm.contains_key("click_event"));
        assert_eq!(lr.string(256).unwrap(), "https://docs.example");

        // C2S RESOURCE_PACK (50 -> 0x2B)
        let mut resp = Writer::new();
        resp.uuid(0x1234);
        resp.varint(3);
        let resp_act = ctx
            .translate_c2s(c2s_777::RESOURCE_PACK, &resp.data, &reg)
            .unwrap();
        assert_eq!(resp_act.forward, vec![(c2s_767::RESOURCE_PACK, resp.data)]);
    }

    #[test]
    fn pick_item_from_block_and_entity_use_recent_state_and_cached_inventory() {
        let pack_pos = |x: i32, y: i32, z: i32| -> i64 {
            ((i64::from(x) & 0x3FF_FFFF) << 38)
                | ((i64::from(z) & 0x3FF_FFFF) << 12)
                | (i64::from(y) & 0xFFF)
        };
        let mut ctx = ConnectionTranslator::new(UpstreamTarget::parse("127.0.0.1").unwrap());
        ctx.set_state(ProtocolState::Play);
        let reg = BridgeRegistry::new();
        // Record stone item (id 1) and armor_stand item (id 1084).
        ctx.remap.record_item(1, "minecraft:stone".into());
        ctx.remap.record_item(1084, "minecraft:armor_stand".into());
        ctx.remap
            .record_entity(crate::vanilla_registries::ENTITY_767_ARMOR_STAND, "minecraft:armor_stand".into());

        // Populate hotbar slot 2 (menu slot 38) with stone (id 1) and main inv slot 10 with armor_stand (id 1084).
        let mut slot_stone = Writer::new();
        slot_stone.i8(-2);
        slot_stone.varint(1);
        slot_stone.i16(2);
        slot_stone.varint(1);
        slot_stone.varint(1);
        slot_stone.varint(0);
        slot_stone.varint(0);
        let _ = ctx
            .translate_s2c(s2c_767::CONTAINER_SET_SLOT, &slot_stone.data, &reg)
            .unwrap();

        let mut slot_stand = Writer::new();
        slot_stand.i8(-2);
        slot_stand.varint(2);
        slot_stand.i16(10);
        slot_stand.varint(1);
        slot_stand.varint(1084);
        slot_stand.varint(0);
        slot_stand.varint(0);
        let _ = ctx
            .translate_s2c(s2c_767::CONTAINER_SET_SLOT, &slot_stand.data, &reg)
            .unwrap();

        // 1. BLOCK_UPDATE at (3, 64, 5) with stone state 1.
        let pos1 = pack_pos(3, 64, 5);
        let mut bu = Writer::new();
        bu.i64(pos1);
        bu.varint(1);
        let _ = ctx.translate_s2c(s2c_767::BLOCK_UPDATE, &bu.data, &reg).unwrap();
        let mut pick1 = Writer::new();
        pick1.i64(pos1);
        pick1.bool(false);
        let p1 = ctx
            .translate_c2s(
                gameplay::ids_777::serverbound::PICK_ITEM_FROM_BLOCK,
                &pick1.data,
                &reg,
            )
            .unwrap();
        assert_eq!(
            p1.forward,
            vec![(gameplay::ids_767::serverbound::PICK_ITEM, vec![2])]
        );

        // 2. SECTION_BLOCKS_UPDATE at section (1, 4, 2) with local (2, 3, 4) -> (18, 67, 36) state 1.
        let section_pos = ((1i64 & 0x3F_FFFF) << 42) | ((2i64 & 0x3F_FFFF) << 20) | (4i64 & 0xF_FFFF);
        let local = (2u64 << 8) | (4u64 << 4) | 3u64;
        let entry = ((1u64) << 12) | local;
        let mut sbu = Writer::new();
        sbu.i64(section_pos);
        sbu.varint(1);
        sbu.varlong(entry as i64);
        let _ = ctx
            .translate_s2c(s2c_767::SECTION_BLOCKS_UPDATE, &sbu.data, &reg)
            .unwrap();
        let pos2 = pack_pos(18, 67, 36);
        let mut pick2 = Writer::new();
        pick2.i64(pos2);
        pick2.bool(false);
        let p2 = ctx
            .translate_c2s(
                gameplay::ids_777::serverbound::PICK_ITEM_FROM_BLOCK,
                &pick2.data,
                &reg,
            )
            .unwrap();
        assert_eq!(
            p2.forward,
            vec![(gameplay::ids_767::serverbound::PICK_ITEM, vec![2])]
        );

        // 3. ADD_ENTITY for armor stand id 50 -> PICK_ITEM_FROM_ENTITY emits slot 10.
        let mut add = Writer::new();
        add.varint(50);
        add.uuid(0x50);
        add.varint(crate::vanilla_registries::ENTITY_767_ARMOR_STAND);
        add.f64(0.0);
        add.f64(64.0);
        add.f64(0.0);
        add.i8(0);
        add.i8(0);
        add.i8(0);
        add.varint(0);
        add.i16(0);
        add.i16(0);
        add.i16(0);
        let _ = ctx.translate_s2c(s2c_767::ADD_ENTITY, &add.data, &reg).unwrap();
        let mut pe = Writer::new();
        pe.varint(50);
        pe.bool(false);
        let pe_act = ctx
            .translate_c2s(
                gameplay::ids_777::serverbound::PICK_ITEM_FROM_ENTITY,
                &pe.data,
                &reg,
            )
            .unwrap();
        assert_eq!(
            pe_act.forward,
            vec![(gameplay::ids_767::serverbound::PICK_ITEM, vec![10])]
        );

        // Missing block/entity drops cleanly.
        let mut missing = Writer::new();
        missing.i64(pack_pos(999, 10, 999));
        missing.bool(false);
        assert!(
            ctx.translate_c2s(
                gameplay::ids_777::serverbound::PICK_ITEM_FROM_BLOCK,
                &missing.data,
                &reg,
            )
            .unwrap()
            .forward
            .is_empty()
        );
    }

    #[test]
    fn advanced_open_screen_accepts_runtime_overridden_menu_id_above_24() {
        let _guard = crate::vanilla_registries::RuntimeRegistriesTestGuard::new();
        let json = r#"{
            "minecraft:menu": {
                "entries": {
                    "minecraft:furnace": { "protocol_id": 9104 }
                }
            }
        }"#;
        crate::api::load_sunrise_registries_json_str(json).expect("valid registries json");

        let mut ctx = ConnectionTranslator::new(UpstreamTarget::parse("127.0.0.1").unwrap());
        ctx.set_state(ProtocolState::Play);
        ctx.remap.record_menu(30, "minecraft:furnace".into());
        let reg = BridgeRegistry::new();

        let mut inner = Writer::new();
        inner.varint(5); // window_id
        inner.varint(30); // shifted furnace
        inner.u8(8); // TAG_String ""
        inner.u16(0);
        inner.byte_array(&[]);
        let mut payload = Writer::new();
        payload.string("neoforge:advanced_open_screen");
        payload.bytes(&inner.data);

        let act = ctx
            .translate_s2c(s2c_767::CUSTOM_PAYLOAD, &payload.data, &reg)
            .unwrap();
        assert_eq!(act.forward.len(), 1);
        assert_eq!(act.forward[0].0, s2c_777::OPEN_SCREEN);
        let mut r = Reader::new(&act.forward[0].1);
        assert_eq!(r.varint().unwrap(), 5);
        assert_eq!(r.varint().unwrap(), 9104);
    }

    #[test]
    fn armor_stand_interact_default_uses_resolved_resource_name() {
        let mut ctx = ConnectionTranslator::new(UpstreamTarget::parse("127.0.0.1").unwrap());
        ctx.set_state(ProtocolState::Play);
        ctx.remap.record_entity(250, "minecraft:armor_stand".into());
        ctx.remap.record_entity(3, "mymod:npc".into());
        ctx.entities.insert(10, 250);
        ctx.entities.insert(11, 3);
        let reg = BridgeRegistry::new();

        let send_interact = |ctx: &mut ConnectionTranslator, eid: i32| {
            let mut w = Writer::new();
            w.varint(eid);
            w.varint(0); // main hand
            w.u8(0); // LpVec3 zero
            w.bool(false); // sneaking
            ctx.translate_c2s(c2s_777::INTERACT, &w.data, &reg).unwrap()
        };

        // Shifted armor stand (250 -> minecraft:armor_stand) must default to INTERACT_AT (2).
        let a1 = send_interact(&mut ctx, 10);
        assert_eq!(a1.forward.len(), 1);
        let mut r1 = Reader::new(&a1.forward[0].1);
        assert_eq!(r1.varint().unwrap(), 10);
        assert_eq!(r1.varint().unwrap(), 2);

        // Non-armor-stand occupying canonical armor-stand ID 3 must default to INTERACT (0).
        let a2 = send_interact(&mut ctx, 11);
        assert_eq!(a2.forward.len(), 1);
        let mut r2 = Reader::new(&a2.forward[0].1);
        assert_eq!(r2.varint().unwrap(), 11);
        assert_eq!(r2.varint().unwrap(), 0);
    }

    #[test]
    fn forget_and_replace_chunk_invalidate_recent_blocks_for_pick_item() {
        let mut ctx = ConnectionTranslator::new(UpstreamTarget::parse("127.0.0.1").unwrap());
        ctx.set_state(ProtocolState::Play);
        let reg = BridgeRegistry::new();
        let pack_pos = |x: i32, y: i32, z: i32| -> i64 {
            (((x as i64) & 0x3FF_FFFF) << 38)
                | (((z as i64) & 0x3FF_FFFF) << 12)
                | ((y as i64) & 0xFFF)
        };
        let stone_767 = ctx.remap.item_id_767_by_name("minecraft:stone").unwrap();
        let mut stone_set = Writer::new();
        stone_set.i8(0);
        stone_set.varint(1);
        stone_set.i16(38);
        stone_set.varint(1);
        stone_set.varint(stone_767);
        stone_set.varint(0);
        stone_set.varint(0);
        let _ = ctx
            .translate_s2c(s2c_767::CONTAINER_SET_SLOT, &stone_set.data, &reg)
            .unwrap();

        let pos_c00 = pack_pos(2, 64, 3); // chunk (0, 0)
        let pos_neg = pack_pos(-1, 64, -17); // chunk (-1, -2)
        let pos_c10 = pack_pos(18, 64, 3); // chunk (1, 0)
        for pos in [pos_c00, pos_neg, pos_c10] {
            let mut bu = Writer::new();
            bu.i64(pos);
            bu.varint(1); // stone
            let _ = ctx.translate_s2c(s2c_767::BLOCK_UPDATE, &bu.data, &reg).unwrap();
        }

        // FORGET_LEVEL_CHUNK for (-1, -2) invalidates only pos_neg.
        let packed_neg = (i64::from(-1i32) & 0xFFFF_FFFF) | (i64::from(-2i32) << 32);
        let mut forget = Writer::new();
        forget.i64(packed_neg);
        let _ = ctx
            .translate_s2c(s2c_767::FORGET_LEVEL_CHUNK, &forget.data, &reg)
            .unwrap();
        assert!(!ctx.recent_blocks.contains_key(&pos_neg));
        assert!(ctx.recent_blocks.contains_key(&pos_c00));
        assert!(ctx.recent_blocks.contains_key(&pos_c10));

        // LEVEL_CHUNK_WITH_LIGHT replacing chunk (0, 0) invalidates pos_c00 while preserving pos_c10.
        let mut chunk = Writer::new();
        chunk.i32(0);
        chunk.i32(0);
        chunk.u8(0); // empty heightmaps NBT
        chunk.byte_array(&[]);
        chunk.varint(0); // 0 block entities
        chunk.long_array(&[]);
        chunk.long_array(&[]);
        chunk.long_array(&[]);
        chunk.long_array(&[]);
        chunk.varint(0);
        chunk.varint(0);
        let _ = ctx
            .translate_s2c(s2c_767::LEVEL_CHUNK_WITH_LIGHT, &chunk.data, &reg)
            .unwrap();
        assert!(!ctx.recent_blocks.contains_key(&pos_c00));
        assert!(ctx.recent_blocks.contains_key(&pos_c10));

        // PICK_ITEM_FROM_BLOCK for invalidated chunk (0, 0) drops cleanly.
        let mut pick_old = Writer::new();
        pick_old.i64(pos_c00);
        pick_old.bool(false);
        assert!(ctx
            .translate_c2s(
                gameplay::ids_777::serverbound::PICK_ITEM_FROM_BLOCK,
                &pick_old.data,
                &reg,
            )
            .unwrap()
            .forward
            .is_empty());
    }

    #[test]
    fn in_flight_container_click_and_creative_slot_survive_start_configuration_until_ack() {
        let mut ctx = ConnectionTranslator::new(UpstreamTarget::parse("127.0.0.1").unwrap());
        ctx.set_state(ProtocolState::Play);
        let reg = BridgeRegistry::new();

        let diamond_767 = 805;
        let diamond_777 = crate::vanilla_registries::vanilla_item_name_to_777("minecraft:diamond")
            .unwrap();
        // Record shifted Play-era item mapping: 767 id 900 -> minecraft:diamond.
        ctx.remap.record_item(900, "minecraft:diamond".into());

        // Populate cached slot 5 in container 0 with raw 767 diamond (count=3, item=900, 0 added, 0 removed).
        let mut cached_set = Writer::new();
        cached_set.i8(0);
        cached_set.varint(1);
        cached_set.i16(5);
        cached_set.varint(3);
        cached_set.varint(900);
        cached_set.varint(0);
        cached_set.varint(0);
        let _ = ctx
            .translate_s2c(s2c_767::CONTAINER_SET_SLOT, &cached_set.data, &reg)
            .unwrap();

        // Server sends START_CONFIGURATION and then immediately mutates ctx.remap with new Config data.
        let _ = ctx
            .translate_s2c(s2c_767::START_CONFIGURATION, &[], &reg)
            .unwrap();
        assert_eq!(ctx.s2c_state, ProtocolState::Configuration);
        assert_eq!(ctx.c2s_state, ProtocolState::Play);
        ctx.remap.record_item(950, "minecraft:diamond".into());

        // In-flight C2S CONTAINER_CLICK must still resolve cached 767 bytes (item 900), NOT [0] air.
        let mut click = Writer::new();
        click.varint(0); // container_id
        click.varint(1); // state_id
        click.i16(5); // slot
        click.i8(0); // button
        click.varint(0); // PICKUP
        click.varint(1); // changed_len
        click.i16(5); // changed_slot
        click.bool(true); // present
        click.varint(diamond_777);
        click.varint(3);
        click.varint(0);
        click.varint(0);
        click.bool(false); // empty carried slot
        let click_act = ctx
            .translate_c2s(c2s_777::CONTAINER_CLICK, &click.data, &reg)
            .unwrap();
        assert_eq!(click_act.forward.len(), 1);
        let mut cr = Reader::new(&click_act.forward[0].1);
        let _ = (
            cr.u8().unwrap(),
            cr.varint().unwrap(),
            cr.i16().unwrap(),
            cr.i8().unwrap(),
            cr.varint().unwrap(),
        );
        assert_eq!(cr.varint().unwrap(), 1); // changed_len
        assert_eq!(cr.i16().unwrap(), 5);
        assert_eq!(cr.varint().unwrap(), 3); // count (NOT 0 air!)
        assert_eq!(cr.varint().unwrap(), 900); // Play-era shifted ID

        // In-flight C2S SET_CREATIVE_MODE_SLOT must also use Play-era remap (900, not Config 950).
        let mut creative = Writer::new();
        creative.i16(36);
        creative.varint(1); // count
        creative.varint(diamond_777);
        creative.varint(0); // positive components
        creative.varint(0); // negative components
        let creative_act = ctx
            .translate_c2s(
                gameplay::ids_777::serverbound::SET_CREATIVE_MODE_SLOT,
                &creative.data,
                &reg,
            )
            .unwrap();
        let mut crr = Reader::new(&creative_act.forward[0].1);
        assert_eq!(crr.i16().unwrap(), 36);
        assert_eq!(crr.varint().unwrap(), 1);
        assert_eq!(crr.varint().unwrap(), 900);
        assert_ne!(900, diamond_767);

        // CONFIGURATION_ACKNOWLEDGED transitions C2S and clears Play caches & snapshot.
        let _ = ctx
            .translate_c2s(c2s_777::CONFIGURATION_ACKNOWLEDGED, &[], &reg)
            .unwrap();
        assert_eq!(ctx.c2s_state, ProtocolState::Configuration);
        assert!(ctx.c2s_play_remap.is_none());
        assert_eq!(
            ctx.c2s_remap().item_resource_name(950).as_deref(),
            Some("minecraft:diamond")
        );
    }

    #[test]
    fn configuration_acknowledged_bypasses_c2s_play_filters() {
        let mut reg = BridgeRegistry::new();
        reg.register_serverbound_play_packet_filter(
            c2s_767::CONFIGURATION_ACKNOWLEDGED,
            Arc::new(|_, _| crate::api::FilterAction::Drop),
        );
        let mut ctx = ConnectionTranslator::new(UpstreamTarget::parse("127.0.0.1").unwrap());
        ctx.set_state(ProtocolState::Play);

        let act = ctx
            .translate_c2s(c2s_777::CONFIGURATION_ACKNOWLEDGED, &[], &reg)
            .unwrap();
        assert_eq!(
            act.forward,
            vec![(c2s_767::CONFIGURATION_ACKNOWLEDGED, Vec::new())]
        );
        assert_eq!(ctx.c2s_state, ProtocolState::Configuration);
    }

    fn make_respawn_payload() -> Vec<u8> {
        let mut w = Writer::new();
        w.varint(0);
        w.string("minecraft:the_nether");
        w.i64(0);
        w.u8(0);
        w.i8(-1);
        w.bool(false);
        w.bool(false);
        w.bool(false);
        w.varint(0);
        w.u8(0);
        w.data
    }

    #[test]
    fn clientbound_filter_batch_keeps_respawn_and_reply_when_later_packet_fails() {
        let mut reg = BridgeRegistry::new();
        reg.register_clientbound_play_packet_filter(
            s2c_767::RESPAWN,
            Arc::new(|_, payload| {
                crate::api::FilterAction::Replace {
                    packets: vec![
                        (s2c_767::RESPAWN, payload.to_vec()),
                        (s2c_767::BLOCK_UPDATE, vec![0xFF]), // malformed -> Err
                    ],
                    replies: vec![(c2s_767::KEEP_ALIVE, vec![1, 2, 3, 4, 5, 6, 7, 8])],
                }
            }),
        );
        let mut ctx = ConnectionTranslator::new(UpstreamTarget::parse("127.0.0.1").unwrap());
        ctx.set_state(ProtocolState::Play);

        let act = ctx
            .translate_s2c(s2c_767::RESPAWN, &make_respawn_payload(), &reg)
            .unwrap();
        assert_eq!(act.forward.len(), 1);
        assert_eq!(act.forward[0].0, s2c_777::RESPAWN);
        assert_eq!(
            act.reply_to_sender,
            vec![(c2s_767::KEEP_ALIVE, vec![1, 2, 3, 4, 5, 6, 7, 8])]
        );
        assert_eq!(
            act.lifecycle_events,
            vec![crate::translate::LifecycleEvent::Respawn]
        );
        assert_eq!(ctx.current_dimension, "minecraft:the_nether");
    }

    #[test]
    fn phase_control_packets_and_respawn_lifecycle_boundary() {
        // 1. Server-received RESPAWN dropped by filter still queues LifecycleEvent::Respawn.
        let mut reg1 = BridgeRegistry::new();
        reg1.register_clientbound_play_packet_filter(
            s2c_767::RESPAWN,
            Arc::new(|_, _| crate::api::FilterAction::Drop),
        );
        let mut ctx1 = ConnectionTranslator::new(UpstreamTarget::parse("127.0.0.1").unwrap());
        ctx1.set_state(ProtocolState::Play);
        let act1 = ctx1
            .translate_s2c(s2c_767::RESPAWN, &make_respawn_payload(), &reg1)
            .unwrap();
        assert!(act1.forward.is_empty());
        assert_eq!(
            act1.lifecycle_events,
            vec![crate::translate::LifecycleEvent::Respawn]
        );

        // 2. Synthetic RESPAWN or START_CONFIGURATION emitted by a filter on KEEP_ALIVE
        //    must NOT queue Respawn lifecycle events or transition s2c_state.
        let mut reg2 = BridgeRegistry::new();
        reg2.register_clientbound_play_packet_filter(
            s2c_767::KEEP_ALIVE,
            Arc::new(|_, _| crate::api::FilterAction::Replace {
                packets: vec![
                    (s2c_767::RESPAWN, make_respawn_payload()),
                    (s2c_767::START_CONFIGURATION, Vec::new()),
                ],
                replies: Vec::new(),
            }),
        );
        let mut ctx2 = ConnectionTranslator::new(UpstreamTarget::parse("127.0.0.1").unwrap());
        ctx2.set_state(ProtocolState::Play);
        let act2 = ctx2
            .translate_s2c(s2c_767::KEEP_ALIVE, &[0; 8], &reg2)
            .unwrap();
        assert!(act2.lifecycle_events.is_empty());
        assert_eq!(ctx2.s2c_state, ProtocolState::Play);
        assert_eq!(act2.forward.len(), 1);
        assert_eq!(act2.forward[0].0, s2c_777::RESPAWN);

        // 3. Filter dropping START_CONFIGURATION cannot suppress it.
        let mut reg3 = BridgeRegistry::new();
        reg3.register_clientbound_play_packet_filter(
            s2c_767::START_CONFIGURATION,
            Arc::new(|_, _| crate::api::FilterAction::Drop),
        );
        let mut ctx3 = ConnectionTranslator::new(UpstreamTarget::parse("127.0.0.1").unwrap());
        ctx3.set_state(ProtocolState::Play);
        let act3 = ctx3
            .translate_s2c(s2c_767::START_CONFIGURATION, &[], &reg3)
            .unwrap();
        assert_eq!(ctx3.s2c_state, ProtocolState::Configuration);
        assert_eq!(act3.forward[0].0, s2c_777::START_CONFIGURATION);
        assert_eq!(
            act3.lifecycle_events,
            vec![crate::translate::LifecycleEvent::StartConfiguration]
        );
    }
}
