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
}

impl SessionInfo {
    /// Construct a new [`SessionInfo`].
    pub fn new(
        server_address: impl Into<String>,
        player_name: impl Into<String>,
        player_uuid: [u8; 16],
    ) -> Self {
        Self {
            server_address: server_address.into(),
            player_name: player_name.into(),
            player_uuid,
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

pub type PayloadHandler =
    Arc<dyn Fn(&SessionInfo, &[u8], &mut PayloadReply) -> PayloadAction + Send + Sync + 'static>;
pub type PacketFilter = Arc<dyn Fn(&SessionInfo, &[u8]) -> Option<Vec<u8>> + Send + Sync + 'static>;
pub type BlockMapper = Arc<dyn Fn(&str) -> Option<u32> + Send + Sync + 'static>;
pub type BlockStateCounter = Arc<dyn Fn(&str) -> Option<u32> + Send + Sync + 'static>;
pub type ItemMapper = Arc<dyn Fn(&str) -> Option<i32> + Send + Sync + 'static>;
pub type EntityMapper = Arc<dyn Fn(&str) -> Option<i32> + Send + Sync + 'static>;
pub type ChannelProbeProvider =
    Arc<dyn Fn(&ChannelProbeContext) -> Vec<ChannelSpec> + Send + Sync + 'static>;
pub type SessionHook = Arc<dyn Fn(&SessionInfo) + Send + Sync + 'static>;
pub type ServerMatcher = Arc<dyn Fn(&str) -> Option<String> + Send + Sync + 'static>;

#[derive(Clone)]
pub(crate) struct RegisteredChannel {
    pub spec: ChannelSpec,
    pub handler: PayloadHandler,
}

/// Thread-safe registry holding all registered channels, mappers, fallback providers,
/// server matchers, and session lifecycle hooks.
#[derive(Default)]
pub(crate) struct BridgeRegistry {
    config_channels: BTreeMap<String, RegisteredChannel>,
    play_channels: BTreeMap<String, RegisteredChannel>,
    clientbound_filters: BTreeMap<i32, Vec<PacketFilter>>,
    serverbound_filters: BTreeMap<i32, Vec<PacketFilter>>,
    block_mappers: BTreeMap<String, Vec<BlockMapper>>,
    block_state_counters: BTreeMap<String, Vec<BlockStateCounter>>,
    item_mappers: BTreeMap<String, Vec<ItemMapper>>,
    entity_mappers: BTreeMap<String, Vec<EntityMapper>>,
    fallback_block_mappers: Vec<BlockMapper>,
    fallback_item_mappers: Vec<ItemMapper>,
    fallback_entity_mappers: Vec<EntityMapper>,
    channel_probe_providers: Vec<ChannelProbeProvider>,
    session_connect_hooks: Vec<SessionHook>,
    session_disconnect_hooks: Vec<SessionHook>,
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
        self.clientbound_filters.entry(id).or_default().push(filter);
    }

    pub(crate) fn register_serverbound_play_filter(&mut self, id: i32, filter: PacketFilter) {
        self.serverbound_filters.entry(id).or_default().push(filter);
    }

    /// Run the filters for a clientbound 767 Play packet. `None` if none replaced it.
    pub(crate) fn filter_clientbound_play(
        &self,
        packet_id: i32,
        session: &SessionInfo,
        payload: &[u8],
    ) -> Option<Vec<u8>> {
        run_filters(self.clientbound_filters.get(&packet_id)?, session, payload)
    }

    /// Run the filters for a serverbound 767 Play packet. `None` if none replaced it.
    pub(crate) fn filter_serverbound_play(
        &self,
        packet_id: i32,
        session: &SessionInfo,
        payload: &[u8],
    ) -> Option<Vec<u8>> {
        run_filters(self.serverbound_filters.get(&packet_id)?, session, payload)
    }

    pub(crate) fn register_block_mapper(&mut self, namespace: String, mapper: BlockMapper) {
        self.block_mappers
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

    pub(crate) fn register_entity_mapper(&mut self, namespace: String, mapper: EntityMapper) {
        self.entity_mappers
            .entry(namespace)
            .or_default()
            .push(mapper);
    }

    pub(crate) fn register_fallback_block_mapper(&mut self, mapper: BlockMapper) {
        self.fallback_block_mappers.push(mapper);
    }

    pub(crate) fn register_fallback_item_mapper(&mut self, mapper: ItemMapper) {
        self.fallback_item_mappers.push(mapper);
    }

    pub(crate) fn register_fallback_entity_mapper(&mut self, mapper: EntityMapper) {
        self.fallback_entity_mappers.push(mapper);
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
    pub(crate) fn map_block(&self, resource_id: &str) -> Option<u32> {
        if let Some((ns, _)) = resource_id.split_once(':') {
            if let Some(mappers) = self.block_mappers.get(ns) {
                for mapper in mappers {
                    if let Some(mapped) = mapper(resource_id) {
                        return Some(mapped);
                    }
                }
            }
        }
        for fallback in &self.fallback_block_mappers {
            if let Some(mapped) = fallback(resource_id) {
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

    /// Resolve a modded item identifier (`"namespace:path"`) through namespace-specific
    /// mappers first, falling back to registered fallback mappers only if none claim it.
    pub(crate) fn map_item(&self, resource_id: &str) -> Option<i32> {
        if let Some((ns, _)) = resource_id.split_once(':') {
            if let Some(mappers) = self.item_mappers.get(ns) {
                for mapper in mappers {
                    if let Some(mapped) = mapper(resource_id) {
                        return Some(mapped);
                    }
                }
            }
        }
        for fallback in &self.fallback_item_mappers {
            if let Some(mapped) = fallback(resource_id) {
                return Some(mapped);
            }
        }
        None
    }

    /// Resolve a modded entity identifier (`"namespace:path"`) through namespace-specific
    /// mappers first, falling back to registered fallback mappers only if none claim it.
    pub(crate) fn map_entity(&self, resource_id: &str) -> Option<i32> {
        if let Some((ns, _)) = resource_id.split_once(':') {
            if let Some(mappers) = self.entity_mappers.get(ns) {
                for mapper in mappers {
                    if let Some(mapped) = mapper(resource_id) {
                        return Some(mapped);
                    }
                }
            }
        }
        for fallback in &self.fallback_entity_mappers {
            if let Some(mapped) = fallback(resource_id) {
                return Some(mapped);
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

    pub(crate) fn fire_on_connect(&self, session: &SessionInfo) {
        for hook in &self.session_connect_hooks {
            hook(session);
        }
    }

    pub(crate) fn fire_on_disconnect(&self, session: &SessionInfo) {
        for hook in &self.session_disconnect_hooks {
            hook(session);
        }
    }
}

/// Each filter sees what the one before it left.
fn run_filters(
    filters: &[PacketFilter],
    session: &SessionInfo,
    payload: &[u8],
) -> Option<Vec<u8>> {
    let mut replaced: Option<Vec<u8>> = None;
    for filter in filters {
        let current = replaced.as_deref().unwrap_or(payload);
        if let Some(next) = filter(session, current) {
            replaced = Some(next);
        }
    }
    replaced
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
pub fn register_clientbound_play_filter<F>(packet_id: i32, filter: F)
where
    F: Fn(&SessionInfo, &[u8]) -> Option<Vec<u8>> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_clientbound_play_filter(packet_id, Arc::new(filter));
    }
}

/// Register a filter for one serverbound vanilla Play packet, by its 1.21.1 (767) packet ID.
///
/// The filter sees the 767 payload after the bridge has translated it, just before it is sent.
/// Otherwise it works like [`register_clientbound_play_filter`].
pub fn register_serverbound_play_filter<F>(packet_id: i32, filter: F)
where
    F: Fn(&SessionInfo, &[u8]) -> Option<Vec<u8>> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_serverbound_play_filter(packet_id, Arc::new(filter));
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

/// Register a namespace-scoped entity mapper (`"namespace:entity"` -> Sunrise 26.3 entity type ID).
pub fn register_entity_mapper<F>(namespace: impl Into<String>, mapper: F)
where
    F: Fn(&str) -> Option<i32> + Send + Sync + 'static,
{
    if let Ok(mut guard) = global_registry().write() {
        guard.register_entity_mapper(namespace.into(), Arc::new(mapper));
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
}
