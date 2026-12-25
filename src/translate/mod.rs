//! Bidirectional `767 <-> 777` protocol translator across Handshake, Status, Login,
//! Configuration, and Play states.

pub mod configuration;
pub mod handshake;
pub mod login;
pub mod play;
pub mod registry_data;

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
    pub state: ProtocolState,
    pub upstream: UpstreamTarget,
    pub session: SessionInfo,
    pub negotiator: NeoForgeNegotiator,
    pub remap: RemapTable,
    /// Local state for mirroring Sunrise's `sunrise:payloads` Configuration negotiation.
    pub sunrise_payloads: configuration::SunrisePayloadState,
    /// Current dimension identifier (used by 777's `SetDefaultSpawnPosition` GlobalPos).
    pub current_dimension: String,
    /// Entity ID of the local player, from `Login`.
    pub player_entity_id: i32,
    /// Whether the server was last told that the player sneaks.
    pub sneaking: bool,
    /// Number of vertical chunk sections in the current dimension (default 24 for Overworld -64..320).
    pub section_count: usize,
    /// Block state global palette bit width (16 for Sunrise 26.3's 35,723+ states).
    pub block_global_bits: u8,
    /// Biome global palette bit width (6 for ~65 biomes).
    pub biome_global_bits: u8,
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
            state: ProtocolState::Handshake,
            upstream,
            session: SessionInfo::new(server_addr, String::new(), [0u8; 16]),
            negotiator: NeoForgeNegotiator::with_extra_channels(extra_channels),
            remap: RemapTable::new(),
            sunrise_payloads: configuration::SunrisePayloadState::Idle,
            current_dimension: "minecraft:overworld".to_owned(),
            player_entity_id: 0,
            sneaking: false,
            section_count: 24,
            block_global_bits: crate::vanilla_map::SUNRISE_26_3_BLOCK_GLOBAL_BITS,
            biome_global_bits: 6,
        }
    }

    /// Translate one packet arriving from the Sunrise 777 client bound for the NeoForge 767 server.
    pub fn translate_c2s(
        &mut self,
        packet_id: i32,
        payload: &[u8],
    ) -> WireResult<TranslationActions> {
        let mut actions = match self.state {
            ProtocolState::Handshake => {
                handshake::translate_c2s(packet_id, payload, &self.upstream)?
            }
            ProtocolState::Status => TranslationActions::forward_one(packet_id, payload.to_vec()),
            ProtocolState::Login => login::translate_c2s(packet_id, payload, &mut self.session)?,
            ProtocolState::Configuration => {
                configuration::translate_c2s(packet_id, payload, &mut self.sunrise_payloads)?
            }
            ProtocolState::Play => match play::translate_sneaking_c2s(self, packet_id, payload)? {
                Some(actions) => actions,
                None => play::translate_c2s(packet_id, payload)?,
            },
        };
        if let Some(next) = actions.next_state {
            if next == ProtocolState::Configuration {
                self.sunrise_payloads = configuration::SunrisePayloadState::AwaitingOffer {
                    pending_finish: None,
                };
                actions
                    .reply_to_sender
                    .push(configuration::encode_sunrise_payloads_query());
            }
            self.state = next;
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
        let actions = match self.state {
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
        if let Some(next) = actions.next_state {
            if next == ProtocolState::Configuration {
                self.sunrise_payloads = configuration::SunrisePayloadState::Idle;
            }
            self.state = next;
        }
        Ok(actions)
    }
}
