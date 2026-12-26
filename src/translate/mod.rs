//! Bidirectional `767 <-> 777` protocol translator across Handshake, Status, Login,
//! Configuration, and Play states.

pub mod audio_fx;
pub mod block_entities;
pub mod configuration;
pub mod containers;
pub mod entity_data;
pub mod gameplay;
pub mod handshake;
pub mod hud;
pub mod item;
pub mod item_hash;
pub mod login;
pub mod particle;
pub mod play;
pub mod players;
pub mod registry_data;
pub mod tags;
pub mod text;

use crate::api::{BridgeRegistry, ChannelSpec, SessionInfo};
use crate::neoforge::NeoForgeNegotiator;
use crate::remap::RemapTable;
use crate::wire::WireResult;

/// Minecraft protocol version spoken by Sunrise 26.3 clients.
pub const PROTOCOL_SUNRISE_777: i32 = 777;

/// Minecraft protocol version spoken by NeoForge 21.1.248 (1.21.1) servers.
pub const PROTOCOL_NEOFORGE_767: i32 = 767;

/// Clean upstream NeoForge server address (`host` and `port`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpstreamTarget {
    pub host: String,
    pub port: u16,
}

impl UpstreamTarget {
    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        // Handle IPv6 `[::1]:25565`
        if let Some(rest) = trimmed.strip_prefix('[') {
            let (host, after) = rest.split_once(']')?;
            let port = if let Some(p) = after.strip_prefix(':') {
                p.parse::<u16>().ok()?
            } else if after.is_empty() {
                25565
            } else {
                return None;
            };
            return Some(Self {
                host: host.to_owned(),
                port,
            });
        }
        if let Some((host, port_str)) = trimmed.rsplit_once(':') {
            if !host.is_empty() {
                if let Ok(port) = port_str.parse::<u16>() {
                    return Some(Self {
                        host: host.to_owned(),
                        port,
                    });
                }
            }
        }
        Some(Self {
            host: trimmed.to_owned(),
            port: 25565,
        })
    }

    pub fn socket_addr(&self) -> String {
        if self.host.contains(':') {
            format!("[{}]:{}", self.host, self.port)
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }
}

/// Current connection protocol state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtocolState {
    Handshake,
    Status,
    Login,
    Configuration,
    Play,
}

/// Vertical bounds and sea level of a dimension type from `minecraft:dimension_type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DimensionInfo {
    pub min_y: i32,
    pub height: i32,
    pub sea_level: i32,
}

/// Session lifecycle callback queued by translation to execute after releasing
/// both the translator mutex and the global [`BridgeRegistry`] read lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifecycleEvent {
    Respawn,
    StartConfiguration,
}

/// Actions emitted by the translator for a single inbound packet.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TranslationActions {
    /// Packets `(packet_id, payload)` to forward to the opposite peer.
    pub forward: Vec<(i32, Vec<u8>)>,
    /// Packets `(packet_id, payload)` to reply directly back to the sender (e.g. NeoForge ACKs or `PayloadReply`).
    pub reply_to_sender: Vec<(i32, Vec<u8>)>,
    /// Optional new compression threshold to activate on BOTH client and server sides after forwarding.
    pub set_compression: Option<Option<i32>>,
    /// Optional state transition to apply after forwarding.
    pub next_state: Option<ProtocolState>,
    /// If set, abort the connection after sending any queued disconnect packet.
    pub disconnect_reason: Option<String>,
    /// Optional extra channels supplied by a registered [`crate::api::register_channel_probe_provider`]
    /// when a server rejected NeoForge negotiation.
    pub probed_channels: Vec<ChannelSpec>,
    /// Optional updated biome global palette bit width derived from `minecraft:worldgen/biome`
    /// `RegistryData` during Configuration.
    pub biome_global_bits: Option<u8>,
    /// Optional parsed `minecraft:dimension_type` entries captured from `RegistryData`.
    pub dimension_types: Option<Vec<(String, DimensionInfo)>>,
    /// Lifecycle callbacks to invoke after releasing translator and registry locks.
    pub lifecycle_events: Vec<LifecycleEvent>,
}

impl TranslationActions {
    pub fn forward_one(id: i32, payload: Vec<u8>) -> Self {
        Self {
            forward: vec![(id, payload)],
            ..Self::default()
        }
    }

    pub fn drop_packet() -> Self {
        Self::default()
    }
}

/// Per-connection translation context shared between the client->server and server->client directions.
#[derive(Debug)]
pub struct ConnectionTranslator {
    pub c2s_state: ProtocolState,
    pub s2c_state: ProtocolState,
    pub upstream: UpstreamTarget,
    pub session: SessionInfo,
    pub negotiator: NeoForgeNegotiator,
    pub remap: RemapTable,
    /// Snapshot of the Play-era `RemapTable` retained while S2C has already entered
    /// Configuration on `START_CONFIGURATION` and C2S is still draining in-flight Play packets.
    pub c2s_play_remap: Option<RemapTable>,
    /// Local state for mirroring Sunrise's `sunrise:payloads` Configuration negotiation.
    pub sunrise_payloads: configuration::SunrisePayloadState,
    /// Dimension type registry entries `(id, info)` indexed by 767 dimension type ordinal.
    pub dimension_types: Vec<(String, DimensionInfo)>,
    /// Current dimension identifier (used by 777's `SetDefaultSpawnPosition` GlobalPos).
    pub current_dimension: String,
    /// Number of vertical chunk sections in the current dimension (default 24 for Overworld -64..320).
    pub section_count: usize,
    /// Block state global palette bit width (16 for Sunrise 26.3's 35,723+ states).
    pub block_global_bits: u8,
    /// Biome global palette bit width (6 for ~65 biomes).
    pub biome_global_bits: u8,
    /// Local player's entity ID captured from `Login`.
    pub player_entity_id: i32,
    /// Last sneak/shift state sent by the client.
    pub last_shift: bool,
    /// Whether the local player is currently riding a vehicle.
    pub in_vehicle: bool,
    /// Entity ID of the vehicle currently ridden by the local player, if known.
    pub vehicle_entity_id: Option<i32>,
    /// Bidirectional recipe display ID tracker for `RECIPE` S2C and `PLACE_RECIPE` C2S.
    pub recipe_book: gameplay::RecipeBookTracker,
    /// Authoritative `767` container/inventory slot cache for `HashedSlot` resolution.
    pub containers: containers::ContainerShadowCache,
    /// Tracked entity ID -> 767 entity type ID mapping for the current dimension.
    pub entities: std::collections::HashMap<i32, i32>,
    /// Tracked entity IDs spawned via placeholder/modded entity remapping (metadata sanitized).
    pub placeholder_entities: std::collections::HashSet<i32>,
    /// Negotiated `sunrise:menu_extra` revision (`0` if unnegotiated or unsupported).
    pub menu_extra_revision: u8,
    /// Recently observed block positions -> `767` block state IDs for `PICK_ITEM_FROM_BLOCK`.
    pub recent_blocks: std::collections::HashMap<i64, u32>,
    /// Running chat global index counter incremented for each `PLAYER_CHAT` S->C packet.
    pub chat_global_index: i32,
}

impl ConnectionTranslator {
    #[allow(dead_code)]
    pub fn new(upstream: UpstreamTarget) -> Self {
        Self::with_extra_channels(upstream, Vec::new())
    }

    pub fn with_extra_channels(
        upstream: UpstreamTarget,
        extra_channels: Vec<ChannelSpec>,
    ) -> Self {
        let server_addr = upstream.socket_addr();
        Self {
            c2s_state: ProtocolState::Handshake,
            s2c_state: ProtocolState::Handshake,
            upstream,
            session: SessionInfo::new(server_addr, String::new(), [0u8; 16]),
            negotiator: NeoForgeNegotiator::with_extra_channels(extra_channels),
            remap: RemapTable::new(),
            c2s_play_remap: None,
            sunrise_payloads: configuration::SunrisePayloadState::Idle,
            dimension_types: Vec::new(),
            current_dimension: "minecraft:overworld".to_owned(),
            section_count: 24,
            block_global_bits: crate::vanilla_map::SUNRISE_26_3_BLOCK_GLOBAL_BITS,
            biome_global_bits: 6,
            player_entity_id: 0,
            last_shift: false,
            in_vehicle: false,
            vehicle_entity_id: None,
            recipe_book: gameplay::RecipeBookTracker::new(),
            containers: containers::ContainerShadowCache::new(),
            entities: std::collections::HashMap::new(),
            placeholder_entities: std::collections::HashSet::new(),
            menu_extra_revision: 0,
            recent_blocks: std::collections::HashMap::new(),
            chat_global_index: 0,
        }
    }

    /// Set both `c2s_state` and `s2c_state` to `state` (helper for tests).
    #[allow(dead_code)]
    pub fn set_state(&mut self, state: ProtocolState) {
        self.c2s_state = state;
        self.s2c_state = state;
    }

    /// Active remap table for C2S Play packets. While S2C has already entered
    /// Configuration on `START_CONFIGURATION` and C2S is still draining in-flight
    /// Play packets before `CONFIGURATION_ACKNOWLEDGED`, returns the retired Play
    /// `RemapTable` snapshot so incoming Configuration registry sync cannot clobber it.
    pub fn c2s_remap(&self) -> &RemapTable {
        self.c2s_play_remap.as_ref().unwrap_or(&self.remap)
    }

    /// Clear per-dimension entity and riding/shift tracking state (e.g. on Login and Respawn).
    pub fn reset_dimension_state(&mut self) {
        self.entities.clear();
        self.placeholder_entities.clear();
        self.recent_blocks.clear();
        self.containers.clear();
        self.in_vehicle = false;
        self.vehicle_entity_id = None;
        self.recipe_book.clear();
        self.last_shift = false;
    }

    /// Translate one packet arriving from the Sunrise 777 client bound for the NeoForge 767 server.
    pub fn translate_c2s(
        &mut self,
        packet_id: i32,
        payload: &[u8],
        registry: &BridgeRegistry,
    ) -> WireResult<TranslationActions> {
        let mut actions = match self.c2s_state {
            ProtocolState::Handshake => {
                handshake::translate_c2s(packet_id, payload, &self.upstream)?
            }
            ProtocolState::Status => TranslationActions::forward_one(packet_id, payload.to_vec()),
            ProtocolState::Login => login::translate_c2s(packet_id, payload, &mut self.session)?,
            ProtocolState::Configuration => configuration::translate_c2s(
                packet_id,
                payload,
                &mut self.sunrise_payloads,
                &mut self.menu_extra_revision,
            )?,
            ProtocolState::Play => {
                let mut actions = play::translate_c2s(self, packet_id, payload, registry)?;
                let mut filtered_forward = Vec::with_capacity(actions.forward.len());
                for (id, payload) in actions.forward {
                    // Phase-control ack bypasses Play filters so client/server state stays in sync.
                    if id == play::c2s_767::CONFIGURATION_ACKNOWLEDGED {
                        filtered_forward.push((id, payload));
                        continue;
                    }
                    if let Some(res) =
                        registry.filter_serverbound_play_packets(id, &self.session, &payload)
                    {
                        filtered_forward.extend(res.packets);
                        actions.reply_to_sender.extend(res.replies);
                    } else {
                        filtered_forward.push((id, payload));
                    }
                }
                actions.forward = filtered_forward;
                actions
            }
        };
        if let Some(next) = actions.next_state {
            match (self.c2s_state, next) {
                (ProtocolState::Play, ProtocolState::Configuration) => {
                    if actions
                        .forward
                        .iter()
                        .any(|(id, _)| *id == play::c2s_767::CONFIGURATION_ACKNOWLEDGED)
                    {
                        // Only transition C2S state; S2C may already have transitioned on StartConfiguration.
                        self.c2s_state = ProtocolState::Configuration;
                        self.reset_dimension_state();
                        self.c2s_play_remap = None;
                        if matches!(self.sunrise_payloads, configuration::SunrisePayloadState::Idle)
                        {
                            self.sunrise_payloads =
                                configuration::SunrisePayloadState::AwaitingOffer {
                                    pending_finish: None,
                                };
                            self.menu_extra_revision = 0;
                            actions
                                .reply_to_sender
                                .push(configuration::encode_sunrise_payloads_query());
                            actions
                                .reply_to_sender
                                .push(configuration::encode_menu_extra_query());
                        }
                    }
                }
                (_, ProtocolState::Configuration) => {
                    self.negotiator.reset_split();
                    self.sunrise_payloads = configuration::SunrisePayloadState::AwaitingOffer {
                        pending_finish: None,
                    };
                    self.menu_extra_revision = 0;
                    actions
                        .reply_to_sender
                        .push(configuration::encode_sunrise_payloads_query());
                    actions
                        .reply_to_sender
                        .push(configuration::encode_menu_extra_query());
                    self.c2s_state = ProtocolState::Configuration;
                    self.s2c_state = ProtocolState::Configuration;
                }
                _ => {
                    self.c2s_state = next;
                    self.s2c_state = next;
                }
            }
        }
        Ok(actions)
    }

    /// Translate one packet arriving from the NeoForge 767 server bound for the Sunrise 777 client.
    pub fn translate_s2c(
        &mut self,
        packet_id: i32,
        payload: &[u8],
        registry: &BridgeRegistry,
    ) -> WireResult<TranslationActions> {
        let mut actions = match self.s2c_state {
            ProtocolState::Handshake => TranslationActions::drop_packet(),
            ProtocolState::Status => handshake::translate_status_s2c(packet_id, payload)?,
            ProtocolState::Login => login::translate_s2c(packet_id, payload, &mut self.session)?,
            ProtocolState::Configuration => configuration::translate_s2c(
                packet_id,
                payload,
                &self.session,
                registry,
                &mut self.negotiator,
                &mut self.remap,
                &mut self.sunrise_payloads,
            )?,
            ProtocolState::Play => play::translate_s2c(self, packet_id, payload, registry)?,
        };
        if let Some(bits) = actions.biome_global_bits {
            self.biome_global_bits = bits;
        }
        if let Some(ref dims) = actions.dimension_types {
            self.dimension_types = dims.clone();
        }
        if let Some(next) = actions.next_state {
            match (self.s2c_state, next) {
                (ProtocolState::Play, ProtocolState::Configuration) => {
                    // Keep c2s_state == Play (along with Play container cache and remap snapshot)
                    // so in-flight C2S Play packets arriving before CONFIGURATION_ACKNOWLEDGED
                    // still resolve against the Play-era state while Configuration refills `self.remap`.
                    self.s2c_state = ProtocolState::Configuration;
                    if self.c2s_state == ProtocolState::Play {
                        self.c2s_play_remap = Some(std::mem::take(&mut self.remap));
                        self.placeholder_entities.clear();
                    } else {
                        self.reset_dimension_state();
                        self.remap.clear();
                        self.c2s_play_remap = None;
                    }
                    self.dimension_types.clear();
                    self.menu_extra_revision = 0;
                    self.negotiator.reset_split();
                    self.sunrise_payloads = configuration::SunrisePayloadState::AwaitingOffer {
                        pending_finish: None,
                    };
                    actions
                        .lifecycle_events
                        .push(LifecycleEvent::StartConfiguration);
                    actions
                        .forward
                        .push(configuration::encode_sunrise_payloads_query());
                    actions
                        .forward
                        .push(configuration::encode_menu_extra_query());
                }
                _ => {
                    self.s2c_state = next;
                }
            }
        }
        Ok(actions)
    }
}
