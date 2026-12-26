//! Public extension API for downstream Sunrise native mods (`nf_serverpassword`,
//! `nf_create`, `sunrise-force-join-neoforge`, etc.).
//!
//! # ABI & Crate-Boundary Discipline
//! Every type exposed from this module is built strictly from Rust `std` primitives
//! (`String`, `Vec<u8>`, `&[u8]`, `[u8; 16]`, `Option`, closures, and simple
//! `#[non_exhaustive]` structs/enums). No third-party crate types cross this boundary,
//! preventing duplicate-crate mismatches when Sunrise links multiple native mods.
//!
//! # Init-Order Safety
//! All registration functions write into a process-wide
//! `OnceLock<RwLock<BridgeRegistry>>`, so downstream mods may register channels,
//! mappers, fallback providers, server matchers, and session hooks in any init order.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, RwLock};

/// Network flow direction for a NeoForge custom payload channel (relative to the server).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ChannelFlow {
    /// Client-to-server only (C2S).
    Serverbound,
    /// Server-to-client only (S2C).
    Clientbound,
    /// Both directions (C2S and S2C).
    Bidirectional,
}

impl ChannelFlow {
    /// NeoForge `neoforge:register` / `c:register` flow wire discriminant.
    #[allow(dead_code)]
    pub(crate) fn as_wire_str(self) -> &'static str {
        match self {
            Self::Serverbound => "serverbound",
            Self::Clientbound => "clientbound",
            Self::Bidirectional => "bidirectional",
        }
    }
}

/// Declarative specification of a NeoForge Configuration or Play custom channel.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ChannelSpec {
    /// Namespaced channel identifier (e.g. `"my_mod:sync"`).
    pub id: String,
    /// NeoForge protocol version string negotiated in `c:register` / `neoforge:register` (e.g. `"1"`).
    pub version: String,
    /// Direction of traffic on this channel.
    pub flow: ChannelFlow,
    /// Whether the channel is optional during NeoForge negotiation.
    pub optional: bool,
}

impl ChannelSpec {
    /// Construct a new [`ChannelSpec`].
    pub fn new(
        id: impl Into<String>,
        version: impl Into<String>,
        flow: ChannelFlow,
        optional: bool,
    ) -> Self {
        Self {
            id: id.into(),
            version: version.into(),
            flow,
            optional,
        }
    }
}

/// Outcome returned by a registered Configuration or Play custom payload handler.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PayloadAction {
    /// Payload was fully consumed by the handler; do not forward raw bytes to Sunrise.
    Handled,
    /// Pass the payload along to the Sunrise client as-is.
    PassThrough,
    /// Abort the connection and disconnect the client with the given reason message.
    Disconnect(String),
}

/// Outbound C2S custom payload buffer passed to channel handlers.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PayloadReply {
    outbound: Vec<(String, Vec<u8>)>,
}

impl PayloadReply {
    /// Create an empty reply buffer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Queue a C2S custom payload packet to be sent back to the NeoForge server.
    pub fn send(&mut self, channel: &str, data: &[u8]) {
        self.outbound.push((channel.to_owned(), data.to_vec()));
    }

    /// Number of queued outbound payloads.
    pub fn len(&self) -> usize {
        self.outbound.len()
    }

    /// Returns `true` if no outbound payloads have been queued.
    pub fn is_empty(&self) -> bool {
        self.outbound.is_empty()
    }

    /// Consume the buffer and return all queued `(channel, payload_bytes)` pairs.
    pub(crate) fn into_packets(self) -> Vec<(String, Vec<u8>)> {
        self.outbound
    }
}

static NEXT_CONNECTION_ID: AtomicU64 = AtomicU64::new(1);

fn next_connection_id() -> u64 {
    NEXT_CONNECTION_ID.fetch_add(1, Ordering::Relaxed)
}

/// Metadata describing an active bridged NeoForge session.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SessionInfo {
    /// Clean upstream `host:port` of the NeoForge server.
    pub server_address: String,
    /// Player username observed during Login (`ServerHello` / `LoginFinished`).
    pub player_name: String,
    /// Player UUID bytes (big-endian) observed during Login.
    pub player_uuid: [u8; 16],
    /// Monotonically increasing opaque identifier unique per bridged connection.
    pub connection_id: u64,
}

impl SessionInfo {
    /// Construct a new [`SessionInfo`] with a fresh unique `connection_id`.
    pub fn new(
        server_address: impl Into<String>,
        player_name: impl Into<String>,
        player_uuid: [u8; 16],
    ) -> Self {
        Self::with_connection_id(server_address, player_name, player_uuid, next_connection_id())
    }

    /// Construct a new [`SessionInfo`] with an explicit `connection_id`.
    pub fn with_connection_id(
        server_address: impl Into<String>,
        player_name: impl Into<String>,
        player_uuid: [u8; 16],
        connection_id: u64,
    ) -> Self {
        Self {
            server_address: server_address.into(),
            player_name: player_name.into(),
            player_uuid,
            connection_id,
        }
    }
}

/// Context provided to fallback channel probe providers when a NeoForge server
/// rejects channel negotiation during Configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ChannelProbeContext {
    /// Clean upstream `host:port` of the server that rejected negotiation.
    pub server_address: String,
    /// Raw disconnect reason text/JSON received from the server.
    pub disconnect_reason: String,
    /// Channels the bridge offered during the failed negotiation attempt.
    pub offered_channels: Vec<ChannelSpec>,
}

impl ChannelProbeContext {
    /// Construct a new [`ChannelProbeContext`].
    pub fn new(
        server_address: impl Into<String>,
        disconnect_reason: impl Into<String>,
        offered_channels: Vec<ChannelSpec>,
    ) -> Self {
        Self {
            server_address: server_address.into(),
            disconnect_reason: disconnect_reason.into(),
            offered_channels,
        }
    }
}

/// Action returned by a 1-to-many Play packet filter ([`PlayPacketFilter`]).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum FilterAction {
    /// Leave the packet unchanged.
    PassThrough,
    /// Drop the packet without sending replacements.
    Drop,
    /// Replace the packet with `packets` (0, 1, or many packets) and optionally emit `replies`
    /// directly back to the opposite direction (e.g. C2S `CONTAINER_CLOSE` when dropping `OPEN_SCREEN`).
    Replace {
        packets: Vec<(i32, Vec<u8>)>,
        replies: Vec<(i32, Vec<u8>)>,
    },
}

impl FilterAction {
    /// Replace the input packet with a single `(packet_id, payload)` pair.
    pub fn replace_one(packet_id: i32, payload: Vec<u8>) -> Self {
        Self::Replace {
            packets: vec![(packet_id, payload)],
            replies: Vec::new(),
        }
    }

    /// Replace the input packet with zero, one, or more `(packet_id, payload)` pairs.
    pub fn replace_many(packets: Vec<(i32, Vec<u8>)>) -> Self {
        Self::Replace {
            packets,
            replies: Vec::new(),
        }
    }

    /// Drop the input packet while sending `replies` back to the sender peer.
    pub fn drop_with_replies(replies: Vec<(i32, Vec<u8>)>) -> Self {
        Self::Replace {
            packets: Vec::new(),
            replies,
        }
    }
}

/// Equipment slot enum matching Sunrise `EquipmentSlot` (`sunrise-core/src/equipment_slot.rs`).
///
/// The bridge converts these variants to the `minecraft:equippable` wire ordinal
/// (`mainhand=0, feet=1, legs=2, chest=3, head=4, offhand=5, body=6, saddle=7`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
#[non_exhaustive]
pub enum EquippableSlot {
    MainHand = 0,
    OffHand = 1,
    Feet = 2,
    Legs = 3,
    Chest = 4,
    Head = 5,
    Body = 6,
    Saddle = 7,
}

/// Rich item remap result returned by [`ExtendedItemMapper`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct MappedItem {
    /// Target Sunrise `26.3` (`777`) item ID.
    pub item_id: i32,
    /// Optional synthesized `ITEM_NAME` text (only applied if the item lacks `CUSTOM_NAME` and `ITEM_NAME`).
    pub item_name: Option<String>,
    /// Additional plain-text lore lines appended to `LORE` (preserving any existing lore lines).
    pub lore: Vec<String>,
    /// Optional `EQUIPPABLE` slot hint synthesized when the item does not already define one.
    pub equippable_slot: Option<EquippableSlot>,
}

impl MappedItem {
    /// Construct a new [`MappedItem`] targeting `item_id`.
    pub fn new(item_id: i32) -> Self {
        Self {
            item_id,
            item_name: None,
            lore: Vec::new(),
            equippable_slot: None,
        }
    }

    /// Attach a synthesized `ITEM_NAME` hint.
    pub fn with_item_name(mut self, name: impl Into<String>) -> Self {
        self.item_name = Some(name.into());
        self
    }

    /// Append a single lore line.
    pub fn with_lore_line(mut self, line: impl Into<String>) -> Self {
        self.lore.push(line.into());
        self
    }

    /// Append multiple lore lines.
    pub fn with_lore(mut self, lines: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.lore.extend(lines.into_iter().map(Into::into));
        self
    }

    /// Attach a synthesized `EQUIPPABLE` slot hint.
    pub fn with_equippable_slot(mut self, slot: EquippableSlot) -> Self {
        self.equippable_slot = Some(slot);
        self
    }
}

/// Context passed to [`ContextualBlockMapper`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BlockMapContext<'a> {
    /// Original `"namespace:path"` block identifier.
    pub resource_id: &'a str,
    /// Raw `767` wire block state ID.
    pub raw_state_id: u32,
    /// Zero-based state offset within the block when known from block state counting.
    pub state_offset: Option<u32>,
    /// Total state count for this block when known from block state counting.
    pub state_count: Option<u32>,
    /// Optional block-state properties (e.g. `("waterlogged", "true")`, `("facing", "north")`).
    pub properties: &'a [(String, String)],
}

/// Context passed to [`ContextualEntityMapper`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct EntityMapContext<'a> {
    /// Original `"namespace:path"` entity type identifier.
    pub resource_id: &'a str,
    /// Active session metadata when invoked during Play packet translation.
    pub session: Option<&'a SessionInfo>,
    /// Network entity ID when invoked for a specific spawned entity.
    pub entity_id: Option<i32>,
    /// Raw `767` numeric entity type ID.
    pub entity_type_767: i32,
}

/// Result returned by a [`DataComponentDecoder`] for a modded `1.21.1` wire data component.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct DecodedComponent {
    /// Exact number of wire bytes consumed from the component payload slice.
    pub consumed: usize,
    /// Zero or more translated Sunrise `26.3` (`777`) `(component_id_777, wire_bytes)` pairs.
    pub translated: Vec<(i32, Vec<u8>)>,
}

impl DecodedComponent {
    /// Consume `consumed` wire bytes without emitting any `777` component.
    pub fn skip(consumed: usize) -> Self {
        Self {
            consumed,
            translated: Vec::new(),
        }
    }

    /// Consume `consumed` wire bytes and emit a single translated `777` component.
    pub fn translate(consumed: usize, id_777: i32, bytes: Vec<u8>) -> Self {
        Self {
            consumed,
            translated: vec![(id_777, bytes)],
        }
    }

    /// Consume `consumed` wire bytes and emit multiple translated `777` components.
    pub fn translate_many(consumed: usize, translated: Vec<(i32, Vec<u8>)>) -> Self {
        Self {
            consumed,
            translated,
        }
    }
}

/// Result returned by a [`ParticleOptionDecoder`] for a modded `1.21.1` particle option payload.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct DecodedParticle {
    /// Exact number of option bytes consumed from the slice following the particle type ID.
    pub consumed: usize,
    /// Optional encoded Sunrise `26.3` (`777`) `ParticleOptions` replacement (defaults to `poof`).
    pub replacement_777: Option<Vec<u8>>,
}

impl DecodedParticle {
    /// Consume `consumed` bytes and fall back to a parameterless vanilla particle (`poof`).
    pub fn skip(consumed: usize) -> Self {
        Self {
            consumed,
            replacement_777: None,
        }
    }

    /// Consume `consumed` bytes and emit `replacement_777`.
    pub fn replace(consumed: usize, replacement_777: Vec<u8>) -> Self {
        Self {
            consumed,
            replacement_777: Some(replacement_777),
        }
    }
}

/// Strategy for translating Sunrise `777` C2S `INTERACT` into NeoForge `767` entity interaction packets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum EntityInteractMode {
    /// Emit only `767` `INTERACT` (action `0`). Default for standard mobs, villagers, and vehicles.
    Interact,
    /// Emit only `767` `INTERACT_AT` (action `2`). Default for `minecraft:armor_stand`.
    InteractAt,
    /// Emit `INTERACT_AT` (action `2`) followed by `INTERACT` (action `0`).
    Both,
}

/// Verified Sunrise `26.3` (`777`) vanilla entity type IDs commonly used as placeholders.
///
/// Note on `SET_PASSENGERS`: in Sunrise `814d486`, `Entity.couldAcceptPassenger` returns `false`
/// for [`ARMOR_STAND`], so passengers sent for modded vehicles/seats mapped to `ARMOR_STAND` will
/// not visually attach. Map rideable modded vehicles or seats to [`MINECART`] or [`OAK_BOAT`]
/// instead when passenger rendering is desired.
pub mod entity_placeholders {
    /// `minecraft:armor_stand` (`777` ID `5`). Does NOT accept passengers in `SET_PASSENGERS`.
    pub const ARMOR_STAND: i32 = 5;
    /// `minecraft:minecart` (`777` ID `86`). Accepts passengers in `SET_PASSENGERS`.
    pub const MINECART: i32 = 86;
    /// `minecraft:oak_boat` (`777` ID `90`). Accepts passengers in `SET_PASSENGERS`.
    pub const OAK_BOAT: i32 = 90;
}

/// Bundle of optional session lifecycle hooks for a bridged NeoForge connection.
#[derive(Default, Clone)]
#[non_exhaustive]
pub struct SessionLifecycleHooks {
    pub on_connect: Option<SessionHook>,
    pub on_disconnect: Option<SessionHook>,
    pub on_respawn: Option<SessionHook>,
    pub on_start_configuration: Option<SessionHook>,
}

/// Result of comparing or loading a runtime Sunrise `registries.json` against compiled tables.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RegistrySyncReport {
    /// Number of recognized built-in registries inspected.
    pub registries_checked: usize,
    /// Total number of entries whose runtime `protocol_id` differed from the static table.
    pub drifted_entries: usize,
    /// Up to 32 sample descriptions of drifted entries.
    pub drift_samples: Vec<String>,
}

pub type PayloadHandler =
    Arc<dyn Fn(&SessionInfo, &[u8], &mut PayloadReply) -> PayloadAction + Send + Sync + 'static>;
pub type PacketFilter = Arc<dyn Fn(&SessionInfo, &[u8]) -> Option<Vec<u8>> + Send + Sync + 'static>;
pub type PlayPacketFilter =
    Arc<dyn Fn(&SessionInfo, &[u8]) -> FilterAction + Send + Sync + 'static>;
pub type BlockMapper = Arc<dyn Fn(&str) -> Option<u32> + Send + Sync + 'static>;
pub type ContextualBlockMapper =
    Arc<dyn Fn(&BlockMapContext<'_>) -> Option<u32> + Send + Sync + 'static>;
pub type BlockStateCounter = Arc<dyn Fn(&str) -> Option<u32> + Send + Sync + 'static>;
pub type ItemMapper = Arc<dyn Fn(&str) -> Option<i32> + Send + Sync + 'static>;
pub type ExtendedItemMapper = Arc<dyn Fn(&str) -> Option<MappedItem> + Send + Sync + 'static>;
pub type EntityMapper = Arc<dyn Fn(&str) -> Option<i32> + Send + Sync + 'static>;
pub type ContextualEntityMapper =
    Arc<dyn Fn(&EntityMapContext<'_>) -> Option<i32> + Send + Sync + 'static>;
pub type DataComponentDecoder =
    Arc<dyn Fn(&str, &[u8]) -> Option<DecodedComponent> + Send + Sync + 'static>;
pub type ParticleOptionDecoder =
    Arc<dyn Fn(&str, &[u8]) -> Option<DecodedParticle> + Send + Sync + 'static>;
pub type CommandArgumentSkipper =
    Arc<dyn Fn(&str, &[u8]) -> Option<usize> + Send + Sync + 'static>;
pub type EntityInteractModeResolver =
    Arc<dyn Fn(&str) -> Option<EntityInteractMode> + Send + Sync + 'static>;
pub type ChannelProbeProvider =
    Arc<dyn Fn(&ChannelProbeContext) -> Vec<ChannelSpec> + Send + Sync + 'static>;
pub type SessionHook = Arc<dyn Fn(&SessionInfo) + Send + Sync + 'static>;
pub type ServerMatcher = Arc<dyn Fn(&str) -> Option<String> + Send + Sync + 'static>;

#[derive(Clone)]
pub(crate) struct RegisteredChannel {
    pub spec: ChannelSpec,
    pub handler: PayloadHandler,
}

#[derive(Clone)]
enum RegisteredPacketFilter {
    Legacy(PacketFilter),
    Multi(PlayPacketFilter),
}

/// Output of running registered 1-to-1 and 1-to-many Play packet filters over one packet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FilteredPackets {
    pub packets: Vec<(i32, Vec<u8>)>,
    pub replies: Vec<(i32, Vec<u8>)>,
}

/// Result of resolving an item identifier through extended and legacy mappers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ItemMapResolution {
    pub item: MappedItem,
    pub via_fallback: bool,
}

/// Thread-safe registry holding all registered channels, mappers, decoder hooks,
/// fallback providers, server matchers, and session lifecycle hooks.
#[derive(Default)]
pub(crate) struct BridgeRegistry {
    config_channels: BTreeMap<String, RegisteredChannel>,
    play_channels: BTreeMap<String, RegisteredChannel>,
    clientbound_filters: BTreeMap<i32, Vec<RegisteredPacketFilter>>,
    serverbound_filters: BTreeMap<i32, Vec<RegisteredPacketFilter>>,
    block_mappers: BTreeMap<String, Vec<BlockMapper>>,
    contextual_block_mappers: BTreeMap<String, Vec<ContextualBlockMapper>>,
    block_state_counters: BTreeMap<String, Vec<BlockStateCounter>>,
    item_mappers: BTreeMap<String, Vec<ItemMapper>>,
    extended_item_mappers: BTreeMap<String, Vec<ExtendedItemMapper>>,
    entity_mappers: BTreeMap<String, Vec<EntityMapper>>,
    contextual_entity_mappers: BTreeMap<String, Vec<ContextualEntityMapper>>,
    fallback_block_mappers: Vec<BlockMapper>,
    fallback_contextual_block_mappers: Vec<ContextualBlockMapper>,
    fallback_item_mappers: Vec<ItemMapper>,
    fallback_extended_item_mappers: Vec<ExtendedItemMapper>,
    fallback_entity_mappers: Vec<EntityMapper>,
    fallback_contextual_entity_mappers: Vec<ContextualEntityMapper>,
    data_component_decoders: BTreeMap<String, Vec<DataComponentDecoder>>,
    fallback_data_component_decoders: Vec<DataComponentDecoder>,
    particle_option_decoders: BTreeMap<String, Vec<ParticleOptionDecoder>>,
    fallback_particle_option_decoders: Vec<ParticleOptionDecoder>,
    command_argument_skippers: BTreeMap<String, Vec<CommandArgumentSkipper>>,
    fallback_command_argument_skippers: Vec<CommandArgumentSkipper>,
    entity_interact_modes: BTreeMap<String, Vec<EntityInteractModeResolver>>,
    fallback_entity_interact_modes: Vec<EntityInteractModeResolver>,
    channel_probe_providers: Vec<ChannelProbeProvider>,
    session_connect_hooks: Vec<SessionHook>,
    session_disconnect_hooks: Vec<SessionHook>,
    session_respawn_hooks: Vec<SessionHook>,
    session_reconfigure_hooks: Vec<SessionHook>,
    server_matchers: Vec<ServerMatcher>,
}

impl BridgeRegistry {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn register_config_channel(&mut self, spec: ChannelSpec, handler: PayloadHandler) {
        self.config_channels
            .insert(spec.id.clone(), RegisteredChannel { spec, handler });
    }

    pub(crate) fn register_play_channel(&mut self, spec: ChannelSpec, handler: PayloadHandler) {
        self.play_channels
            .insert(spec.id.clone(), RegisteredChannel { spec, handler });
    }

    pub(crate) fn register_clientbound_play_filter(&mut self, id: i32, filter: PacketFilter) {
        self.clientbound_filters
            .entry(id)
            .or_default()
            .push(RegisteredPacketFilter::Legacy(filter));
    }

    pub(crate) fn register_clientbound_play_packet_filter(
        &mut self,
        id: i32,
        filter: PlayPacketFilter,
    ) {
        self.clientbound_filters
            .entry(id)
            .or_default()
            .push(RegisteredPacketFilter::Multi(filter));
    }

    pub(crate) fn register_serverbound_play_filter(&mut self, id: i32, filter: PacketFilter) {
        self.serverbound_filters
            .entry(id)
            .or_default()
            .push(RegisteredPacketFilter::Legacy(filter));
    }

    pub(crate) fn register_serverbound_play_packet_filter(
        &mut self,
        id: i32,
        filter: PlayPacketFilter,
    ) {
        self.serverbound_filters
            .entry(id)
            .or_default()
            .push(RegisteredPacketFilter::Multi(filter));
    }

    /// Run legacy and 1-to-many filters for a clientbound `767` Play packet.
    pub(crate) fn filter_clientbound_play_packets(
        &self,
        packet_id: i32,
        session: &SessionInfo,
        payload: &[u8],
    ) -> Option<FilteredPackets> {
        let filters = self.clientbound_filters.get(&packet_id)?;
        Some(run_filters_multi(filters, packet_id, session, payload))
    }

    /// Run legacy and 1-to-many filters for a serverbound `767` Play packet.
    pub(crate) fn filter_serverbound_play_packets(
        &self,
        packet_id: i32,
        session: &SessionInfo,
        payload: &[u8],
    ) -> Option<FilteredPackets> {
        let filters = self.serverbound_filters.get(&packet_id)?;
        Some(run_filters_multi(filters, packet_id, session, payload))
    }

    pub(crate) fn register_block_mapper(&mut self, namespace: String, mapper: BlockMapper) {
        self.block_mappers
            .entry(namespace)
            .or_default()
            .push(mapper);
    }

    pub(crate) fn register_contextual_block_mapper(
        &mut self,
        namespace: String,
        mapper: ContextualBlockMapper,
    ) {
        self.contextual_block_mappers
            .entry(namespace)
            .or_default()
            .push(mapper);
    }

    pub(crate) fn register_block_state_counter(
        &mut self,
        namespace: String,
        counter: BlockStateCounter,
    ) {
        self.block_state_counters
            .entry(namespace)
            .or_default()
            .push(counter);
    }

    pub(crate) fn register_item_mapper(&mut self, namespace: String, mapper: ItemMapper) {
        self.item_mappers
            .entry(namespace)
            .or_default()
            .push(mapper);
    }

    pub(crate) fn register_extended_item_mapper(
        &mut self,
        namespace: String,
        mapper: ExtendedItemMapper,
    ) {
        self.extended_item_mappers
            .entry(namespace)
            .or_default()
            .push(mapper);
    }

    pub(crate) fn register_entity_mapper(&mut self, namespace: String, mapper: EntityMapper) {
        self.entity_mappers
            .entry(namespace)
            .or_default()
            .push(mapper);
    }

    pub(crate) fn register_contextual_entity_mapper(
        &mut self,
        namespace: String,
        mapper: ContextualEntityMapper,
    ) {
        self.contextual_entity_mappers
            .entry(namespace)
            .or_default()
            .push(mapper);
    }

    pub(crate) fn register_fallback_block_mapper(&mut self, mapper: BlockMapper) {
        self.fallback_block_mappers.push(mapper);
    }

    pub(crate) fn register_fallback_contextual_block_mapper(
        &mut self,
        mapper: ContextualBlockMapper,
    ) {
        self.fallback_contextual_block_mappers.push(mapper);
    }

    pub(crate) fn register_fallback_item_mapper(&mut self, mapper: ItemMapper) {
        self.fallback_item_mappers.push(mapper);
    }

    pub(crate) fn register_fallback_extended_item_mapper(&mut self, mapper: ExtendedItemMapper) {
        self.fallback_extended_item_mappers.push(mapper);
    }

    pub(crate) fn register_fallback_entity_mapper(&mut self, mapper: EntityMapper) {
        self.fallback_entity_mappers.push(mapper);
    }

    pub(crate) fn register_fallback_contextual_entity_mapper(
        &mut self,
        mapper: ContextualEntityMapper,
    ) {
        self.fallback_contextual_entity_mappers.push(mapper);
    }

    pub(crate) fn register_data_component_decoder(
        &mut self,
        namespace: String,
        decoder: DataComponentDecoder,
    ) {
        self.data_component_decoders
            .entry(namespace)
            .or_default()
            .push(decoder);
    }

    pub(crate) fn register_fallback_data_component_decoder(
        &mut self,
        decoder: DataComponentDecoder,
    ) {
        self.fallback_data_component_decoders.push(decoder);
    }

    pub(crate) fn register_particle_option_decoder(
        &mut self,
        namespace: String,
        decoder: ParticleOptionDecoder,
    ) {
        self.particle_option_decoders
            .entry(namespace)
            .or_default()
            .push(decoder);
    }

    pub(crate) fn register_fallback_particle_option_decoder(
        &mut self,
        decoder: ParticleOptionDecoder,
    ) {
        self.fallback_particle_option_decoders.push(decoder);
    }

    pub(crate) fn register_command_argument_skipper(
        &mut self,
        namespace: String,
        skipper: CommandArgumentSkipper,
    ) {
        self.command_argument_skippers
            .entry(namespace)
            .or_default()
            .push(skipper);
    }

    pub(crate) fn register_fallback_command_argument_skipper(
        &mut self,
        skipper: CommandArgumentSkipper,
    ) {
        self.fallback_command_argument_skippers.push(skipper);
    }

    pub(crate) fn register_entity_interact_mode(
        &mut self,
        namespace: String,
        resolver: EntityInteractModeResolver,
    ) {
        self.entity_interact_modes
            .entry(namespace)
            .or_default()
            .push(resolver);
    }

    pub(crate) fn register_fallback_entity_interact_mode(
        &mut self,
        resolver: EntityInteractModeResolver,
    ) {
        self.fallback_entity_interact_modes.push(resolver);
    }

    pub(crate) fn register_channel_probe_provider(&mut self, provider: ChannelProbeProvider) {
        self.channel_probe_providers.push(provider);
    }

    pub(crate) fn register_session_hooks(
        &mut self,
        on_connect: SessionHook,
        on_disconnect: SessionHook,
    ) {
        self.session_connect_hooks.push(on_connect);
        self.session_disconnect_hooks.push(on_disconnect);
    }

    pub(crate) fn register_session_respawn_hook(&mut self, hook: SessionHook) {
        self.session_respawn_hooks.push(hook);
    }

    pub(crate) fn register_session_reconfigure_hook(&mut self, hook: SessionHook) {
        self.session_reconfigure_hooks.push(hook);
    }

    pub(crate) fn register_session_lifecycle_hooks(&mut self, hooks: SessionLifecycleHooks) {
        if let Some(h) = hooks.on_connect {
            self.session_connect_hooks.push(h);
        }
        if let Some(h) = hooks.on_disconnect {
            self.session_disconnect_hooks.push(h);
        }
        if let Some(h) = hooks.on_respawn {
            self.session_respawn_hooks.push(h);
        }
        if let Some(h) = hooks.on_start_configuration {
            self.session_reconfigure_hooks.push(h);
        }
    }

    pub(crate) fn register_server_matcher(&mut self, matcher: ServerMatcher) {
        self.server_matchers.push(matcher);
    }

    pub(crate) fn config_channel_specs(&self) -> Vec<ChannelSpec> {
        self.config_channels
            .values()
            .map(|entry| entry.spec.clone())
            .collect()
    }

    pub(crate) fn play_channel_specs(&self) -> Vec<ChannelSpec> {
        self.play_channels
            .values()
            .map(|entry| entry.spec.clone())
            .collect()
    }

    pub(crate) fn dispatch_config_payload(
        &self,
        channel: &str,
        session: &SessionInfo,
        data: &[u8],
        reply: &mut PayloadReply,
    ) -> Option<PayloadAction> {
        let entry = self.config_channels.get(channel)?;
        Some((entry.handler)(session, data, reply))
    }

    pub(crate) fn dispatch_play_payload(
        &self,
        channel: &str,
        session: &SessionInfo,
        data: &[u8],
        reply: &mut PayloadReply,
    ) -> Option<PayloadAction> {
        let entry = self.play_channels.get(channel)?;
        Some((entry.handler)(session, data, reply))
    }

    /// Resolve a modded block identifier (`"namespace:path"`) through namespace-specific
    /// mappers first, falling back to registered fallback mappers only if none claim it.
    #[cfg(test)]
    pub(crate) fn map_block(&self, resource_id: &str) -> Option<u32> {
        let ctx = BlockMapContext {
            resource_id,
            raw_state_id: 0,
            state_offset: None,
            state_count: None,
            properties: &[],
        };
        self.map_block_with_context(&ctx)
    }

    /// Resolve a modded block using contextual metadata:
    /// namespace contextual -> namespace legacy -> fallback contextual -> fallback legacy.
    pub(crate) fn map_block_with_context(&self, ctx: &BlockMapContext<'_>) -> Option<u32> {
        if let Some((ns, _)) = ctx.resource_id.split_once(':') {
            if let Some(mappers) = self.contextual_block_mappers.get(ns) {
                for mapper in mappers {
                    if let Some(mapped) = mapper(ctx) {
                        return Some(mapped);
                    }
                }
            }
            if let Some(mappers) = self.block_mappers.get(ns) {
                for mapper in mappers {
                    if let Some(mapped) = mapper(ctx.resource_id) {
                        return Some(mapped);
                    }
                }
            }
        }
        for fallback in &self.fallback_contextual_block_mappers {
            if let Some(mapped) = fallback(ctx) {
                return Some(mapped);
            }
        }
        for fallback in &self.fallback_block_mappers {
            if let Some(mapped) = fallback(ctx.resource_id) {
                return Some(mapped);
            }
        }
        None
    }

    /// How many block states a modded block (`"namespace:path"`) has on the server, from the
    /// first counter of its namespace that knows the block.
    pub(crate) fn count_block_states(&self, resource_id: &str) -> Option<u32> {
        let (ns, _) = resource_id.split_once(':')?;
        self.block_state_counters
            .get(ns)?
            .iter()
            .find_map(|counter| counter(resource_id))
    }

    /// Resolve a modded item identifier with full metadata and whether it came from a fallback mapper:
    /// namespace extended -> namespace legacy -> fallback extended -> fallback legacy.
    pub(crate) fn map_item_detailed(&self, resource_id: &str) -> Option<ItemMapResolution> {
        if let Some((ns, _)) = resource_id.split_once(':') {
            if let Some(mappers) = self.extended_item_mappers.get(ns) {
                for mapper in mappers {
                    if let Some(item) = mapper(resource_id) {
                        return Some(ItemMapResolution {
                            item,
                            via_fallback: false,
                        });
                    }
                }
            }
            if let Some(mappers) = self.item_mappers.get(ns) {
                for mapper in mappers {
                    if let Some(item_id) = mapper(resource_id) {
                        return Some(ItemMapResolution {
                            item: MappedItem::new(item_id),
                            via_fallback: false,
                        });
                    }
                }
            }
        }
        for fallback in &self.fallback_extended_item_mappers {
            if let Some(item) = fallback(resource_id) {
                return Some(ItemMapResolution {
                    item,
                    via_fallback: true,
                });
            }
        }
        for fallback in &self.fallback_item_mappers {
            if let Some(item_id) = fallback(resource_id) {
                return Some(ItemMapResolution {
                    item: MappedItem::new(item_id),
                    via_fallback: true,
                });
            }
        }
        None
    }

    /// Resolve a modded item identifier (`"namespace:path"`) through namespace-specific
    /// mappers first, falling back to registered fallback mappers only if none claim it.
    #[cfg(test)]
    pub(crate) fn map_item(&self, resource_id: &str) -> Option<i32> {
        self.map_item_detailed(resource_id)
            .map(|res| res.item.item_id)
    }

    /// Resolve a modded entity identifier (`"namespace:path"`) through namespace-specific
    /// mappers first, falling back to registered fallback mappers only if none claim it.
    #[cfg(test)]
    pub(crate) fn map_entity(&self, resource_id: &str) -> Option<i32> {
        let ctx = EntityMapContext {
            resource_id,
            session: None,
            entity_id: None,
            entity_type_767: 0,
        };
        self.map_entity_with_context(&ctx)
    }

    /// Resolve a modded entity using contextual metadata:
    /// namespace contextual -> namespace legacy -> fallback contextual -> fallback legacy.
    pub(crate) fn map_entity_with_context(&self, ctx: &EntityMapContext<'_>) -> Option<i32> {
        if let Some((ns, _)) = ctx.resource_id.split_once(':') {
            if let Some(mappers) = self.contextual_entity_mappers.get(ns) {
                for mapper in mappers {
                    if let Some(mapped) = mapper(ctx) {
                        return Some(mapped);
                    }
                }
            }
            if let Some(mappers) = self.entity_mappers.get(ns) {
                for mapper in mappers {
                    if let Some(mapped) = mapper(ctx.resource_id) {
                        return Some(mapped);
                    }
                }
            }
        }
        for fallback in &self.fallback_contextual_entity_mappers {
            if let Some(mapped) = fallback(ctx) {
                return Some(mapped);
            }
        }
        for fallback in &self.fallback_entity_mappers {
            if let Some(mapped) = fallback(ctx.resource_id) {
                return Some(mapped);
            }
        }
        None
    }

    /// Decode or skip a modded `1.21.1` data component payload by `"namespace:path"`.
    pub(crate) fn decode_data_component(
        &self,
        resource_id: &str,
        remaining: &[u8],
    ) -> Option<DecodedComponent> {
        if let Some((ns, _)) = resource_id.split_once(':') {
            if let Some(decoders) = self.data_component_decoders.get(ns) {
                for decoder in decoders {
                    if let Some(decoded) = decoder(resource_id, remaining) {
                        return Some(decoded);
                    }
                }
            }
        }
        for fallback in &self.fallback_data_component_decoders {
            if let Some(decoded) = fallback(resource_id, remaining) {
                return Some(decoded);
            }
        }
        None
    }

    /// Decode or skip a modded `1.21.1` particle option payload by `"namespace:path"`.
    pub(crate) fn decode_particle_option(
        &self,
        resource_id: &str,
        remaining: &[u8],
    ) -> Option<DecodedParticle> {
        if let Some((ns, _)) = resource_id.split_once(':') {
            if let Some(decoders) = self.particle_option_decoders.get(ns) {
                for decoder in decoders {
                    if let Some(decoded) = decoder(resource_id, remaining) {
                        return Some(decoded);
                    }
                }
            }
        }
        for fallback in &self.fallback_particle_option_decoders {
            if let Some(decoded) = fallback(resource_id, remaining) {
                return Some(decoded);
            }
        }
        None
    }

    /// Skip the property bytes of a modded `1.21.1` Brigadier command argument parser.
    pub(crate) fn skip_command_argument(
        &self,
        resource_id: &str,
        remaining: &[u8],
    ) -> Option<usize> {
        if let Some((ns, _)) = resource_id.split_once(':') {
            if let Some(skippers) = self.command_argument_skippers.get(ns) {
                for skipper in skippers {
                    if let Some(consumed) = skipper(resource_id, remaining) {
                        return Some(consumed);
                    }
                }
            }
        }
        for fallback in &self.fallback_command_argument_skippers {
            if let Some(consumed) = fallback(resource_id, remaining) {
                return Some(consumed);
            }
        }
        None
    }

    /// Resolve how C2S `INTERACT` should be emitted for `resource_id`.
    pub(crate) fn resolve_entity_interact_mode(
        &self,
        resource_id: &str,
    ) -> Option<EntityInteractMode> {
        if let Some((ns, _)) = resource_id.split_once(':') {
            if let Some(resolvers) = self.entity_interact_modes.get(ns) {
                for resolver in resolvers {
                    if let Some(mode) = resolver(resource_id) {
                        return Some(mode);
                    }
                }
            }
        }
        for fallback in &self.fallback_entity_interact_modes {
            if let Some(mode) = fallback(resource_id) {
                return Some(mode);
            }
        }
        None
    }

    /// Query all registered fallback channel probe providers after a negotiation rejection,
    /// deduplicating returned channels by `id` while preserving provider registration order.
    pub(crate) fn probe_channels(&self, ctx: &ChannelProbeContext) -> Vec<ChannelSpec> {
        let mut out = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for provider in &self.channel_probe_providers {
            for spec in provider(ctx) {
                if seen.insert(spec.id.clone()) {
                    out.push(spec);
                }
            }
        }
        out
    }

    pub(crate) fn match_server(&self, raw_address: &str) -> Option<String> {
        for matcher in &self.server_matchers {
            if let Some(upstream) = matcher(raw_address) {
                return Some(upstream);
            }
        }
        None
    }

    pub(crate) fn connect_hooks(&self) -> Vec<SessionHook> {
        self.session_connect_hooks.clone()
    }

    pub(crate) fn disconnect_hooks(&self) -> Vec<SessionHook> {
        self.session_disconnect_hooks.clone()
    }

    pub(crate) fn respawn_hooks(&self) -> Vec<SessionHook> {
        self.session_respawn_hooks.clone()
    }

    pub(crate) fn start_configuration_hooks(&self) -> Vec<SessionHook> {
        self.session_reconfigure_hooks.clone()
    }

    #[cfg(test)]
    pub(crate) fn fire_on_connect(&self, session: &SessionInfo) {
        for hook in &self.session_connect_hooks {
            hook(session);
        }
    }

    #[cfg(test)]
    pub(crate) fn fire_on_disconnect(&self, session: &SessionInfo) {
        for hook in &self.session_disconnect_hooks {
            hook(session);
        }
    }

    #[cfg(test)]
    pub(crate) fn fire_on_respawn(&self, session: &SessionInfo) {
        for hook in &self.session_respawn_hooks {
            hook(session);
        }
    }

    #[cfg(test)]
    pub(crate) fn fire_on_start_configuration(&self, session: &SessionInfo) {
        for hook in &self.session_reconfigure_hooks {
            hook(session);
        }
    }
}

/// Each filter runs in registration order over all current packets matching `target_id`.
fn run_filters_multi(
    filters: &[RegisteredPacketFilter],
    target_id: i32,
    session: &SessionInfo,
    payload: &[u8],
) -> FilteredPackets {
    let mut packets = vec![(target_id, payload.to_vec())];
    let mut replies = Vec::new();
    for filter in filters {
        let mut next_packets = Vec::with_capacity(packets.len());
        for (pkt_id, pkt_payload) in packets {
            if pkt_id != target_id {
                next_packets.push((pkt_id, pkt_payload));
                continue;
            }
            match filter {
                RegisteredPacketFilter::Legacy(f) => {
                    if let Some(replaced) = f(session, &pkt_payload) {
                        next_packets.push((pkt_id, replaced));
                    } else {
                        next_packets.push((pkt_id, pkt_payload));
                    }
                }
                RegisteredPacketFilter::Multi(f) => match f(session, &pkt_payload) {
                    FilterAction::PassThrough => next_packets.push((pkt_id, pkt_payload)),
                    FilterAction::Drop => {}
                    FilterAction::Replace {
                        packets: repl,
                        replies: rep,
                    } => {
                        next_packets.extend(repl);
                        replies.extend(rep);
                    }
                },
            }
        }
        packets = next_packets;
    }
    FilteredPackets { packets, replies }
}

static REGISTRY: OnceLock<RwLock<BridgeRegistry>> = OnceLock::new();

pub(crate) fn global_registry() -> &'static RwLock<BridgeRegistry> {
    REGISTRY.get_or_init(|| RwLock::new(BridgeRegistry::new()))
}

/// Register a NeoForge Configuration-phase custom channel and its payload handler.
pub fn register_config_channel<F>(spec: ChannelSpec, handler: F)
where
    F: Fn(&SessionInfo, &[u8], &mut PayloadReply) -> PayloadAction + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_config_channel(spec, Arc::new(handler));
    }
}

/// Register a NeoForge Play-phase custom channel and its payload handler.
pub fn register_play_channel<F>(spec: ChannelSpec, handler: F)
where
    F: Fn(&SessionInfo, &[u8], &mut PayloadReply) -> PayloadAction + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_play_channel(spec, Arc::new(handler));
    }
}

/// Register a filter for one clientbound vanilla Play packet, by its 1.21.1 (767) packet ID.
///
/// The filter sees the 767 payload as the server sent it, before the bridge translates it, so it
/// also sees fields that a mod on the server added. Return `Some` to replace the payload (still in
/// the 767 format) or `None` to leave it. Filters run on the connection's network thread, in
/// registration order, and must not register anything themselves.
///
/// Phase-control `START_CONFIGURATION` packets bypass filters and cannot be dropped, altered, or
/// synthesized by filters on other packet IDs.
pub fn register_clientbound_play_filter<F>(packet_id: i32, filter: F)
where
    F: Fn(&SessionInfo, &[u8]) -> Option<Vec<u8>> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_clientbound_play_filter(packet_id, Arc::new(filter));
    }
}

/// Register a 1-to-many filter for one clientbound vanilla Play packet (`767` ID).
///
/// Returning [`FilterAction::Replace`] can emit zero, one, or more packets to translate and
/// optional C2S `replies` sent back to the server. Phase-control `START_CONFIGURATION` packets
/// bypass filters and cannot be dropped or synthesized; server-received `RESPAWN` still fires
/// respawn hooks even if dropped, while filter-synthesized `RESPAWN` packets do not.
pub fn register_clientbound_play_packet_filter<F>(packet_id: i32, filter: F)
where
    F: Fn(&SessionInfo, &[u8]) -> FilterAction + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_clientbound_play_packet_filter(packet_id, Arc::new(filter));
    }
}

/// Register a filter for one serverbound vanilla Play packet, by its 1.21.1 (767) packet ID.
///
/// The filter sees the 767 payload after the bridge has translated it, just before it is sent.
/// Phase-control `CONFIGURATION_ACKNOWLEDGED` packets bypass filters so the client/server
/// state transition stays synchronized. Otherwise it works like [`register_clientbound_play_filter`].
pub fn register_serverbound_play_filter<F>(packet_id: i32, filter: F)
where
    F: Fn(&SessionInfo, &[u8]) -> Option<Vec<u8>> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_serverbound_play_filter(packet_id, Arc::new(filter));
    }
}

/// Register a 1-to-many filter for one serverbound vanilla Play packet (`767` ID).
///
/// Phase-control `CONFIGURATION_ACKNOWLEDGED` packets bypass filters so the client/server
/// state transition stays synchronized.
pub fn register_serverbound_play_packet_filter<F>(packet_id: i32, filter: F)
where
    F: Fn(&SessionInfo, &[u8]) -> FilterAction + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_serverbound_play_packet_filter(packet_id, Arc::new(filter));
    }
}

/// Register a namespace-scoped block mapper (`"namespace:block"` -> Sunrise 26.3 block state ID).
pub fn register_block_mapper<F>(namespace: impl Into<String>, mapper: F)
where
    F: Fn(&str) -> Option<u32> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_block_mapper(namespace.into(), Arc::new(mapper));
    }
}

/// Register a namespace-scoped contextual block mapper receiving [`BlockMapContext`].
pub fn register_contextual_block_mapper<F>(namespace: impl Into<String>, mapper: F)
where
    F: Fn(&BlockMapContext<'_>) -> Option<u32> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_contextual_block_mapper(namespace.into(), Arc::new(mapper));
    }
}

/// Register a namespace-scoped block state counter (`"namespace:block"` -> number of block states
/// the block has on the 1.21.1 server, the product of the sizes of its properties).
///
/// NeoForge numbers block states block by block in registry order, but only sends the names of the
/// blocks. A block that no counter knows is taken to have one state. If it has more, the names of
/// all modded blocks after it are wrong, so count every block of the namespace.
pub fn register_block_state_counter<F>(namespace: impl Into<String>, counter: F)
where
    F: Fn(&str) -> Option<u32> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_block_state_counter(namespace.into(), Arc::new(counter));
    }
}

/// Register a namespace-scoped item mapper (`"namespace:item"` -> Sunrise 26.3 item ID).
pub fn register_item_mapper<F>(namespace: impl Into<String>, mapper: F)
where
    F: Fn(&str) -> Option<i32> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_item_mapper(namespace.into(), Arc::new(mapper));
    }
}

/// Register a namespace-scoped extended item mapper returning [`MappedItem`].
pub fn register_extended_item_mapper<F>(namespace: impl Into<String>, mapper: F)
where
    F: Fn(&str) -> Option<MappedItem> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_extended_item_mapper(namespace.into(), Arc::new(mapper));
    }
}

/// Register a namespace-scoped entity mapper (`"namespace:entity"` -> Sunrise 26.3 entity type ID).
pub fn register_entity_mapper<F>(namespace: impl Into<String>, mapper: F)
where
    F: Fn(&str) -> Option<i32> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_entity_mapper(namespace.into(), Arc::new(mapper));
    }
}

/// Register a namespace-scoped contextual entity mapper receiving [`EntityMapContext`].
pub fn register_contextual_entity_mapper<F>(namespace: impl Into<String>, mapper: F)
where
    F: Fn(&EntityMapContext<'_>) -> Option<i32> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_contextual_entity_mapper(namespace.into(), Arc::new(mapper));
    }
}

/// Register a namespace-scoped `1.21.1` data-component decoder/skipper hook.
pub fn register_data_component_decoder<F>(namespace: impl Into<String>, decoder: F)
where
    F: Fn(&str, &[u8]) -> Option<DecodedComponent> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_data_component_decoder(namespace.into(), Arc::new(decoder));
    }
}

/// Register a fallback `1.21.1` data-component decoder/skipper hook.
pub fn register_fallback_data_component_decoder<F>(decoder: F)
where
    F: Fn(&str, &[u8]) -> Option<DecodedComponent> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_fallback_data_component_decoder(Arc::new(decoder));
    }
}

/// Register a namespace-scoped `1.21.1` particle-option decoder/skipper hook.
pub fn register_particle_option_decoder<F>(namespace: impl Into<String>, decoder: F)
where
    F: Fn(&str, &[u8]) -> Option<DecodedParticle> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_particle_option_decoder(namespace.into(), Arc::new(decoder));
    }
}

/// Register a fallback `1.21.1` particle-option decoder/skipper hook.
pub fn register_fallback_particle_option_decoder<F>(decoder: F)
where
    F: Fn(&str, &[u8]) -> Option<DecodedParticle> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_fallback_particle_option_decoder(Arc::new(decoder));
    }
}

/// Register a namespace-scoped `1.21.1` Brigadier command-argument property skipper hook.
pub fn register_command_argument_skipper<F>(namespace: impl Into<String>, skipper: F)
where
    F: Fn(&str, &[u8]) -> Option<usize> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_command_argument_skipper(namespace.into(), Arc::new(skipper));
    }
}

/// Register a fallback `1.21.1` Brigadier command-argument property skipper hook.
pub fn register_fallback_command_argument_skipper<F>(skipper: F)
where
    F: Fn(&str, &[u8]) -> Option<usize> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_fallback_command_argument_skipper(Arc::new(skipper));
    }
}

/// Register a namespace-scoped resolver controlling C2S `INTERACT` vs `INTERACT_AT` emission.
pub fn register_entity_interact_mode<F>(namespace: impl Into<String>, resolver: F)
where
    F: Fn(&str) -> Option<EntityInteractMode> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_entity_interact_mode(namespace.into(), Arc::new(resolver));
    }
}

/// Register a fallback resolver controlling C2S `INTERACT` vs `INTERACT_AT` emission.
pub fn register_fallback_entity_interact_mode<F>(resolver: F)
where
    F: Fn(&str) -> Option<EntityInteractMode> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_fallback_entity_interact_mode(Arc::new(resolver));
    }
}

/// Register a fallback channel probe provider invoked when a server rejects NeoForge
/// channel negotiation with missing/mismatched channels.
pub fn register_channel_probe_provider<F>(provider: F)
where
    F: Fn(&ChannelProbeContext) -> Vec<ChannelSpec> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_channel_probe_provider(Arc::new(provider));
    }
}

/// Register a fallback block mapper invoked only when no namespace-specific mapper claims
/// an unknown modded block identifier.
pub fn register_fallback_block_mapper<F>(mapper: F)
where
    F: Fn(&str) -> Option<u32> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_fallback_block_mapper(Arc::new(mapper));
    }
}

/// Register a fallback contextual block mapper receiving [`BlockMapContext`].
pub fn register_fallback_contextual_block_mapper<F>(mapper: F)
where
    F: Fn(&BlockMapContext<'_>) -> Option<u32> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_fallback_contextual_block_mapper(Arc::new(mapper));
    }
}

/// Register a fallback item mapper invoked only when no namespace-specific mapper claims
/// an unknown modded item identifier.
pub fn register_fallback_item_mapper<F>(mapper: F)
where
    F: Fn(&str) -> Option<i32> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_fallback_item_mapper(Arc::new(mapper));
    }
}

/// Register a fallback extended item mapper returning [`MappedItem`].
pub fn register_fallback_extended_item_mapper<F>(mapper: F)
where
    F: Fn(&str) -> Option<MappedItem> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_fallback_extended_item_mapper(Arc::new(mapper));
    }
}

/// Register a fallback entity mapper invoked only when no namespace-specific mapper claims
/// an unknown modded entity identifier.
pub fn register_fallback_entity_mapper<F>(mapper: F)
where
    F: Fn(&str) -> Option<i32> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_fallback_entity_mapper(Arc::new(mapper));
    }
}

/// Register a fallback contextual entity mapper receiving [`EntityMapContext`].
pub fn register_fallback_contextual_entity_mapper<F>(mapper: F)
where
    F: Fn(&EntityMapContext<'_>) -> Option<i32> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_fallback_contextual_entity_mapper(Arc::new(mapper));
    }
}

/// Register session lifecycle callbacks fired when a bridged NeoForge session connects
/// (enters Play) and disconnects.
pub fn register_session_hooks<C, D>(on_connect: C, on_disconnect: D)
where
    C: Fn(&SessionInfo) + Send + Sync + 'static,
    D: Fn(&SessionInfo) + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_session_hooks(Arc::new(on_connect), Arc::new(on_disconnect));
    }
}

/// Register a callback fired whenever the server sends Play `RESPAWN` (after translation
/// succeeds), even if a clientbound filter drops the packet. It does not fire for synthetic
/// `RESPAWN` packets emitted by a filter on another packet ID.
///
/// Invoked outside the registry and translator locks, so callbacks may safely call `register_*`.
pub fn register_session_respawn_hook<F>(hook: F)
where
    F: Fn(&SessionInfo) + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_session_respawn_hook(Arc::new(hook));
    }
}

/// Register a callback fired whenever the server sends Play `START_CONFIGURATION` (reconfigure).
///
/// Invoked outside the registry and translator locks, so callbacks may safely call `register_*`.
pub fn register_session_reconfigure_hook<F>(hook: F)
where
    F: Fn(&SessionInfo) + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_session_reconfigure_hook(Arc::new(hook));
    }
}

/// Register a bundle of optional session lifecycle hooks (`on_connect`, `on_disconnect`,
/// `on_respawn`, `on_start_configuration`).
///
/// All lifecycle callbacks run outside the registry and translator locks.
pub fn register_session_lifecycle_hooks(hooks: SessionLifecycleHooks) {
    if let Ok(mut guard) = global_registry().write() {
        guard.register_session_lifecycle_hooks(hooks);
    }
}

/// Register a custom server address matcher. Return `Some("host:port")` to intercept
/// and proxy the connection through the bridge, or `None` to leave it untouched.
pub fn register_server_matcher<F>(matcher: F)
where
    F: Fn(&str) -> Option<String> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_server_matcher(Arc::new(matcher));
    }
}

/// Load a Sunrise prepared `registries.json` file (or directory containing `registries.json`),
/// check every known built-in registry for ID drift against the compiled static tables, log any
/// discrepancies, and install runtime overrides so `777` wire IDs follow the loaded snapshot.
///
/// Must be called at startup or while no bridged sessions are active; returns `Err` if called
/// while any session is active.
pub fn load_sunrise_registries_json(path: &Path) -> Result<RegistrySyncReport, String> {
    let file_path = if path.is_dir() {
        path.join("registries.json")
    } else {
        path.to_path_buf()
    };
    let text = std::fs::read_to_string(&file_path)
        .map_err(|e| format!("failed to read {}: {e}", file_path.display()))?;
    load_sunrise_registries_json_str(&text)
}

/// Parse a Sunrise prepared `registries.json` document from a string, verify against compiled
/// static `777` tables, log any drift, and install runtime `777` ID overrides.
///
/// Must be called at startup or while no bridged sessions are active; returns `Err` if called
/// while any session is active.
pub fn load_sunrise_registries_json_str(json: &str) -> Result<RegistrySyncReport, String> {
    crate::vanilla_registries::load_sunrise_registries_json_str(json)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn namespace_mapper_takes_precedence_over_fallback() {
        let mut reg = BridgeRegistry::new();
        reg.register_fallback_block_mapper(Arc::new(|_| Some(9999)));
        reg.register_block_mapper(
            "create".to_owned(),
            Arc::new(|id| (id == "create:cogwheel").then_some(4242)),
        );

        assert_eq!(reg.map_block("create:cogwheel"), Some(4242));
        // Unclaimed ID in the same namespace falls through to fallback mapper.
        assert_eq!(reg.map_block("create:unknown_part"), Some(9999));
        // Unknown namespace falls through to fallback mapper.
        assert_eq!(reg.map_block("mekanism:pipe"), Some(9999));
    }

    #[test]
    fn block_state_counters_are_asked_only_for_their_namespace() {
        let mut reg = BridgeRegistry::new();
        reg.register_block_state_counter(
            "create".to_owned(),
            Arc::new(|id| (id == "create:shaft").then_some(6)),
        );
        reg.register_block_state_counter("create".to_owned(), Arc::new(|_| Some(2)));

        assert_eq!(reg.count_block_states("create:shaft"), Some(6));
        // The first counter does not know this one, so the second is asked.
        assert_eq!(reg.count_block_states("create:cogwheel"), Some(2));
        assert_eq!(reg.count_block_states("mekanism:pipe"), None);
    }

    #[test]
    fn item_and_entity_mappers_respect_namespace_precedence() {
        let mut reg = BridgeRegistry::new();
        reg.register_fallback_item_mapper(Arc::new(|_| Some(777)));
        reg.register_fallback_entity_mapper(Arc::new(|_| Some(88)));
        reg.register_item_mapper(
            "create".to_owned(),
            Arc::new(|id| (id == "create:wrench").then_some(123)),
        );
        reg.register_entity_mapper(
            "create".to_owned(),
            Arc::new(|id| (id == "create:contraption").then_some(44)),
        );

        assert_eq!(reg.map_item("create:wrench"), Some(123));
        assert_eq!(reg.map_item("other:gem"), Some(777));
        assert_eq!(reg.map_entity("create:contraption"), Some(44));
        assert_eq!(reg.map_entity("other:boss"), Some(88));
    }

    #[test]
    fn config_and_play_channel_dispatch_collects_payload_replies() {
        let mut reg = BridgeRegistry::new();
        reg.register_config_channel(
            ChannelSpec::new("nf_auth:challenge", "1", ChannelFlow::Bidirectional, false),
            Arc::new(|session, data, reply| {
                let mut resp = b"ok:".to_vec();
                resp.extend_from_slice(session.player_name.as_bytes());
                resp.push(b':');
                resp.extend_from_slice(data);
                reply.send("nf_auth:response", &resp);
                PayloadAction::Handled
            }),
        );
        reg.register_play_channel(
            ChannelSpec::new("nf_demo:ping", "1", ChannelFlow::Bidirectional, true),
            Arc::new(|_session, data, reply| {
                reply.send("nf_demo:pong", data);
                PayloadAction::Handled
            }),
        );

        let session = SessionInfo::new("play.example.org:25565", "Capy", [7u8; 16]);
        let mut cfg_reply = PayloadReply::new();
        let cfg_action = reg.dispatch_config_payload(
            "nf_auth:challenge",
            &session,
            b"nonce",
            &mut cfg_reply,
        );
        assert_eq!(cfg_action, Some(PayloadAction::Handled));
        assert_eq!(
            cfg_reply.into_packets(),
            vec![("nf_auth:response".to_owned(), b"ok:Capy:nonce".to_vec())]
        );

        let mut play_reply = PayloadReply::new();
        let play_action =
            reg.dispatch_play_payload("nf_demo:ping", &session, b"42", &mut play_reply);
        assert_eq!(play_action, Some(PayloadAction::Handled));
        assert_eq!(
            play_reply.into_packets(),
            vec![("nf_demo:pong".to_owned(), b"42".to_vec())]
        );
    }

    #[test]
    fn channel_probe_provider_deduplicates_and_preserves_order() {
        let mut reg = BridgeRegistry::new();
        reg.register_channel_probe_provider(Arc::new(|ctx| {
            if ctx.disconnect_reason.contains("missing channels") {
                vec![
                    ChannelSpec::new("mod_a:net", "1", ChannelFlow::Bidirectional, false),
                    ChannelSpec::new("mod_b:net", "2", ChannelFlow::Clientbound, true),
                ]
            } else {
                Vec::new()
            }
        }));
        reg.register_channel_probe_provider(Arc::new(|_| {
            vec![
                ChannelSpec::new("mod_a:net", "99", ChannelFlow::Bidirectional, false),
                ChannelSpec::new("mod_c:net", "1", ChannelFlow::Serverbound, false),
            ]
        }));

        let ctx = ChannelProbeContext::new(
            "nf.example.org:25565",
            "Server rejected missing channels: mod_a:net",
            Vec::new(),
        );
        let probed = reg.probe_channels(&ctx);
        assert_eq!(probed.len(), 3);
        assert_eq!(probed[0].id, "mod_a:net");
        assert_eq!(probed[0].version, "1");
        assert_eq!(probed[1].id, "mod_b:net");
        assert_eq!(probed[2].id, "mod_c:net");
    }

    #[test]
    fn session_lifecycle_hooks_fire_on_connect_and_disconnect() {
        let mut reg = BridgeRegistry::new();
        let connects = Arc::new(AtomicUsize::new(0));
        let disconnects = Arc::new(AtomicUsize::new(0));
        let c = Arc::clone(&connects);
        let d = Arc::clone(&disconnects);
        reg.register_session_hooks(
            Arc::new(move |s| {
                assert_eq!(s.player_name, "Capy");
                c.fetch_add(1, Ordering::SeqCst);
            }),
            Arc::new(move |s| {
                assert_eq!(s.server_address, "127.0.0.1:25565");
                d.fetch_add(1, Ordering::SeqCst);
            }),
        );

        let info = SessionInfo::new("127.0.0.1:25565", "Capy", [0u8; 16]);
        reg.fire_on_connect(&info);
        reg.fire_on_disconnect(&info);
        assert_eq!(connects.load(Ordering::SeqCst), 1);
        assert_eq!(disconnects.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn extended_api_supports_connection_ids_multi_filters_contextual_mappers_and_hooks() {
        let a = SessionInfo::new("srv.example:25565", "Alice", [1u8; 16]);
        let b = SessionInfo::new("srv.example:25565", "Bob", [2u8; 16]);
        assert_ne!(a.connection_id, 0);
        assert_ne!(b.connection_id, 0);
        assert_ne!(a.connection_id, b.connection_id);
        let c = SessionInfo::with_connection_id("srv.example:25565", "Carol", [3u8; 16], 42);
        assert_eq!(c.connection_id, 42);

        let mut reg = BridgeRegistry::new();
        reg.register_clientbound_play_packet_filter(
            0x26,
            Arc::new(|_, payload| {
                FilterAction::replace_many(vec![
                    (0x26, payload.to_vec()),
                    (0x27, vec![9, 9]),
                ])
            }),
        );
        reg.register_clientbound_play_packet_filter(
            0x26,
            Arc::new(|_, _| FilterAction::drop_with_replies(vec![(0x18, vec![7])])),
        );
        let filtered = reg
            .filter_clientbound_play_packets(0x26, &a, &[1, 2])
            .expect("filter registered");
        assert_eq!(filtered.packets, vec![(0x27, vec![9, 9])]);
        assert_eq!(filtered.replies, vec![(0x18, vec![7])]);

        reg.register_contextual_block_mapper(
            "ctxmod".to_owned(),
            Arc::new(|ctx| {
                (ctx.resource_id == "ctxmod:slab" && ctx.state_offset == Some(1)).then_some(4321)
            }),
        );
        let block_ctx = BlockMapContext {
            resource_id: "ctxmod:slab",
            raw_state_id: 27_001,
            state_offset: Some(1),
            state_count: Some(2),
            properties: &[],
        };
        assert_eq!(reg.map_block_with_context(&block_ctx), Some(4321));

        reg.register_contextual_entity_mapper(
            "ctxmod".to_owned(),
            Arc::new(|ctx| {
                ctx.entity_id
                    .filter(|_| ctx.resource_id == "ctxmod:turret")
                    .map(|_| entity_placeholders::ARMOR_STAND)
            }),
        );
        let ent_ctx = EntityMapContext {
            resource_id: "ctxmod:turret",
            session: Some(&a),
            entity_id: Some(77),
            entity_type_767: 250,
        };
        assert_eq!(
            reg.map_entity_with_context(&ent_ctx),
            Some(entity_placeholders::ARMOR_STAND)
        );

        let respawns = Arc::new(AtomicUsize::new(0));
        let reconfigs = Arc::new(AtomicUsize::new(0));
        let r1 = Arc::clone(&respawns);
        let r2 = Arc::clone(&reconfigs);
        let mut hooks = SessionLifecycleHooks::default();
        hooks.on_respawn = Some(Arc::new(move |_| {
            r1.fetch_add(1, Ordering::SeqCst);
        }));
        hooks.on_start_configuration = Some(Arc::new(move |_| {
            r2.fetch_add(1, Ordering::SeqCst);
        }));
        reg.register_session_lifecycle_hooks(hooks);
        reg.fire_on_respawn(&a);
        reg.fire_on_start_configuration(&a);
        assert_eq!(respawns.load(Ordering::SeqCst), 1);
        assert_eq!(reconfigs.load(Ordering::SeqCst), 1);
    }
}
