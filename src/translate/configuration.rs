//! Configuration state (`767 <-> 777`) packet translation and NeoForge 21.1.248 negotiation.

use crate::api::{BridgeRegistry, ChannelProbeContext, SessionInfo};
use crate::neoforge::{NeoForgeNegotiator, PayloadOutcome};
use crate::remap::RemapTable;
pub use crate::translate::registry_data::translate_registry_data_767_to_777;
use crate::translate::{DimensionInfo, ProtocolState, TranslationActions};
use crate::wire::{read_nbt_value, write_nbt_text, NbtValue, Reader, WireResult, Writer};

/// Channel used by Sunrise 26.3 for configuration-phase payload manifest negotiation.
pub const SUNRISE_PAYLOADS_CHANNEL: &str = "sunrise:payloads";

/// Channel used by Sunrise 26.3 for menu-extra revision negotiation (`crates/sunrise-protocol/src/menu_extra.rs`).
pub const SUNRISE_MENU_EXTRA_CHANNEL: &str = "sunrise:menu_extra";
/// Play-phase channel for full-width `i32` blockless menu data updates (`DataSlot`).
pub const SUNRISE_MENU_DATA_CHANNEL: &str = "sunrise:menu_data";
/// Minimum `sunrise:menu_extra` revision supporting `DATA_CHANNEL`.
pub const SUNRISE_MENU_EXTRA_LIVE_DATA_REVISION: u8 = 2;
/// Latest supported `sunrise:menu_extra` revision in Sunrise `814d486`.
pub const SUNRISE_MENU_EXTRA_REVISION: u8 = 3;

/// Global raw transport revision for `sunrise:payloads` (`payload_negotiation::RAW_PROTOCOL`).
const SUNRISE_RAW_PROTOCOL: u8 = 1;
const SUNRISE_CONTROL_QUERY: u8 = 0;
const SUNRISE_CONTROL_OFFER: u8 = 1;
const SUNRISE_MENU_EXTRA_QUERY: u8 = 0;
const SUNRISE_MENU_EXTRA_ANSWER: u8 = 1;

/// Tracks local mirroring of Sunrise's `sunrise:payloads` Configuration negotiation so
/// upstream `FinishConfiguration` is never delivered before the echoed `Offer`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub enum SunrisePayloadState {
    /// Client has not initiated `sunrise:payloads` negotiation (e.g. no declared payloads).
    #[default]
    Idle,
    /// Client sent `Control::Query` and we replied with `Control::Query`; waiting for
    /// `Control::Offer`. Holds upstream `FinishConfiguration` payload if it arrives early.
    AwaitingOffer { pending_finish: Option<Vec<u8>> },
    /// Client's `Control::Offer` has been echoed back.
    Completed,
}

/// MC 1.21.1 (767) Clientbound Configuration packet IDs.
pub mod s2c_767 {
    pub const COOKIE_REQUEST: i32 = 0;
    pub const CUSTOM_PAYLOAD: i32 = 1;
    pub const DISCONNECT: i32 = 2;
    pub const FINISH_CONFIGURATION: i32 = 3;
    pub const KEEP_ALIVE: i32 = 4;
    pub const PING: i32 = 5;
    pub const RESET_CHAT: i32 = 6;
    pub const REGISTRY_DATA: i32 = 7;
    pub const RESOURCE_PACK_POP: i32 = 8;
    pub const RESOURCE_PACK_PUSH: i32 = 9;
    pub const STORE_COOKIE: i32 = 10;
    pub const TRANSFER: i32 = 11;
    pub const UPDATE_ENABLED_FEATURES: i32 = 12;
    pub const UPDATE_TAGS: i32 = 13;
    pub const SELECT_KNOWN_PACKS: i32 = 14;
    pub const CUSTOM_REPORT_DETAILS: i32 = 15;
    pub const SERVER_LINKS: i32 = 16;
}

/// Sunrise 26.3 (777) Clientbound Configuration packet IDs (`sunrise-protocol/src/ids.rs`).
pub mod s2c_777 {
    pub const COOKIE_REQUEST: i32 = 0;
    pub const CUSTOM_PAYLOAD: i32 = 1;
    pub const DISCONNECT: i32 = 2;
    pub const FINISH_CONFIGURATION: i32 = 3;
    pub const KEEP_ALIVE: i32 = 4;
    pub const PING: i32 = 5;
    pub const RESET_CHAT: i32 = 6;
    pub const REGISTRY_DATA: i32 = 7;
    pub const RESOURCE_PACK_POP: i32 = 8;
    pub const RESOURCE_PACK_PUSH: i32 = 9;
    pub const STORE_COOKIE: i32 = 11;
    pub const TRANSFER: i32 = 12;
    pub const UPDATE_ENABLED_FEATURES: i32 = 13;
    pub const UPDATE_TAGS: i32 = 14;
    pub const SELECT_KNOWN_PACKS: i32 = 15;
    pub const CUSTOM_REPORT_DETAILS: i32 = 16;
    pub const SERVER_LINKS: i32 = 17;
}

/// Serverbound Configuration packet IDs (0..=7 match between 767 and 777; 8..=9 are 777-only).
#[allow(dead_code)]
pub mod c2s {
    pub const CLIENT_INFORMATION: i32 = 0;
    pub const COOKIE_RESPONSE: i32 = 1;
    pub const CUSTOM_PAYLOAD: i32 = 2;
    pub const FINISH_CONFIGURATION: i32 = 3;
    pub const KEEP_ALIVE: i32 = 4;
    pub const PONG: i32 = 5;
    pub const RESOURCE_PACK: i32 = 6;
    pub const SELECT_KNOWN_PACKS: i32 = 7;
    pub const CUSTOM_CLICK_ACTION: i32 = 8;
    pub const ACCEPT_CODE_OF_CONDUCT: i32 = 9;
}

/// Translate C->S Configuration packets (`777 -> 767`).
pub fn translate_c2s(
    packet_id: i32,
    payload: &[u8],
    sunrise_payloads: &mut SunrisePayloadState,
    menu_extra_revision: &mut u8,
) -> WireResult<TranslationActions> {
    match packet_id {
        c2s::CLIENT_INFORMATION => {
            let translated = translate_client_information_777_to_767(payload)?;
            Ok(TranslationActions::forward_one(
                c2s::CLIENT_INFORMATION,
                translated,
            ))
        }
        c2s::CUSTOM_PAYLOAD => {
            let mut r = Reader::new(payload);
            let channel = r.string(32767)?;
            if channel == SUNRISE_PAYLOADS_CHANNEL {
                return Ok(handle_c2s_sunrise_payloads(r.rest(), sunrise_payloads));
            }
            if channel == SUNRISE_MENU_EXTRA_CHANNEL {
                let data = r.rest();
                if data.len() == 2
                    && data[0] == SUNRISE_MENU_EXTRA_ANSWER
                    && (1..=SUNRISE_MENU_EXTRA_REVISION).contains(&data[1])
                {
                    *menu_extra_revision = data[1];
                }
                return Ok(TranslationActions::drop_packet());
            }
            Ok(TranslationActions::forward_one(packet_id, payload.to_vec()))
        }
        c2s::FINISH_CONFIGURATION => Ok(TranslationActions {
            forward: vec![(c2s::FINISH_CONFIGURATION, Vec::new())],
            next_state: Some(ProtocolState::Play),
            ..TranslationActions::default()
        }),
        c2s::SELECT_KNOWN_PACKS => {
            // Send an empty known-packs list so NeoForge 1.21.1 sends full registry data cleanly.
            let mut w = Writer::new();
            w.varint(0);
            Ok(TranslationActions::forward_one(
                c2s::SELECT_KNOWN_PACKS,
                w.data,
            ))
        }
        c2s::CUSTOM_CLICK_ACTION | c2s::ACCEPT_CODE_OF_CONDUCT => {
            Ok(TranslationActions::drop_packet())
        }
        _ => Ok(TranslationActions::forward_one(packet_id, payload.to_vec())),
    }
}

fn encode_s2c_custom_payload(channel: &str, body: &[u8]) -> (i32, Vec<u8>) {
    let mut w = Writer::with_capacity(channel.len() + body.len() + 5);
    w.string(channel);
    w.bytes(body);
    (s2c_777::CUSTOM_PAYLOAD, w.data)
}

/// Encode a server-initiated `sunrise:payloads` `Control::Query` (`[0x00, 0x01]`) packet
/// (`s2c_777::CUSTOM_PAYLOAD`) to prompt Sunrise 26.3 to send its local `Control::Offer`.
pub fn encode_sunrise_payloads_query() -> (i32, Vec<u8>) {
    encode_s2c_custom_payload(
        SUNRISE_PAYLOADS_CHANNEL,
        &[SUNRISE_CONTROL_QUERY, SUNRISE_RAW_PROTOCOL],
    )
}

/// Encode a server-initiated `sunrise:menu_extra` revision query (`[0x00, 0x03]`).
pub fn encode_menu_extra_query() -> (i32, Vec<u8>) {
    encode_s2c_custom_payload(
        SUNRISE_MENU_EXTRA_CHANNEL,
        &[SUNRISE_MENU_EXTRA_QUERY, SUNRISE_MENU_EXTRA_REVISION],
    )
}

/// Translate `RESOURCE_PACK_PUSH` (`767 -> 777`, shared layout between Configuration and Play),
/// rewriting the optional `prompt` text component for Sunrise `TrustedComponent` validation.
pub fn translate_resource_pack_push_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len() + 16);
    w.uuid(r.uuid()?);
    w.string(&r.string(32767)?); // url
    w.string(&r.string(40)?); // sha1 hash
    w.bool(r.bool()?); // required
    crate::translate::text::translate_optional_text_component_767_to_777(&mut r, &mut w)?;
    Ok(w.data)
}

/// Translate `SERVER_LINKS` (`767 -> 777`, shared layout between Configuration and Play),
/// rewriting custom link label text components for Sunrise `TrustedComponent` validation.
pub fn translate_server_links_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let count = r.count(r.remaining())?;
    let mut w = Writer::with_capacity(payload.len() + 16);
    w.varint(count as i32);
    for _ in 0..count {
        let is_known = r.bool()?;
        w.bool(is_known);
        if is_known {
            w.varint(r.varint()?);
        } else {
            crate::translate::text::translate_text_component_767_to_777(&mut r, &mut w)?;
        }
        w.string(&r.string(32767)?); // url
    }
    Ok(w.data)
}

fn handle_c2s_sunrise_payloads(
    data: &[u8],
    state: &mut SunrisePayloadState,
) -> TranslationActions {
    if data == [SUNRISE_CONTROL_QUERY, SUNRISE_RAW_PROTOCOL] {
        if matches!(state, SunrisePayloadState::Idle) {
            *state = SunrisePayloadState::AwaitingOffer {
                pending_finish: None,
            };
        }
        return TranslationActions {
            reply_to_sender: vec![encode_s2c_custom_payload(SUNRISE_PAYLOADS_CHANNEL, data)],
            ..TranslationActions::default()
        };
    }

    if data.len() >= 2 && data[0] == SUNRISE_CONTROL_OFFER && data[1] == SUNRISE_RAW_PROTOCOL {
        let pending_finish = match std::mem::replace(state, SunrisePayloadState::Completed) {
            SunrisePayloadState::AwaitingOffer { pending_finish } => pending_finish,
            SunrisePayloadState::Idle | SunrisePayloadState::Completed => None,
        };
        let mut replies = vec![encode_s2c_custom_payload(SUNRISE_PAYLOADS_CHANNEL, data)];
        if let Some(fin_payload) = pending_finish {
            replies.push((s2c_777::FINISH_CONFIGURATION, fin_payload));
        }
        return TranslationActions {
            reply_to_sender: replies,
            ..TranslationActions::default()
        };
    }

    TranslationActions::drop_packet()
}

/// Strip the trailing `particle_status: VarInt` field present in Sunrise 777 `ClientInformation`
/// but absent in MC 1.21.1 (767).
pub fn translate_client_information_777_to_767(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let language = r.string(16)?;
    let view_distance = r.i8()?;
    let chat_visibility = r.varint()?;
    let chat_colors = r.bool()?;
    let model_customisation = r.u8()?;
    let main_hand = r.varint()?;
    let text_filtering = r.bool()?;
    let allows_listing = r.bool()?;
    // Ignore optional trailing `particle_status: VarInt` from 777.

    let mut w = Writer::with_capacity(payload.len());
    w.string(&language);
    w.i8(view_distance);
    w.varint(chat_visibility);
    w.bool(chat_colors);
    w.u8(model_customisation);
    w.varint(main_hand);
    w.bool(text_filtering);
    w.bool(allows_listing);
    Ok(w.data)
}

/// Translate S->C Configuration packets (`767 -> 777`), driving NeoForge 21.1.248 negotiation
/// and dispatching custom payloads through [`BridgeRegistry`].
pub fn translate_s2c(
    packet_id: i32,
    payload: &[u8],
    session: &SessionInfo,
    registry: &BridgeRegistry,
    negotiator: &mut NeoForgeNegotiator,
    remap: &mut RemapTable,
    sunrise_payloads: &mut SunrisePayloadState,
) -> WireResult<TranslationActions> {
    match packet_id {
        s2c_767::COOKIE_REQUEST => Ok(TranslationActions::forward_one(
            s2c_777::COOKIE_REQUEST,
            payload.to_vec(),
        )),
        s2c_767::CUSTOM_PAYLOAD => {
            let mut r = Reader::new(payload);
            let channel = r.string(32767)?;
            let data = r.rest();
            match negotiator.handle_config_payload(&channel, data, session, registry, remap)? {
                PayloadOutcome::ForwardToClient => Ok(TranslationActions::forward_one(
                    s2c_777::CUSTOM_PAYLOAD,
                    payload.to_vec(),
                )),
                PayloadOutcome::Handled { replies } => {
                    let reply_packets = encode_c2s_payload_replies(replies);
                    Ok(TranslationActions {
                        reply_to_sender: reply_packets,
                        ..TranslationActions::default()
                    })
                }
                PayloadOutcome::ReassembledPacket(raw) => {
                    let mut inner = Reader::new(&raw);
                    let inner_id = inner.varint()?;
                    translate_s2c(
                        inner_id,
                        inner.rest(),
                        session,
                        registry,
                        negotiator,
                        remap,
                        sunrise_payloads,
                    )
                }
                PayloadOutcome::Disconnect {
                    reason,
                    probed_channels,
                } => {
                    let mut w = Writer::new();
                    write_nbt_text(&mut w, &reason);
                    Ok(TranslationActions {
                        forward: vec![(s2c_777::DISCONNECT, w.data)],
                        disconnect_reason: Some(reason),
                        probed_channels,
                        ..TranslationActions::default()
                    })
                }
            }
        }
        s2c_767::DISCONNECT => {
            let reason = {
                let mut r = Reader::new(payload);
                read_nbt_value(&mut r)
                    .map(|v| v.to_plain_text())
                    .unwrap_or_else(|_| "Disconnected during configuration".to_owned())
            };
            let probed_channels = if !negotiator.is_negotiation_accepted() {
                let ctx = ChannelProbeContext::new(
                    &session.server_address,
                    &reason,
                    negotiator.offered_channels().to_vec(),
                );
                registry.probe_channels(&ctx)
            } else {
                Vec::new()
            };
            let translated = crate::translate::text::translate_text_component_bytes(payload)
                .unwrap_or_else(|_| payload.to_vec());
            Ok(TranslationActions {
                forward: vec![(s2c_777::DISCONNECT, translated)],
                disconnect_reason: Some(reason),
                probed_channels,
                ..TranslationActions::default()
            })
        }
        s2c_767::FINISH_CONFIGURATION => {
            if let SunrisePayloadState::AwaitingOffer { pending_finish } = sunrise_payloads {
                *pending_finish = Some(payload.to_vec());
                return Ok(TranslationActions::drop_packet());
            }
            Ok(TranslationActions::forward_one(
                s2c_777::FINISH_CONFIGURATION,
                payload.to_vec(),
            ))
        }
        s2c_767::KEEP_ALIVE => Ok(TranslationActions::forward_one(
            s2c_777::KEEP_ALIVE,
            payload.to_vec(),
        )),
        s2c_767::PING => Ok(TranslationActions::forward_one(
            s2c_777::PING,
            payload.to_vec(),
        )),
        s2c_767::RESET_CHAT => Ok(TranslationActions::forward_one(
            s2c_777::RESET_CHAT,
            payload.to_vec(),
        )),
        s2c_767::REGISTRY_DATA => {
            let biome_global_bits = parse_biome_global_bits(payload);
            let dimension_types = parse_dimension_types(payload);
            if let Some((reg_id, entries)) = parse_synced_registry_entries(payload) {
                remap.record_synced_registry(&reg_id, entries);
            }
            let translated = translate_registry_data_767_to_777(payload)?;
            Ok(TranslationActions {
                forward: vec![(s2c_777::REGISTRY_DATA, translated)],
                biome_global_bits,
                dimension_types,
                ..TranslationActions::default()
            })
        }
        s2c_767::RESOURCE_PACK_POP => Ok(TranslationActions::forward_one(
            s2c_777::RESOURCE_PACK_POP,
            payload.to_vec(),
        )),
        s2c_767::RESOURCE_PACK_PUSH => {
            let translated = translate_resource_pack_push_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                s2c_777::RESOURCE_PACK_PUSH,
                translated,
            ))
        }
        s2c_767::STORE_COOKIE => Ok(TranslationActions::forward_one(
            s2c_777::STORE_COOKIE,
            payload.to_vec(),
        )),
        s2c_767::TRANSFER => Ok(TranslationActions::forward_one(
            s2c_777::TRANSFER,
            payload.to_vec(),
        )),
        s2c_767::UPDATE_ENABLED_FEATURES => Ok(TranslationActions::forward_one(
            s2c_777::UPDATE_ENABLED_FEATURES,
            payload.to_vec(),
        )),
        s2c_767::UPDATE_TAGS => {
            let translated =
                crate::translate::tags::translate_update_tags_767_to_777(payload, remap, registry)?;
            Ok(TranslationActions::forward_one(
                s2c_777::UPDATE_TAGS,
                translated,
            ))
        }
        s2c_767::SELECT_KNOWN_PACKS => Ok(TranslationActions::forward_one(
            s2c_777::SELECT_KNOWN_PACKS,
            payload.to_vec(),
        )),
        s2c_767::CUSTOM_REPORT_DETAILS => Ok(TranslationActions::forward_one(
            s2c_777::CUSTOM_REPORT_DETAILS,
            payload.to_vec(),
        )),
        s2c_767::SERVER_LINKS => {
            let translated = translate_server_links_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                s2c_777::SERVER_LINKS,
                translated,
            ))
        }
        _ => Ok(TranslationActions::drop_packet()),
    }
}

/// Derive Minecraft's direct biome palette bit width (`ceil(log2(entry_count))`, minimum 1)
/// from a `minecraft:worldgen/biome` `RegistryData` payload.
fn parse_synced_registry_entries(payload: &[u8]) -> Option<(String, Vec<String>)> {
    let mut r = Reader::new(payload);
    let registry_id = r.string(32767).ok()?;
    let normalized = registry_id.strip_prefix("minecraft:").unwrap_or(&registry_id);
    if !matches!(
        normalized,
        "painting_variant" | "wolf_variant" | "cat_variant" | "frog_variant" | "enchantment"
    ) {
        return None;
    }
    let entry_count = r.count(65536).ok()?;
    let mut entries = Vec::with_capacity(entry_count.min(256));
    for _ in 0..entry_count {
        let entry_id = r.string(32767).ok()?;
        let has_data = r.bool().ok()?;
        if has_data {
            let _ = read_nbt_value(&mut r).ok()?;
        }
        entries.push(entry_id);
    }
    Some((registry_id, entries))
}

fn parse_biome_global_bits(payload: &[u8]) -> Option<u8> {
    let mut r = Reader::new(payload);
    let registry_id = r.string(256).ok()?;
    let normalized = registry_id.strip_prefix("minecraft:").unwrap_or(&registry_id);
    if normalized != "worldgen/biome" {
        return None;
    }
    let entry_count = r.count(65536).ok()?;
    Some(ceil_log2(entry_count))
}

/// Parse `minecraft:dimension_type` entries into `(entry_id, DimensionInfo)` ordered by ordinal.
fn parse_dimension_types(payload: &[u8]) -> Option<Vec<(String, DimensionInfo)>> {
    let mut r = Reader::new(payload);
    let registry_id = r.string(32767).ok()?;
    let normalized = registry_id.strip_prefix("minecraft:").unwrap_or(&registry_id);
    if normalized != "dimension_type" {
        return None;
    }
    let entry_count = r.count(65536).ok()?;
    let mut out = Vec::with_capacity(entry_count);
    for _ in 0..entry_count {
        let entry_id = r.string(32767).ok()?;
        let has_data = r.bool().ok()?;
        let mut min_y = match entry_id.as_str() {
            "minecraft:the_nether" | "minecraft:the_end" => 0,
            _ => -64,
        };
        let mut height = match entry_id.as_str() {
            "minecraft:the_nether" | "minecraft:the_end" => 256,
            _ => 384,
        };
        let mut explicit_sea_level: Option<i32> = None;
        let mut has_ceiling = false;

        if has_data {
            let NbtValue::Compound(map) = read_nbt_value(&mut r).ok()? else {
                return None;
            };
            if let Some(v) = nbt_as_i32(map.get("min_y")) {
                min_y = v;
            }
            if let Some(v) = nbt_as_i32(map.get("height")) {
                height = v;
            }
            if let Some(v) = nbt_as_i32(map.get("sea_level")) {
                explicit_sea_level = Some(v);
            }
            if nbt_as_i32(map.get("has_ceiling")) == Some(1) {
                has_ceiling = true;
            }
        }

        let raw_sea_level = if let Some(sl) = explicit_sea_level {
            sl
        } else if entry_id == "minecraft:the_nether" || has_ceiling {
            32
        } else if entry_id == "minecraft:the_end" {
            0
        } else {
            63
        };
        let max_y = min_y.saturating_add(height);
        let sea_level = raw_sea_level.clamp(min_y, max_y);
        out.push((
            entry_id,
            DimensionInfo {
                min_y,
                height,
                sea_level,
            },
        ));
    }
    Some(out)
}

fn nbt_as_i32(val: Option<&NbtValue>) -> Option<i32> {
    match val? {
        NbtValue::Int(v) => Some(*v),
        NbtValue::Short(v) => Some(i32::from(*v)),
        NbtValue::Byte(v) => Some(i32::from(*v)),
        NbtValue::Long(v) => i32::try_from(*v).ok(),
        _ => None,
    }
}

fn ceil_log2(count: usize) -> u8 {
    if count <= 1 {
        1
    } else {
        (usize::BITS - (count - 1).leading_zeros()) as u8
    }
}

fn encode_c2s_payload_replies(replies: Vec<(String, Vec<u8>)>) -> Vec<(i32, Vec<u8>)> {
    replies
        .into_iter()
        .map(|(reply_channel, reply_body)| {
            let mut w = Writer::with_capacity(reply_channel.len() + reply_body.len() + 5);
            w.string(&reply_channel);
            w.bytes(&reply_body);
            (c2s::CUSTOM_PAYLOAD, w.data)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{ChannelFlow, ChannelSpec, PayloadAction};
    use crate::wire::{write_nbt_value, NbtValue};
    use std::collections::BTreeMap;
    use std::sync::Arc;

    #[test]
    fn remaps_select_known_packs_and_update_tags_ids_767_to_777() {
        let session = SessionInfo::new("127.0.0.1:25565", "Capy", [0u8; 16]);
        let reg = BridgeRegistry::new();
        let mut neg = NeoForgeNegotiator::new();
        let mut remap = RemapTable::new();
        let mut sunrise_payloads = SunrisePayloadState::Idle;

        let kp = translate_s2c(
            s2c_767::SELECT_KNOWN_PACKS,
            &[0],
            &session,
            &reg,
            &mut neg,
            &mut remap,
            &mut sunrise_payloads,
        )
        .unwrap();
        assert_eq!(kp.forward, vec![(s2c_777::SELECT_KNOWN_PACKS, vec![0])]);

        let tags = translate_s2c(
            s2c_767::UPDATE_TAGS,
            &[0],
            &session,
            &reg,
            &mut neg,
            &mut remap,
            &mut sunrise_payloads,
        )
        .unwrap();
        assert_eq!(tags.forward, vec![(s2c_777::UPDATE_TAGS, vec![0])]);
    }

    #[test]
    fn dispatches_custom_config_payload_and_returns_c2s_payload_reply() {
        let mut reg = BridgeRegistry::new();
        reg.register_config_channel(
            ChannelSpec::new("nf_serverpassword:ask", "1", ChannelFlow::Bidirectional, false),
            Arc::new(|_session, data, reply| {
                assert_eq!(data, b"prompt");
                reply.send("nf_serverpassword:answer", b"secret");
                PayloadAction::Handled
            }),
        );

        let mut payload = Writer::new();
        payload.string("nf_serverpassword:ask");
        payload.bytes(b"prompt");

        let session = SessionInfo::new("127.0.0.1:25565", "Capy", [0u8; 16]);
        let mut neg = NeoForgeNegotiator::new();
        let mut remap = RemapTable::new();
        let mut sunrise_payloads = SunrisePayloadState::Idle;
        let actions = translate_s2c(
            s2c_767::CUSTOM_PAYLOAD,
            &payload.data,
            &session,
            &reg,
            &mut neg,
            &mut remap,
            &mut sunrise_payloads,
        )
        .unwrap();

        assert!(actions.forward.is_empty());
        assert_eq!(actions.reply_to_sender.len(), 1);
        assert_eq!(actions.reply_to_sender[0].0, c2s::CUSTOM_PAYLOAD);
        let mut r = Reader::new(&actions.reply_to_sender[0].1);
        assert_eq!(r.string(256).unwrap(), "nf_serverpassword:answer");
        assert_eq!(r.rest(), b"secret");
    }

    #[test]
    fn strips_particle_status_from_777_client_information() {
        let mut w = Writer::new();
        w.string("en_us");
        w.i8(12);
        w.varint(0);
        w.bool(true);
        w.u8(0x7F);
        w.varint(1);
        w.bool(false);
        w.bool(true);
        w.varint(2); // 777-only particle_status

        let mut sunrise_payloads = SunrisePayloadState::Idle;
        let actions = translate_c2s(c2s::CLIENT_INFORMATION, &w.data, &mut sunrise_payloads, &mut 0u8).unwrap();
        let mut r = Reader::new(&actions.forward[0].1);
        assert_eq!(r.string(16).unwrap(), "en_us");
        assert_eq!(r.i8().unwrap(), 12);
        assert_eq!(r.varint().unwrap(), 0);
        assert!(r.bool().unwrap());
        assert_eq!(r.u8().unwrap(), 0x7F);
        assert_eq!(r.varint().unwrap(), 1);
        assert!(!r.bool().unwrap());
        assert!(r.bool().unwrap());
        assert_eq!(r.remaining(), 0);
    }

    fn make_custom_payload(channel: &str, body: &[u8]) -> Vec<u8> {
        let mut w = Writer::new();
        w.string(channel);
        w.bytes(body);
        w.data
    }

    fn make_sunrise_offer_body() -> Vec<u8> {
        // Control::Offer (tag=1, RAW_PROTOCOL=1) with 1 required Play ToClient entry.
        let mut w = Writer::new();
        w.u8(SUNRISE_CONTROL_OFFER);
        w.u8(SUNRISE_RAW_PROTOCOL);
        w.varint(1);
        w.u8(1); // Phase::Play
        w.string("geckolib:block_entity_anim_trigger");
        w.u8(0); // Flow::ToClient
        w.string("1+payload-schema.64ddc052391554bd");
        w.bool(false); // optional = false
        w.data
    }

    #[test]
    fn mirrors_sunrise_payloads_query_and_offer_and_holds_finish_configuration() {
        let session = SessionInfo::new("127.0.0.1:25565", "Capy", [0u8; 16]);
        let reg = BridgeRegistry::new();
        let mut neg = NeoForgeNegotiator::new();
        let mut remap = RemapTable::new();
        let mut state = SunrisePayloadState::Idle;
        let mut menu_rev = 0u8;

        // 1. Client sends Control::Query ([0x00, 0x01]) on sunrise:payloads.
        let query_pkt = make_custom_payload(SUNRISE_PAYLOADS_CHANNEL, &[0x00, 0x01]);
        let q_actions = translate_c2s(c2s::CUSTOM_PAYLOAD, &query_pkt, &mut state, &mut menu_rev).unwrap();
        assert!(q_actions.forward.is_empty(), "must not forward sunrise:payloads to NeoForge");
        assert_eq!(q_actions.reply_to_sender.len(), 1);
        assert_eq!(q_actions.reply_to_sender[0].0, s2c_777::CUSTOM_PAYLOAD);
        let mut qr = Reader::new(&q_actions.reply_to_sender[0].1);
        assert_eq!(qr.string(256).unwrap(), SUNRISE_PAYLOADS_CHANNEL);
        assert_eq!(qr.rest(), &[0x00, 0x01]);
        assert!(matches!(state, SunrisePayloadState::AwaitingOffer { pending_finish: None }));

        // 2. Upstream NeoForge server sends FinishConfiguration while client Offer is in flight.
        let held = translate_s2c(
            s2c_767::FINISH_CONFIGURATION,
            &[],
            &session,
            &reg,
            &mut neg,
            &mut remap,
            &mut state,
        )
        .unwrap();
        assert!(held.forward.is_empty(), "FinishConfiguration must be held until Offer is echoed");
        assert_eq!(
            state,
            SunrisePayloadState::AwaitingOffer {
                pending_finish: Some(Vec::new()),
            }
        );

        // 3. Client sends Control::Offer(local_manifest); proxy echoes exact bytes then releases FinishConfiguration.
        let offer_body = make_sunrise_offer_body();
        let offer_pkt = make_custom_payload(SUNRISE_PAYLOADS_CHANNEL, &offer_body);
        let o_actions = translate_c2s(c2s::CUSTOM_PAYLOAD, &offer_pkt, &mut state, &mut menu_rev).unwrap();
        assert!(o_actions.forward.is_empty());
        assert_eq!(state, SunrisePayloadState::Completed);
        assert_eq!(o_actions.reply_to_sender.len(), 2);

        // First packet to client: echoed Offer on sunrise:payloads.
        assert_eq!(o_actions.reply_to_sender[0].0, s2c_777::CUSTOM_PAYLOAD);
        let mut or = Reader::new(&o_actions.reply_to_sender[0].1);
        assert_eq!(or.string(256).unwrap(), SUNRISE_PAYLOADS_CHANNEL);
        assert_eq!(or.rest(), offer_body.as_slice());

        // Second packet to client: released FinishConfiguration.
        assert_eq!(o_actions.reply_to_sender[1], (s2c_777::FINISH_CONFIGURATION, Vec::new()));
    }

    #[test]
    fn finish_configuration_forwards_immediately_when_client_never_sent_query() {
        let session = SessionInfo::new("127.0.0.1:25565", "Capy", [0u8; 16]);
        let reg = BridgeRegistry::new();
        let mut neg = NeoForgeNegotiator::new();
        let mut remap = RemapTable::new();
        let mut state = SunrisePayloadState::Idle;

        let actions = translate_s2c(
            s2c_767::FINISH_CONFIGURATION,
            &[],
            &session,
            &reg,
            &mut neg,
            &mut remap,
            &mut state,
        )
        .unwrap();
        assert_eq!(actions.forward, vec![(s2c_777::FINISH_CONFIGURATION, Vec::new())]);
    }

    fn build_trim_material_registry_packet(
        entries: Vec<(&str, Option<NbtValue>)>,
    ) -> Vec<u8> {
        let mut w = Writer::new();
        w.string("minecraft:trim_material");
        w.varint(entries.len() as i32);
        for (id, nbt) in entries {
            w.string(id);
            match nbt {
                Some(val) => {
                    w.bool(true);
                    write_nbt_value(&mut w, &val);
                }
                None => w.bool(false),
            }
        }
        w.data
    }

    #[test]
    fn translates_vanilla_and_modded_trim_material_registry_entries() {
        let mut vanilla_nbt = BTreeMap::new();
        vanilla_nbt.insert("asset_name".to_owned(), NbtValue::String("amethyst".to_owned()));
        let mut vanilla_desc = BTreeMap::new();
        vanilla_desc.insert(
            "translate".to_owned(),
            NbtValue::String("trim_material.minecraft.amethyst".to_owned()),
        );
        vanilla_nbt.insert("description".to_owned(), NbtValue::Compound(vanilla_desc));
        vanilla_nbt.insert(
            "ingredient".to_owned(),
            NbtValue::String("minecraft:amethyst_shard".to_owned()),
        );

        let mut modded_unnamespaced = BTreeMap::new();
        modded_unnamespaced.insert("asset_name".to_owned(), NbtValue::String("ruby".to_owned()));
        modded_unnamespaced.insert(
            "description".to_owned(),
            NbtValue::String("Ruby Material".to_owned()),
        );

        let mut modded_namespaced_no_desc = BTreeMap::new();
        modded_namespaced_no_desc.insert(
            "asset_name".to_owned(),
            NbtValue::String("mymod:trim/jade".to_owned()),
        );

        let mut modded_missing_asset = BTreeMap::new();
        modded_missing_asset.insert(
            "ingredient".to_owned(),
            NbtValue::String("mymod:cobalt_ingot".to_owned()),
        );

        let raw = build_trim_material_registry_packet(vec![
            ("minecraft:amethyst", Some(NbtValue::Compound(vanilla_nbt))),
            ("mymod:ruby", Some(NbtValue::Compound(modded_unnamespaced))),
            ("mymod:jade", Some(NbtValue::Compound(modded_namespaced_no_desc))),
            ("mymod:cobalt", Some(NbtValue::Compound(modded_missing_asset))),
        ]);

        let session = SessionInfo::new("127.0.0.1:25565", "Capy", [0u8; 16]);
        let reg = BridgeRegistry::new();
        let mut neg = NeoForgeNegotiator::new();
        let mut remap = RemapTable::new();
        let mut sunrise_payloads = SunrisePayloadState::Idle;
        let actions = translate_s2c(
            s2c_767::REGISTRY_DATA,
            &raw,
            &session,
            &reg,
            &mut neg,
            &mut remap,
            &mut sunrise_payloads,
        )
        .unwrap();

        assert_eq!(actions.forward.len(), 1);
        assert_eq!(actions.forward[0].0, s2c_777::REGISTRY_DATA);

        let mut r = Reader::new(&actions.forward[0].1);
        assert_eq!(r.string(256).unwrap(), "minecraft:trim_material");
        assert_eq!(r.varint().unwrap(), 4);

        // 1. Vanilla minecraft:amethyst -> has_data = false (resolves from Sunrise built-in files)
        assert_eq!(r.string(256).unwrap(), "minecraft:amethyst");
        assert!(!r.bool().unwrap());

        // 2. Modded mymod:ruby -> palette_id populated from unnamespaced asset_name ("minecraft:ruby")
        assert_eq!(r.string(256).unwrap(), "mymod:ruby");
        assert!(r.bool().unwrap());
        let NbtValue::Compound(ruby_map) = read_nbt_value(&mut r).unwrap() else {
            panic!("expected compound for mymod:ruby");
        };
        assert_eq!(
            ruby_map.get("palette_id"),
            Some(&NbtValue::String("minecraft:ruby".to_owned()))
        );
        assert_eq!(
            ruby_map.get("description"),
            Some(&NbtValue::String("Ruby Material".to_owned()))
        );

        // 3. Modded mymod:jade -> preserves namespaced asset_name and fills missing description
        assert_eq!(r.string(256).unwrap(), "mymod:jade");
        assert!(r.bool().unwrap());
        let NbtValue::Compound(jade_map) = read_nbt_value(&mut r).unwrap() else {
            panic!("expected compound for mymod:jade");
        };
        assert_eq!(
            jade_map.get("palette_id"),
            Some(&NbtValue::String("mymod:trim/jade".to_owned()))
        );
        assert_eq!(
            jade_map.get("description"),
            Some(&NbtValue::String("mymod:jade".to_owned()))
        );

        // 4. Modded mymod:cobalt -> falls back to entry ID for both palette_id and description
        assert_eq!(r.string(256).unwrap(), "mymod:cobalt");
        assert!(r.bool().unwrap());
        let NbtValue::Compound(cobalt_map) = read_nbt_value(&mut r).unwrap() else {
            panic!("expected compound for mymod:cobalt");
        };
        assert_eq!(
            cobalt_map.get("palette_id"),
            Some(&NbtValue::String("mymod:cobalt".to_owned()))
        );
        assert_eq!(
            cobalt_map.get("description"),
            Some(&NbtValue::String("mymod:cobalt".to_owned()))
        );
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn leaves_non_trim_material_registry_data_untouched() {
        let mut w = Writer::new();
        w.string("minecraft:worldgen/biome");
        w.varint(1);
        w.string("minecraft:plains");
        w.bool(false);

        let out = translate_registry_data_767_to_777(&w.data).unwrap();
        assert_eq!(out, w.data);
    }

    #[test]
    fn derives_biome_global_bits_from_worldgen_biome_registry_data() {
        use crate::translate::{ConnectionTranslator, UpstreamTarget};

        let mut w = Writer::new();
        w.string("minecraft:worldgen/biome");
        w.varint(137); // 67 vanilla + 70 modded -> ceil(log2(137)) = 8
        for i in 0..137 {
            w.string(&format!("mod:biome_{i}"));
            w.bool(false);
        }

        let reg = BridgeRegistry::new();
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        ctx.set_state(ProtocolState::Configuration);
        assert_eq!(ctx.biome_global_bits, 6);

        let actions = ctx
            .translate_s2c(s2c_767::REGISTRY_DATA, &w.data, &reg)
            .unwrap();
        assert_eq!(actions.biome_global_bits, Some(8));
        assert_eq!(ctx.biome_global_bits, 8);

        assert_eq!(ceil_log2(1), 1);
        assert_eq!(ceil_log2(64), 6);
        assert_eq!(ceil_log2(65), 7);
        assert_eq!(ceil_log2(128), 7);
        assert_eq!(ceil_log2(129), 8);
    }

    #[test]
    fn parses_dimension_type_registry_data_and_computes_sea_level() {
        use crate::translate::{ConnectionTranslator, UpstreamTarget};

        let mut w = Writer::new();
        w.string("minecraft:dimension_type");
        w.varint(5);

        // 0: vanilla overworld
        w.string("minecraft:overworld");
        w.bool(true);
        let mut ow = BTreeMap::new();
        ow.insert("min_y".to_owned(), NbtValue::Int(-64));
        ow.insert("height".to_owned(), NbtValue::Int(384));
        ow.insert("has_ceiling".to_owned(), NbtValue::Byte(0));
        write_nbt_value(&mut w, &NbtValue::Compound(ow));

        // 1: nether
        w.string("minecraft:the_nether");
        w.bool(true);
        let mut nether = BTreeMap::new();
        nether.insert("min_y".to_owned(), NbtValue::Int(0));
        nether.insert("height".to_owned(), NbtValue::Int(256));
        nether.insert("has_ceiling".to_owned(), NbtValue::Byte(1));
        write_nbt_value(&mut w, &NbtValue::Compound(nether));

        // 2: end
        w.string("minecraft:the_end");
        w.bool(true);
        let mut end = BTreeMap::new();
        end.insert("min_y".to_owned(), NbtValue::Int(0));
        end.insert("height".to_owned(), NbtValue::Int(256));
        end.insert("has_ceiling".to_owned(), NbtValue::Byte(0));
        write_nbt_value(&mut w, &NbtValue::Compound(end));

        // 3: modded tall dimension with explicit sea_level (Short)
        w.string("mod:skylands");
        w.bool(true);
        let mut sky = BTreeMap::new();
        sky.insert("min_y".to_owned(), NbtValue::Int(-128));
        sky.insert("height".to_owned(), NbtValue::Int(512));
        sky.insert("sea_level".to_owned(), NbtValue::Short(120));
        write_nbt_value(&mut w, &NbtValue::Compound(sky));

        // 4: ceiling dimension clamped to min_y..min_y+height
        w.string("mod:shallow_cave");
        w.bool(true);
        let mut cave = BTreeMap::new();
        cave.insert("min_y".to_owned(), NbtValue::Int(64));
        cave.insert("height".to_owned(), NbtValue::Int(16));
        cave.insert("has_ceiling".to_owned(), NbtValue::Byte(1));
        write_nbt_value(&mut w, &NbtValue::Compound(cave));

        let reg = BridgeRegistry::new();
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        ctx.set_state(ProtocolState::Configuration);
        let actions = ctx
            .translate_s2c(s2c_767::REGISTRY_DATA, &w.data, &reg)
            .unwrap();
        let dims = actions.dimension_types.expect("expected parsed dimension_types");
        assert_eq!(dims.len(), 5);
        assert_eq!(ctx.dimension_types, dims);
        assert_eq!(
            dims[0],
            (
                "minecraft:overworld".to_owned(),
                DimensionInfo {
                    min_y: -64,
                    height: 384,
                    sea_level: 63,
                }
            )
        );
        assert_eq!(
            dims[1],
            (
                "minecraft:the_nether".to_owned(),
                DimensionInfo {
                    min_y: 0,
                    height: 256,
                    sea_level: 32,
                }
            )
        );
        assert_eq!(
            dims[2],
            (
                "minecraft:the_end".to_owned(),
                DimensionInfo {
                    min_y: 0,
                    height: 256,
                    sea_level: 0,
                }
            )
        );
        assert_eq!(
            dims[3],
            (
                "mod:skylands".to_owned(),
                DimensionInfo {
                    min_y: -128,
                    height: 512,
                    sea_level: 120,
                }
            )
        );
        assert_eq!(
            dims[4],
            (
                "mod:shallow_cave".to_owned(),
                DimensionInfo {
                    min_y: 64,
                    height: 16,
                    sea_level: 64,
                }
            )
        );
    }

    #[test]
    fn rewrites_legacy_text_in_config_resource_pack_push_and_server_links() {
        use crate::translate::{ConnectionTranslator, UpstreamTarget};
        let reg = BridgeRegistry::new();
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        ctx.set_state(ProtocolState::Configuration);

        let mut prompt = BTreeMap::new();
        prompt.insert("text".to_owned(), NbtValue::String("Pack".to_owned()));
        let mut click = BTreeMap::new();
        click.insert("action".to_owned(), NbtValue::String("open_url".to_owned()));
        click.insert("value".to_owned(), NbtValue::String("https://example.org".to_owned()));
        prompt.insert("clickEvent".to_owned(), NbtValue::Compound(click.clone()));

        let mut push = Writer::new();
        push.uuid(0x0102_0304_0506_0708_090A_0B0C_0D0E_0F10);
        push.string("https://example.org/pack.zip");
        push.string("abc");
        push.bool(true);
        push.bool(true);
        write_nbt_value(&mut push, &NbtValue::Compound(prompt));

        let push_act = ctx
            .translate_s2c(s2c_767::RESOURCE_PACK_PUSH, &push.data, &reg)
            .unwrap();
        assert_eq!(push_act.forward.len(), 1);
        assert_eq!(push_act.forward[0].0, s2c_777::RESOURCE_PACK_PUSH);
        let mut pr = Reader::new(&push_act.forward[0].1);
        let _ = pr.uuid().unwrap();
        assert_eq!(pr.string(256).unwrap(), "https://example.org/pack.zip");
        assert_eq!(pr.string(40).unwrap(), "abc");
        assert!(pr.bool().unwrap());
        assert!(pr.bool().unwrap());
        let NbtValue::Compound(pm) = read_nbt_value(&mut pr).unwrap() else {
            panic!("expected prompt compound");
        };
        assert!(!pm.contains_key("clickEvent"));
        assert!(pm.contains_key("click_event"));

        let mut label = BTreeMap::new();
        label.insert("text".to_owned(), NbtValue::String("Wiki".to_owned()));
        label.insert("clickEvent".to_owned(), NbtValue::Compound(click));
        let mut links = Writer::new();
        links.varint(2);
        links.bool(true); // builtin link
        links.varint(0);
        links.string("https://bugs.example.org");
        links.bool(false); // custom link
        write_nbt_value(&mut links, &NbtValue::Compound(label));
        links.string("https://wiki.example.org");

        let links_act = ctx
            .translate_s2c(s2c_767::SERVER_LINKS, &links.data, &reg)
            .unwrap();
        assert_eq!(links_act.forward.len(), 1);
        assert_eq!(links_act.forward[0].0, s2c_777::SERVER_LINKS);
        let mut lr = Reader::new(&links_act.forward[0].1);
        assert_eq!(lr.varint().unwrap(), 2);
        assert!(lr.bool().unwrap());
        assert_eq!(lr.varint().unwrap(), 0);
        assert_eq!(lr.string(256).unwrap(), "https://bugs.example.org");
        assert!(!lr.bool().unwrap());
        let NbtValue::Compound(lm) = read_nbt_value(&mut lr).unwrap() else {
            panic!("expected label compound");
        };
        assert!(!lm.contains_key("clickEvent"));
        assert!(lm.contains_key("click_event"));
        assert_eq!(lr.string(256).unwrap(), "https://wiki.example.org");
        assert_eq!(lr.remaining(), 0);
    }

    #[test]
    fn records_synced_registries_and_negotiates_menu_extra_revision() {
        use crate::translate::{ConnectionTranslator, UpstreamTarget};
        let reg = BridgeRegistry::new();
        let mut ctx = ConnectionTranslator::new(UpstreamTarget {
            host: "127.0.0.1".into(),
            port: 25565,
        });
        ctx.set_state(ProtocolState::Configuration);

        let mut synced = Writer::new();
        synced.string("minecraft:painting_variant");
        synced.varint(2);
        synced.string("minecraft:kebab");
        synced.bool(false);
        synced.string("mod:custom_art");
        synced.bool(false);
        let _ = ctx
            .translate_s2c(s2c_767::REGISTRY_DATA, &synced.data, &reg)
            .unwrap();
        assert_eq!(ctx.remap.remap_painting_variant_holder(2), Some(2));
        assert_eq!(ctx.remap.remap_painting_variant_holder(3), None);

        // Client answers sunrise:menu_extra with revision 2 -> stored and dropped.
        let mut ans = Writer::new();
        ans.string(SUNRISE_MENU_EXTRA_CHANNEL);
        ans.bytes(&[SUNRISE_MENU_EXTRA_ANSWER, 2]);
        let act = ctx
            .translate_c2s(c2s::CUSTOM_PAYLOAD, &ans.data, &reg)
            .unwrap();
        assert!(act.forward.is_empty());
        assert_eq!(ctx.menu_extra_revision, 2);
    }
}
