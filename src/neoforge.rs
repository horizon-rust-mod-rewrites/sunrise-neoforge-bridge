//! NeoForge 21.1.248 (MC 1.21.1 / protocol 767) Configuration & Play custom-payload
//! negotiation, `neoforge:split` packet reassembly, registry snapshot extraction, and
//! extension-API payload dispatch.
//!
//! No force-join probing or checkerboard placeholders are hardcoded here; extra channels
//! are supplied exclusively via [`crate::api::register_config_channel`],
//! [`crate::api::register_play_channel`], and optional
//! [`crate::api::register_channel_probe_provider`] hooks.

use crate::api::{
    BridgeRegistry, ChannelFlow, ChannelProbeContext, ChannelSpec, PayloadAction, PayloadReply,
    SessionInfo,
};
use crate::remap::RemapTable;
use crate::wire::{read_nbt_value, Reader, WireError, WireResult, Writer};

pub const CHANNEL_COMMON_VERSION: &str = "c:version";
pub const CHANNEL_COMMON_REGISTER: &str = "c:register";
pub const CHANNEL_MC_REGISTER: &str = "minecraft:register";
pub const CHANNEL_MC_UNREGISTER: &str = "minecraft:unregister";
pub const CHANNEL_MC_BRAND: &str = "minecraft:brand";

pub const CHANNEL_NEOFORGE_REGISTER: &str = "neoforge:register";
pub const CHANNEL_NEOFORGE_NETWORK: &str = "neoforge:network";
pub const CHANNEL_NEOFORGE_SETUP_FAILED: &str = "neoforge:modded_network_setup_failed";
pub const CHANNEL_NEOFORGE_CONFIG_FILE: &str = "neoforge:config_file";
pub const CHANNEL_NEOFORGE_REGISTRY_START: &str = "neoforge:frozen_registry_sync_start";
pub const CHANNEL_NEOFORGE_REGISTRY_SNAPSHOT: &str = "neoforge:frozen_registry";
pub const CHANNEL_NEOFORGE_REGISTRY_COMPLETED: &str = "neoforge:frozen_registry_sync_completed";
pub const CHANNEL_NEOFORGE_KNOWN_DATA_MAPS: &str = "neoforge:known_registry_data_maps";
pub const CHANNEL_NEOFORGE_KNOWN_DATA_MAPS_REPLY: &str = "neoforge:known_registry_data_maps_reply";
pub const CHANNEL_NEOFORGE_DATA_MAP_SYNC: &str = "neoforge:registry_data_map_sync";
pub const CHANNEL_NEOFORGE_EXTENSIBLE_ENUM_DATA: &str = "neoforge:extensible_enum_data";
pub const CHANNEL_NEOFORGE_EXTENSIBLE_ENUM_ACK: &str = "neoforge:extensible_enum_ack";
pub const CHANNEL_NEOFORGE_FEATURE_FLAGS: &str = "neoforge:feature_flags";
pub const CHANNEL_NEOFORGE_FEATURE_FLAGS_ACK: &str = "neoforge:feature_flags_ack";
pub const CHANNEL_NEOFORGE_SPLIT: &str = "neoforge:split";

/// NeoForge `ConnectionProtocol` wire ordinals (MC 1.21.1).
pub const PROTOCOL_ORDINAL_PLAY: i32 = 1;
pub const PROTOCOL_ORDINAL_CONFIGURATION: i32 = 4;

/// Core NeoForge 21.1.248 configuration channels (marked `optional = true` so servers
/// that omit any subset drop them cleanly).
const CORE_CONFIG_CHANNELS: &[(&str, &str, ChannelFlow, bool)] = &[
    (CHANNEL_NEOFORGE_CONFIG_FILE, "1", ChannelFlow::Clientbound, true),
    (CHANNEL_NEOFORGE_REGISTRY_START, "1", ChannelFlow::Clientbound, true),
    (CHANNEL_NEOFORGE_REGISTRY_SNAPSHOT, "1", ChannelFlow::Clientbound, true),
    (CHANNEL_NEOFORGE_REGISTRY_COMPLETED, "1", ChannelFlow::Bidirectional, true),
    (CHANNEL_NEOFORGE_KNOWN_DATA_MAPS, "1", ChannelFlow::Clientbound, true),
    (CHANNEL_NEOFORGE_KNOWN_DATA_MAPS_REPLY, "1", ChannelFlow::Serverbound, true),
    (CHANNEL_NEOFORGE_DATA_MAP_SYNC, "1", ChannelFlow::Clientbound, true),
    (CHANNEL_NEOFORGE_EXTENSIBLE_ENUM_DATA, "1", ChannelFlow::Clientbound, true),
    (CHANNEL_NEOFORGE_EXTENSIBLE_ENUM_ACK, "1", ChannelFlow::Serverbound, true),
    (CHANNEL_NEOFORGE_FEATURE_FLAGS, "1", ChannelFlow::Clientbound, true),
    (CHANNEL_NEOFORGE_FEATURE_FLAGS_ACK, "1", ChannelFlow::Serverbound, true),
    (CHANNEL_NEOFORGE_SPLIT, "1", ChannelFlow::Bidirectional, true),
];

/// Core NeoForge 21.1.248 play channels.
const CORE_PLAY_CHANNELS: &[(&str, &str, ChannelFlow, bool)] = &[
    (CHANNEL_NEOFORGE_SPLIT, "1", ChannelFlow::Bidirectional, true),
    ("neoforge:advanced_add_entity", "1", ChannelFlow::Clientbound, true),
    ("neoforge:advanced_open_screen", "1", ChannelFlow::Clientbound, true),
    ("neoforge:advanced_container_set_data", "1", ChannelFlow::Clientbound, true),
    ("neoforge:sync_attachments", "1", ChannelFlow::Clientbound, true),
];

/// Outcome of handling a single NeoForge Configuration custom payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PayloadOutcome {
    /// Forward the raw custom payload to Sunrise as-is.
    ForwardToClient,
    /// Consumed by the bridge or an addon handler; send any `replies` back as C2S custom payloads.
    Handled { replies: Vec<(String, Vec<u8>)> },
    /// A complete packet reassembled from `neoforge:split` fragments; re-dispatch through translator.
    ReassembledPacket(Vec<u8>),
    /// Disconnect the client with the given reason (optionally carrying extra channels returned
    /// by a registered [`crate::api::register_channel_probe_provider`]).
    Disconnect {
        reason: String,
        probed_channels: Vec<ChannelSpec>,
    },
}

/// Per-connection NeoForge 21.1.248 Configuration negotiator and split-packet reassembler.
#[derive(Debug, Default)]
pub struct NeoForgeNegotiator {
    split_buf: Vec<u8>,
    split_active: bool,
    extra_channels: Vec<ChannelSpec>,
    offered_channels: Vec<ChannelSpec>,
    negotiation_accepted: bool,
}

impl NeoForgeNegotiator {
    #[allow(dead_code)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Construct a negotiator seeded with extra channels (e.g. returned by a fallback
    /// channel probe provider on a prior attempt).
    pub fn with_extra_channels(extra_channels: Vec<ChannelSpec>) -> Self {
        Self {
            extra_channels,
            ..Self::default()
        }
    }

    pub fn is_negotiation_accepted(&self) -> bool {
        self.negotiation_accepted
    }

    pub fn offered_channels(&self) -> &[ChannelSpec] {
        &self.offered_channels
    }

    /// Clear any in-progress `neoforge:split` reassembly buffer (e.g. on reconfiguration).
    pub fn reset_split(&mut self) {
        self.split_buf.clear();
        self.split_active = false;
    }

    /// Handle one S2C Configuration `CustomPayload` (`channel`, `body`).
    pub fn handle_config_payload(
        &mut self,
        channel: &str,
        body: &[u8],
        session: &SessionInfo,
        registry: &BridgeRegistry,
        remap: &mut RemapTable,
    ) -> WireResult<PayloadOutcome> {
        // 1. Reassemble `neoforge:split` before dispatching.
        if channel == CHANNEL_NEOFORGE_SPLIT {
            return self.feed_split_part(body);
        }

        // 2. Dispatch to any addon-registered Configuration channel handler first.
        let mut reply = PayloadReply::new();
        if let Some(action) = registry.dispatch_config_payload(channel, session, body, &mut reply) {
            let replies = reply.into_packets();
            return match action {
                PayloadAction::Handled => Ok(PayloadOutcome::Handled { replies }),
                PayloadAction::PassThrough => Ok(PayloadOutcome::ForwardToClient),
                PayloadAction::Disconnect(reason) => Ok(PayloadOutcome::Disconnect {
                    reason,
                    probed_channels: Vec::new(),
                }),
            };
        }

        // 3. Built-in NeoForge 21.1.248 Configuration protocol channels.
        match channel {
            CHANNEL_COMMON_VERSION => {
                let server_versions = decode_common_version(body)?;
                let reply_versions = if server_versions.contains(&1) {
                    vec![1]
                } else {
                    server_versions
                };
                Ok(PayloadOutcome::Handled {
                    replies: vec![(
                        CHANNEL_COMMON_VERSION.to_owned(),
                        encode_common_version(&reply_versions),
                    )],
                })
            }
            CHANNEL_COMMON_REGISTER => {
                let (version, phase, _server_channels) = decode_common_register(body)?;
                let mut client_channels: Vec<String> = match phase.as_str() {
                    "configuration" => registry
                        .config_channel_specs()
                        .into_iter()
                        .map(|c| c.id)
                        .collect(),
                    "play" => registry
                        .play_channel_specs()
                        .into_iter()
                        .map(|c| c.id)
                        .collect(),
                    _ => Vec::new(),
                };
                for extra in &self.extra_channels {
                    if !client_channels.iter().any(|id| id == &extra.id) {
                        client_channels.push(extra.id.clone());
                    }
                }
                Ok(PayloadOutcome::Handled {
                    replies: vec![(
                        CHANNEL_COMMON_REGISTER.to_owned(),
                        encode_common_register(version, &phase, &client_channels),
                    )],
                })
            }
            CHANNEL_NEOFORGE_REGISTER => {
                let mut config_specs = core_config_specs();
                let mut play_specs = core_play_specs();
                merge_specs(&mut config_specs, &registry.config_channel_specs());
                merge_specs(&mut play_specs, &registry.play_channel_specs());
                merge_specs(&mut config_specs, &self.extra_channels);
                merge_specs(&mut play_specs, &self.extra_channels);

                self.offered_channels.clear();
                self.offered_channels.extend(config_specs.iter().cloned());
                self.offered_channels.extend(play_specs.iter().cloned());

                let reply_bytes = encode_modded_query_reply(&config_specs, &play_specs);
                Ok(PayloadOutcome::Handled {
                    replies: vec![(CHANNEL_NEOFORGE_REGISTER.to_owned(), reply_bytes)],
                })
            }
            CHANNEL_NEOFORGE_NETWORK => {
                self.negotiation_accepted = true;
                Ok(PayloadOutcome::Handled {
                    replies: Vec::new(),
                })
            }
            CHANNEL_NEOFORGE_SETUP_FAILED => {
                let reason = decode_setup_failed_summary(body)
                    .unwrap_or_else(|_| "NeoForge modded network setup failed".to_owned());
                let ctx = ChannelProbeContext::new(
                    &session.server_address,
                    &reason,
                    self.offered_channels.clone(),
                );
                let probed_channels = registry.probe_channels(&ctx);
                Ok(PayloadOutcome::Disconnect {
                    reason,
                    probed_channels,
                })
            }
            CHANNEL_NEOFORGE_REGISTRY_START => Ok(PayloadOutcome::Handled {
                replies: Vec::new(),
            }),
            CHANNEL_NEOFORGE_REGISTRY_SNAPSHOT => {
                if let Err(e) = parse_frozen_registry_snapshot(body, remap, registry) {
                    eprintln!(
                        "[nf-bridge] failed to parse neoforge:frozen_registry snapshot: {e}"
                    );
                }
                Ok(PayloadOutcome::Handled {
                    replies: Vec::new(),
                })
            }
            CHANNEL_NEOFORGE_REGISTRY_COMPLETED => Ok(PayloadOutcome::Handled {
                replies: vec![(CHANNEL_NEOFORGE_REGISTRY_COMPLETED.to_owned(), Vec::new())],
            }),
            CHANNEL_NEOFORGE_KNOWN_DATA_MAPS => {
                // Reply with an empty map of known data maps so the server syncs only what it needs.
                let mut w = Writer::new();
                w.varint(0);
                Ok(PayloadOutcome::Handled {
                    replies: vec![(CHANNEL_NEOFORGE_KNOWN_DATA_MAPS_REPLY.to_owned(), w.data)],
                })
            }
            CHANNEL_NEOFORGE_DATA_MAP_SYNC | CHANNEL_NEOFORGE_CONFIG_FILE => {
                Ok(PayloadOutcome::Handled {
                    replies: Vec::new(),
                })
            }
            CHANNEL_NEOFORGE_EXTENSIBLE_ENUM_DATA => Ok(PayloadOutcome::Handled {
                replies: vec![(CHANNEL_NEOFORGE_EXTENSIBLE_ENUM_ACK.to_owned(), Vec::new())],
            }),
            CHANNEL_NEOFORGE_FEATURE_FLAGS => Ok(PayloadOutcome::Handled {
                replies: vec![(CHANNEL_NEOFORGE_FEATURE_FLAGS_ACK.to_owned(), Vec::new())],
            }),
            CHANNEL_MC_BRAND | CHANNEL_MC_REGISTER | CHANNEL_MC_UNREGISTER => {
                Ok(PayloadOutcome::ForwardToClient)
            }
            _ => {
                // Unknown/unhandled mod channel in Configuration: consume safely so Sunrise
                // does not drop on unrecognized NeoForge custom payloads unless an addon
                // explicitly returns PassThrough.
                Ok(PayloadOutcome::Handled {
                    replies: Vec::new(),
                })
            }
        }
    }

    /// Feed a `neoforge:split` fragment (`VarInt(len) || marker(1=First,0=Middle,2=Last) || content`).
    pub fn feed_split_part(&mut self, body: &[u8]) -> WireResult<PayloadOutcome> {
        const MAX_SPLIT_PACKET_SIZE: usize = 8 * 1_048_576;

        let mut r = Reader::new(body);
        let len = r.count(1_048_577)?;
        if len < 2 {
            return Err(WireError::LimitExceeded("empty neoforge:split fragment"));
        }
        let part = r.bytes(len)?;
        let marker = part[0];
        let content = &part[1..];

        match marker {
            1 => {
                if content.len() > MAX_SPLIT_PACKET_SIZE {
                    self.split_buf.clear();
                    self.split_active = false;
                    return Err(WireError::LimitExceeded("reassembled neoforge:split packet"));
                }
                self.split_buf.clear();
                self.split_buf.extend_from_slice(content);
                self.split_active = true;
                Ok(PayloadOutcome::Handled {
                    replies: Vec::new(),
                })
            }
            0 => {
                if !self.split_active {
                    return Err(WireError::LimitExceeded(
                        "middle neoforge:split fragment without first",
                    ));
                }
                if self.split_buf.len().saturating_add(content.len()) > MAX_SPLIT_PACKET_SIZE {
                    self.split_buf.clear();
                    self.split_active = false;
                    return Err(WireError::LimitExceeded("reassembled neoforge:split packet"));
                }
                self.split_buf.extend_from_slice(content);
                Ok(PayloadOutcome::Handled {
                    replies: Vec::new(),
                })
            }
            2 => {
                if !self.split_active {
                    return Err(WireError::LimitExceeded(
                        "last neoforge:split fragment without first",
                    ));
                }
                if self.split_buf.len().saturating_add(content.len()) > MAX_SPLIT_PACKET_SIZE {
                    self.split_buf.clear();
                    self.split_active = false;
                    return Err(WireError::LimitExceeded("reassembled neoforge:split packet"));
                }
                self.split_buf.extend_from_slice(content);
                self.split_active = false;
                let assembled = std::mem::take(&mut self.split_buf);
                Ok(PayloadOutcome::ReassembledPacket(assembled))
            }
            _ => Err(WireError::LimitExceeded("unknown neoforge:split marker")),
        }
    }
}

fn core_config_specs() -> Vec<ChannelSpec> {
    CORE_CONFIG_CHANNELS
        .iter()
        .map(|&(id, ver, flow, opt)| ChannelSpec::new(id, ver, flow, opt))
        .collect()
}

fn core_play_specs() -> Vec<ChannelSpec> {
    CORE_PLAY_CHANNELS
        .iter()
        .map(|&(id, ver, flow, opt)| ChannelSpec::new(id, ver, flow, opt))
        .collect()
}

fn merge_specs(target: &mut Vec<ChannelSpec>, additions: &[ChannelSpec]) {
    for spec in additions {
        if let Some(existing) = target.iter_mut().find(|c| c.id == spec.id) {
            *existing = spec.clone();
        } else {
            target.push(spec.clone());
        }
    }
}

fn flow_to_wire(flow: ChannelFlow) -> Option<i32> {
    match flow {
        ChannelFlow::Serverbound => Some(0),
        ChannelFlow::Clientbound => Some(1),
        ChannelFlow::Bidirectional => None,
    }
}

/// Decode `c:version` (`List<VarInt>`).
pub fn decode_common_version(bytes: &[u8]) -> WireResult<Vec<i32>> {
    let mut r = Reader::new(bytes);
    let count = r.count(64)?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        out.push(r.varint()?);
    }
    Ok(out)
}

/// Encode `c:version` (`List<VarInt>`).
pub fn encode_common_version(versions: &[i32]) -> Vec<u8> {
    let mut w = Writer::new();
    w.varint(versions.len() as i32);
    for &v in versions {
        w.varint(v);
    }
    w.data
}

/// Decode `c:register` (`version: VarInt, phase: String, channels: List<String>`).
pub fn decode_common_register(bytes: &[u8]) -> WireResult<(i32, String, Vec<String>)> {
    let mut r = Reader::new(bytes);
    let version = r.varint()?;
    let phase = r.string(256)?;
    let count = r.count(8192)?;
    let mut channels = Vec::with_capacity(count.min(256));
    for _ in 0..count {
        channels.push(r.string(256)?);
    }
    Ok((version, phase, channels))
}

/// Encode `c:register` (`version: VarInt, phase: String, channels: List<String>`).
pub fn encode_common_register(version: i32, phase: &str, channels: &[String]) -> Vec<u8> {
    let mut w = Writer::new();
    w.varint(version);
    w.string(phase);
    w.varint(channels.len() as i32);
    for ch in channels {
        w.string(ch);
    }
    w.data
}

/// Encode a NeoForge 21.1.248 `neoforge:register` reply (`Map<ConnectionProtocol, Set<Component>>`).
pub fn encode_modded_query_reply(
    config_channels: &[ChannelSpec],
    play_channels: &[ChannelSpec],
) -> Vec<u8> {
    let mut w = Writer::new();
    w.varint(2); // Configuration (4) and Play (1)

    w.varint(PROTOCOL_ORDINAL_CONFIGURATION);
    write_channel_spec_list(&mut w, config_channels);

    w.varint(PROTOCOL_ORDINAL_PLAY);
    write_channel_spec_list(&mut w, play_channels);
    w.data
}

fn write_channel_spec_list(w: &mut Writer, specs: &[ChannelSpec]) {
    w.varint(specs.len() as i32);
    for spec in specs {
        w.string(&spec.id);
        w.string(&spec.version);
        match flow_to_wire(spec.flow) {
            Some(f) => {
                w.bool(true);
                w.varint(f);
            }
            None => w.bool(false),
        }
        w.bool(spec.optional);
    }
}

/// Decode `neoforge:modded_network_setup_failed` (`Map<Identifier, Component(NBT)>`) into
/// a readable summary string for [`ChannelProbeContext`] and client disconnect messages.
pub fn decode_setup_failed_summary(bytes: &[u8]) -> WireResult<String> {
    let mut r = Reader::new(bytes);
    let count = r.count(4096)?;
    let mut parts = Vec::with_capacity(count);
    for _ in 0..count {
        let id = r.string(256)?;
        let comp = read_nbt_value(&mut r)?;
        let text = comp.to_plain_text();
        if text.is_empty() {
            parts.push(id);
        } else {
            parts.push(format!("{id}: {text}"));
        }
    }
    Ok(parts.join("; "))
}

/// Parse a `neoforge:frozen_registry` (`RegistryPayload`) snapshot into `RemapTable`.
///
/// NeoForge 21.1.248 `RegistrySnapshot.STREAM_CODEC` wire layout:
/// - `registry_name: ResourceLocation (String)`
/// - `ids: Map<VarInt, ResourceLocation>`
/// - `aliases: Map<ResourceLocation, ResourceLocation>` (ignored here)
pub fn parse_frozen_registry_snapshot(
    bytes: &[u8],
    remap: &mut RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<()> {
    let mut r = Reader::new(bytes);
    let registry_name = r.string(256)?;
    let id_count = r.count(262_144)?;
    for _ in 0..id_count {
        let numeric_id = r.varint()?;
        let entry_name = r.string(256)?;
        if numeric_id < 0 {
            continue;
        }
        match registry_name.as_str() {
            "minecraft:block" => remap.record_block_registry(numeric_id as u32, entry_name),
            "minecraft:item" => remap.record_item(numeric_id, entry_name),
            "minecraft:entity_type" => remap.record_entity(numeric_id, entry_name),
            "minecraft:fluid" => remap.record_fluid(numeric_id, entry_name),
            "minecraft:mob_effect" => remap.record_mob_effect(numeric_id, entry_name),
            "minecraft:attribute" => remap.record_attribute(numeric_id, entry_name),
            "minecraft:menu" => remap.record_menu(numeric_id, entry_name),
            "minecraft:particle_type" => remap.record_particle(numeric_id, entry_name),
            "minecraft:sound_event" => remap.record_sound(numeric_id, entry_name),
            "minecraft:block_entity_type" => {
                remap.record_block_entity_type(numeric_id, entry_name);
            }
            "minecraft:potion" => remap.record_potion(numeric_id, entry_name),
            "minecraft:data_component_type" => {
                remap.record_data_component_type(numeric_id, entry_name);
            }
            "minecraft:command_argument_type" => {
                remap.record_command_argument_type(numeric_id, entry_name);
            }
            "minecraft:villager_type" => remap.record_villager_type(numeric_id, entry_name),
            "minecraft:villager_profession" => {
                remap.record_villager_profession(numeric_id, entry_name);
            }
            "minecraft:wolf_variant" => remap.record_wolf_variant(numeric_id, entry_name),
            "minecraft:painting_variant" => remap.record_painting_variant(numeric_id, entry_name),
            "minecraft:cat_variant" => remap.record_cat_variant(numeric_id, entry_name),
            "minecraft:frog_variant" => remap.record_frog_variant(numeric_id, entry_name),
            "minecraft:enchantment" => remap.record_enchantment(numeric_id, entry_name),
            "minecraft:entity_data_serializer" => {
                remap.record_entity_data_serializer(numeric_id, entry_name);
            }
            "minecraft:consume_effect_type" => {
                remap.record_consume_effect_type(numeric_id, entry_name);
            }
            "minecraft:stat_type" => remap.record_stat_type(numeric_id, entry_name),
            "minecraft:recipe_serializer" => {
                remap.record_recipe_serializer(numeric_id, entry_name);
            }
            "minecraft:recipe_type" => remap.record_recipe_type(numeric_id, entry_name),
            "minecraft:game_event" => remap.record_game_event(numeric_id, entry_name),
            "minecraft:world_event" => remap.record_world_event(numeric_id, entry_name),
            _ => {}
        }
    }
    if registry_name == "minecraft:block" {
        remap.rebuild_block_states_from_registry(registry);
    }
    if r.remaining() > 0 {
        let alias_count = r.count(262_144)?;
        for _ in 0..alias_count {
            let _ = r.string(256)?;
            let _ = r.string(256)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn negotiates_registered_addon_channels_in_neoforge_register_reply() {
        let mut reg = BridgeRegistry::new();
        reg.register_config_channel(
            ChannelSpec::new("nf_pw:auth", "1", ChannelFlow::Bidirectional, false),
            Arc::new(|_, _, _| PayloadAction::Handled),
        );
        reg.register_play_channel(
            ChannelSpec::new("nf_create:sync", "2", ChannelFlow::Clientbound, true),
            Arc::new(|_, _, _| PayloadAction::Handled),
        );

        let session = SessionInfo::new("127.0.0.1:25565", "Capy", [0u8; 16]);
        let mut neg = NeoForgeNegotiator::new();
        let mut remap = RemapTable::new();

        let outcome = neg
            .handle_config_payload(CHANNEL_NEOFORGE_REGISTER, &[0], &session, &reg, &mut remap)
            .unwrap();
        let PayloadOutcome::Handled { replies } = outcome else {
            panic!("expected Handled reply");
        };
        assert_eq!(replies.len(), 1);
        assert_eq!(replies[0].0, CHANNEL_NEOFORGE_REGISTER);
        assert!(neg.offered_channels().iter().any(|c| c.id == "nf_pw:auth"));
        assert!(neg
            .offered_channels()
            .iter()
            .any(|c| c.id == "nf_create:sync" && c.version == "2"));
    }

    #[test]
    fn invokes_channel_probe_provider_on_setup_failed() {
        let mut reg = BridgeRegistry::new();
        reg.register_channel_probe_provider(Arc::new(|ctx| {
            assert!(ctx.disconnect_reason.contains("create:network"));
            vec![ChannelSpec::new(
                "create:network",
                "1",
                ChannelFlow::Bidirectional,
                false,
            )]
        }));

        let mut payload = Writer::new();
        payload.varint(1);
        payload.string("create:network");
        crate::wire::write_nbt_text(&mut payload, "missing channel on client");

        let session = SessionInfo::new("play.example.org:25565", "Capy", [0u8; 16]);
        let mut neg = NeoForgeNegotiator::new();
        let mut remap = RemapTable::new();
        let outcome = neg
            .handle_config_payload(
                CHANNEL_NEOFORGE_SETUP_FAILED,
                &payload.data,
                &session,
                &reg,
                &mut remap,
            )
            .unwrap();

        match outcome {
            PayloadOutcome::Disconnect {
                reason,
                probed_channels,
            } => {
                assert!(reason.contains("create:network"));
                assert_eq!(probed_channels.len(), 1);
                assert_eq!(probed_channels[0].id, "create:network");
            }
            other => panic!("expected Disconnect with probed channels, got {other:?}"),
        }
    }

    #[test]
    fn split_packet_reassembles_three_fragments() {
        let mut neg = NeoForgeNegotiator::new();
        let make_frag = |marker: u8, bytes: &[u8]| {
            let mut w = Writer::new();
            w.varint((bytes.len() + 1) as i32);
            w.u8(marker);
            w.bytes(bytes);
            w.data
        };
        assert!(matches!(
            neg.feed_split_part(&make_frag(1, b"abc")).unwrap(),
            PayloadOutcome::Handled { .. }
        ));
        assert!(matches!(
            neg.feed_split_part(&make_frag(0, b"def")).unwrap(),
            PayloadOutcome::Handled { .. }
        ));
        let final_out = neg.feed_split_part(&make_frag(2, b"ghi")).unwrap();
        assert_eq!(final_out, PayloadOutcome::ReassembledPacket(b"abcdefghi".to_vec()));
    }

    #[test]
    fn split_packet_rejects_overflow_on_first_middle_and_last_markers() {
        let make_frag = |marker: u8, len: usize| {
            let mut w = Writer::with_capacity(len + 6);
            w.varint((len + 1) as i32);
            w.u8(marker);
            w.data.resize(w.data.len() + len, 0xAA);
            w.data
        };

        // Marker 1 (First) > 8 MiB is rejected (per-fragment 1 MiB guard and MAX_SPLIT_PACKET_SIZE).
        let mut neg = NeoForgeNegotiator::new();
        let err = neg
            .feed_split_part(&make_frag(1, 8 * 1_048_576 + 1))
            .unwrap_err();
        assert!(matches!(err, WireError::LimitExceeded(_)));
        assert!(!neg.split_active);
        assert!(neg.split_buf.is_empty());

        // Marker 0 (Middle) overflowing 8 MiB rejects and resets split_active / split_buf.
        let mut neg = NeoForgeNegotiator::new();
        let one_mib = make_frag(1, 1_048_576);
        let mid_mib = make_frag(0, 1_048_576);
        neg.feed_split_part(&one_mib).unwrap();
        for _ in 0..7 {
            neg.feed_split_part(&mid_mib).unwrap();
        }
        assert!(neg.split_active);
        let err = neg.feed_split_part(&make_frag(0, 1)).unwrap_err();
        assert_eq!(
            err,
            WireError::LimitExceeded("reassembled neoforge:split packet")
        );
        assert!(!neg.split_active);
        assert!(neg.split_buf.is_empty());

        // Marker 2 (Last) overflowing 8 MiB rejects and resets split_active / split_buf.
        neg.feed_split_part(&one_mib).unwrap();
        for _ in 0..7 {
            neg.feed_split_part(&mid_mib).unwrap();
        }
        assert!(neg.split_active);
        let err = neg.feed_split_part(&make_frag(2, 1)).unwrap_err();
        assert_eq!(
            err,
            WireError::LimitExceeded("reassembled neoforge:split packet")
        );
        assert!(!neg.split_active);
        assert!(neg.split_buf.is_empty());
    }

    #[test]
    fn parses_frozen_registry_snapshot_with_varint_key_aliases_and_block_states() {
        let mut remap = RemapTable::new();
        let mut reg = BridgeRegistry::new();
        reg.register_block_mapper(
            "create".into(),
            Arc::new(|name| (name == "create:cogwheel").then_some(500)),
        );
        reg.register_block_state_counter("create".into(), Arc::new(|_| Some(2)));

        // Block snapshot: (VarInt, ResourceLocation) entries + trailing alias map.
        let mut block_snap = Writer::new();
        block_snap.string("minecraft:block");
        block_snap.varint(3);
        block_snap.varint(0);
        block_snap.string("minecraft:air");
        block_snap.varint(1);
        block_snap.string("minecraft:stone");
        block_snap.varint(1_060);
        block_snap.string("create:cogwheel");
        // Trailing aliases: Map<ResourceLocation, ResourceLocation>
        block_snap.varint(1);
        block_snap.string("create:old_cog");
        block_snap.string("create:cogwheel");
        parse_frozen_registry_snapshot(&block_snap.data, &mut remap, &reg).unwrap();

        assert_eq!(remap.block_registry_name(1_060), Some("create:cogwheel"));
        assert_eq!(
            remap.remap_block_state(crate::remap::VANILLA_1_21_1_MAX_BLOCK_STATE_ID + 1, &reg),
            500
        );
        // Its second state, which the registered counter told about.
        assert_eq!(
            remap.remap_block_state(crate::remap::VANILLA_1_21_1_MAX_BLOCK_STATE_ID + 2, &reg),
            500
        );

        // Shifted item snapshot + trailing aliases.
        let mut item_snap = Writer::new();
        item_snap.string("minecraft:item");
        item_snap.varint(1);
        item_snap.varint(557);
        item_snap.string("minecraft:diamond");
        item_snap.varint(1);
        item_snap.string("minecraft:old_diamond");
        item_snap.string("minecraft:diamond");
        parse_frozen_registry_snapshot(&item_snap.data, &mut remap, &reg).unwrap();
        assert_eq!(remap.remap_item(557, &reg), 1_012);

        // Secondary registries.
        let write_single = |registry: &str, id: i32, name: &str| {
            let mut w = Writer::new();
            w.string(registry);
            w.varint(1);
            w.varint(id);
            w.string(name);
            w.varint(0);
            w.data
        };
        parse_frozen_registry_snapshot(&write_single("minecraft:fluid", 10, "minecraft:lava"), &mut remap, &reg).unwrap();
        parse_frozen_registry_snapshot(&write_single("minecraft:mob_effect", 40, "minecraft:poison"), &mut remap, &reg).unwrap();
        parse_frozen_registry_snapshot(&write_single("minecraft:attribute", 50, "minecraft:generic.max_health"), &mut remap, &reg).unwrap();
        parse_frozen_registry_snapshot(&write_single("minecraft:menu", 60, "minecraft:furnace"), &mut remap, &reg).unwrap();
        parse_frozen_registry_snapshot(&write_single("minecraft:particle_type", 70, "minecraft:flame"), &mut remap, &reg).unwrap();
        parse_frozen_registry_snapshot(&write_single("minecraft:sound_event", 80, "create:steam"), &mut remap, &reg).unwrap();
        parse_frozen_registry_snapshot(&write_single("minecraft:block_entity_type", 90, "minecraft:bed"), &mut remap, &reg).unwrap();
        parse_frozen_registry_snapshot(&write_single("minecraft:potion", 100, "minecraft:healing"), &mut remap, &reg).unwrap();

        assert_eq!(remap.remap_fluid(10), Some(4));
        assert_eq!(remap.remap_mob_effect(40), Some(18));
        assert_eq!(remap.remap_attribute(50), Some(23));
        assert_eq!(remap.remap_menu(60), Some(14));
        assert_eq!(remap.remap_particle(70), Some(39));
        assert_eq!(remap.remap_sound(80), None);
        assert_eq!(remap.sound_resource_name(80).as_deref(), Some("create:steam"));
        assert_eq!(remap.remap_block_entity_type(90), None);
        assert_eq!(remap.remap_potion(100), Some(24));
    }

    #[test]
    fn decode_common_register_accepts_1500_channels() {
        let mut w = Writer::new();
        w.varint(1); // version
        w.string("PLAY"); // phase
        w.varint(1500);
        for i in 0..1500 {
            w.string(&format!("modx:ch_{i}"));
        }
        let (version, phase, channels) = decode_common_register(&w.data).unwrap();
        assert_eq!(version, 1);
        assert_eq!(phase, "PLAY");
        assert_eq!(channels.len(), 1500);
        assert_eq!(channels[0], "modx:ch_0");
        assert_eq!(channels[1499], "modx:ch_1499");
    }

    #[test]
    fn parses_all_sixteen_additional_frozen_registries() {
        let mut remap = RemapTable::new();
        let reg = BridgeRegistry::new();
        let write_single = |registry: &str, id: i32, name: &str| {
            let mut w = Writer::new();
            w.string(registry);
            w.varint(1);
            w.varint(id);
            w.string(name);
            w.varint(0);
            w.data
        };
        let entries = [
            ("minecraft:block_entity_type", 90, "minecraft:piston"),
            ("minecraft:potion", 100, "minecraft:healing"),
            ("minecraft:data_component_type", 110, "minecraft:damage"),
            ("minecraft:command_argument_type", 120, "minecraft:color"),
            ("minecraft:villager_type", 130, "minecraft:plains"),
            ("minecraft:villager_profession", 140, "minecraft:farmer"),
            ("minecraft:wolf_variant", 2, "minecraft:pale"),
            ("minecraft:painting_variant", 3, "minecraft:kebab"),
            ("minecraft:cat_variant", 4, "minecraft:siamese"),
            ("minecraft:frog_variant", 5, "minecraft:cold"),
            ("minecraft:enchantment", 6, "minecraft:sharpness"),
            ("minecraft:entity_data_serializer", 7, "mymod:vec"),
            ("minecraft:consume_effect_type", 8, "mymod:heal"),
            ("minecraft:stat_type", 9, "minecraft:mined"),
            ("minecraft:recipe_serializer", 10, "mymod:press"),
            ("minecraft:recipe_type", 11, "mymod:pressing"),
            ("minecraft:game_event", 12, "mymod:pulse"),
            ("minecraft:world_event", 13, "mymod:boom"),
        ];
        for (registry, id, name) in entries {
            parse_frozen_registry_snapshot(&write_single(registry, id, name), &mut remap, &reg)
                .unwrap();
        }
        assert_eq!(remap.remap_block_entity_type(90), Some(11));
        assert_eq!(remap.remap_potion(100), Some(24));
        assert_eq!(
            remap.data_component_type_name(110).as_deref(),
            Some("minecraft:damage")
        );
        assert_eq!(remap.remap_command_arg(120), Some(16));
        assert_eq!(remap.remap_villager_type(130), Some(2));
        assert_eq!(remap.remap_villager_profession(140), Some(5));
        assert_eq!(remap.remap_wolf_variant(2), Some(3)); // pale -> 777 id 3
        assert_eq!(remap.remap_painting_variant_holder(4), Some(4)); // id 3 -> holder 4
        assert_eq!(remap.remap_cat_variant(4), Some(8)); // siamese -> 777 id 8
        assert_eq!(remap.remap_frog_variant(5), Some(0)); // cold -> 777 id 0
        assert_eq!(remap.enchantment_name(6), Some("minecraft:sharpness"));
        assert_eq!(remap.entity_data_serializer_name(7), Some("mymod:vec"));
    }
}
