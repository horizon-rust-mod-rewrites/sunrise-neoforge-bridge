//! Configuration state (`767 <-> 777`) packet translation and NeoForge 21.1.248 negotiation.

use std::collections::BTreeMap;

use crate::api::{BridgeRegistry, ChannelProbeContext, SessionInfo};
use crate::neoforge::{NeoForgeNegotiator, PayloadOutcome};
use crate::remap::RemapTable;
use crate::translate::{ProtocolState, TranslationActions};
use crate::wire::{read_nbt_value, write_nbt_text, write_nbt_value, NbtValue, Reader, WireResult, Writer};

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
pub fn translate_c2s(packet_id: i32, payload: &[u8]) -> WireResult<TranslationActions> {
    match packet_id {
        c2s::CLIENT_INFORMATION => {
            let translated = translate_client_information_777_to_767(payload)?;
            Ok(TranslationActions::forward_one(
                c2s::CLIENT_INFORMATION,
                translated,
            ))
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
            Ok(TranslationActions {
                forward: vec![(s2c_777::DISCONNECT, payload.to_vec())],
                disconnect_reason: Some(reason),
                probed_channels,
                ..TranslationActions::default()
            })
        }
        s2c_767::FINISH_CONFIGURATION => Ok(TranslationActions::forward_one(
            s2c_777::FINISH_CONFIGURATION,
            payload.to_vec(),
        )),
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
            let translated = translate_registry_data_767_to_777(payload)?;
            Ok(TranslationActions::forward_one(
                s2c_777::REGISTRY_DATA,
                translated,
            ))
        }
        s2c_767::RESOURCE_PACK_POP => Ok(TranslationActions::forward_one(
            s2c_777::RESOURCE_PACK_POP,
            payload.to_vec(),
        )),
        s2c_767::RESOURCE_PACK_PUSH => Ok(TranslationActions::forward_one(
            s2c_777::RESOURCE_PACK_PUSH,
            payload.to_vec(),
        )),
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
        s2c_767::UPDATE_TAGS => Ok(TranslationActions::forward_one(
            s2c_777::UPDATE_TAGS,
            payload.to_vec(),
        )),
        s2c_767::SELECT_KNOWN_PACKS => Ok(TranslationActions::forward_one(
            s2c_777::SELECT_KNOWN_PACKS,
            payload.to_vec(),
        )),
        s2c_767::CUSTOM_REPORT_DETAILS => Ok(TranslationActions::forward_one(
            s2c_777::CUSTOM_REPORT_DETAILS,
            payload.to_vec(),
        )),
        s2c_767::SERVER_LINKS => Ok(TranslationActions::forward_one(
            s2c_777::SERVER_LINKS,
            payload.to_vec(),
        )),
        _ => Ok(TranslationActions::drop_packet()),
    }
}

/// Translate `s2c_767::REGISTRY_DATA` payloads whose schema changed in Sunrise 26.3 (777).
///
/// Specifically rewrites `minecraft:trim_material` entries, which use `asset_name` in 1.21.1
/// but require a namespaced `palette_id` identifier and `description` text component in 26.3.
pub fn translate_registry_data_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let registry_id = r.string(32767)?;
    if registry_id != "minecraft:trim_material" {
        return Ok(payload.to_vec());
    }

    let count = r.count(65536)?;
    let mut w = Writer::with_capacity(payload.len() + count * 24);
    w.string(&registry_id);
    w.varint(count as i32);

    for _ in 0..count {
        let entry_id = r.string(32767)?;
        let has_data = r.bool()?;
        w.string(&entry_id);
        if !has_data {
            w.bool(false);
            continue;
        }

        let nbt = read_nbt_value(&mut r)?;
        let mut map = match nbt {
            NbtValue::Compound(map) => map,
            _ => BTreeMap::new(),
        };

        let has_valid_palette_id = matches!(
            map.get("palette_id"),
            Some(NbtValue::String(s)) if is_valid_namespaced_identifier(s)
        );

        // For vanilla `minecraft:*` entries without an explicit `palette_id`, emit
        // `has_data = false` so Sunrise resolves them from its built-in trim_material files
        // (matching the exact 26.3 `minecraft:trim/<material>` palette paths).
        if !has_valid_palette_id && is_vanilla_identifier(&entry_id) {
            w.bool(false);
            continue;
        }

        if !has_valid_palette_id {
            let palette_id = map
                .get("asset_name")
                .and_then(|v| match v {
                    NbtValue::String(s) => qualify_identifier(s),
                    _ => None,
                })
                .or_else(|| qualify_identifier(&entry_id))
                .unwrap_or_else(|| "minecraft:missing".to_owned());
            map.insert("palette_id".to_owned(), NbtValue::String(palette_id));
        }

        let has_valid_description = matches!(
            map.get("description"),
            Some(NbtValue::String(_) | NbtValue::Compound(_) | NbtValue::List(_))
        );
        if !has_valid_description {
            map.insert("description".to_owned(), NbtValue::String(entry_id));
        }

        w.bool(true);
        write_nbt_value(&mut w, &NbtValue::Compound(map));
    }

    Ok(w.data)
}

fn is_vanilla_identifier(id: &str) -> bool {
    id.starts_with("minecraft:") || !id.contains(':')
}

fn is_valid_namespace(ns: &str) -> bool {
    !ns.is_empty()
        && ns
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'.'))
}

fn is_valid_path(path: &str) -> bool {
    !path.is_empty()
        && path
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'.' | b'/'))
}

fn is_valid_namespaced_identifier(s: &str) -> bool {
    match s.split_once(':') {
        Some((ns, path)) => is_valid_namespace(ns) && is_valid_path(path),
        None => false,
    }
}

fn qualify_identifier(raw: &str) -> Option<String> {
    if let Some((ns, path)) = raw.split_once(':') {
        if is_valid_namespace(ns) && is_valid_path(path) {
            Some(format!("{ns}:{path}"))
        } else {
            None
        }
    } else if is_valid_path(raw) {
        Some(format!("minecraft:{raw}"))
    } else {
        None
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
    use std::sync::Arc;

    #[test]
    fn remaps_select_known_packs_and_update_tags_ids_767_to_777() {
        let session = SessionInfo::new("127.0.0.1:25565", "Capy", [0u8; 16]);
        let reg = BridgeRegistry::new();
        let mut neg = NeoForgeNegotiator::new();
        let mut remap = RemapTable::new();

        let kp = translate_s2c(
            s2c_767::SELECT_KNOWN_PACKS,
            &[0],
            &session,
            &reg,
            &mut neg,
            &mut remap,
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
        let actions = translate_s2c(
            s2c_767::CUSTOM_PAYLOAD,
            &payload.data,
            &session,
            &reg,
            &mut neg,
            &mut remap,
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

        let actions = translate_c2s(c2s::CLIENT_INFORMATION, &w.data).unwrap();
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
        let actions = translate_s2c(
            s2c_767::REGISTRY_DATA,
            &raw,
            &session,
            &reg,
            &mut neg,
            &mut remap,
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
}
