# sunrise-neoforge-bridge

Shared **NeoForge 1.21.1 (`21.1.248`, protocol `767`) ↔ Sunrise `26.3` (protocol `777`)** protocol bridge and extension API, packaged as a standalone native Sunrise library mod (`sunrise_neoforge_bridge.smod`).

Downstream Sunrise native mods (`nf_serverpassword`, `nf_create`, `sunrise-force-join-neoforge`, etc.) declare `sunrise_neoforge_bridge` under `[dependencies]` in `sunrise-mod.toml` and plug into `sunrise_neoforge_bridge::api`—they never touch mixins, TCP sockets, or raw `767 ↔ 777` packet framing.

> **Separation of concerns**: Core `sunrise-neoforge-bridge` intentionally contains **no** force-join channel probing and **no** purple-black checkerboard placeholder fallbacks. Instead, it exposes clean fallback provider hooks (`register_channel_probe_provider`, `register_fallback_block_mapper`, `register_fallback_item_mapper`, `register_fallback_entity_mapper`) so `sunrise-force-join-neoforge` can live as an optional plugin `.smod`.

---

## Pinned Sunrise Target

| Field | Value |
| --- | --- |
| Sunrise build | `dev-2026-12-02-814d486` (`814d486a73389a36d02a4e5b1e04e43edd13a439`) |
| Game / Protocol | Sunrise `26.3` (`777`) ↔ NeoForge `1.21.1` / `21.1.248` (`767`) |
| Native API | `0.2` |
| Rust toolchain | `1.99.1` |
| Mixin target | `sunrise_client_lib::multiplayer::Screen::click` (`HEAD`, `cancellable = true`) |

*Note on mixin target*: In Sunrise `814d486`, `ClientGame::join_server` (`sunrise_client_gameplay::game::client_side::developer_launch_client`) and `connect_remote_session` have no replacement slot (`E_MIXIN_NOT_REPLACEABLE` in the SDK). `sunrise_client_lib::multiplayer::Screen::click` is the verified replaceable slot in `814d486` and intercepts Join Server, Direct Connection, and server-row click/double-click actions while leaving all non-matching addresses untouched.

---

## Connecting to a NeoForge 1.21.1 Server

Prefix any server address in the Multiplayer list or Direct Connection screen with `nf://`:

```text
nf://play.example.org:25565
nf://127.0.0.1
```

When an address starts with `nf://` (or matches a custom predicate registered via `api::register_server_matcher`), the bridge binds an in-process `127.0.0.1:<port>` TCP translating proxy and redirects Sunrise to connect locally. All other addresses pass through unchanged.

---

## Protocol Translation Overview (`767 ↔ 777`)

1. **Handshake**: Rewrites protocol version `777 → 767` and forwards the clean upstream `host:port` (plus rewrites Status response protocol versions `767 → 777`).
2. **Login**: Tracks zlib compression thresholds (`SetCompression`), translates `LoginFinished` (`767` trailing `strict_error_handling: bool` → `777` trailing `session: u128`), and populates `SessionInfo`.
3. **Configuration**:
   - Drives NeoForge `21.1.248` channel negotiation (`neoforge:register`, `c:register`, `neoforge:split` reassembly, `neoforge:frozen_registry` parsing) using channels registered via `api::register_config_channel` and `api::register_play_channel` plus any fallback probe provider.
   - Translates vanilla Configuration packets (`ClientInformation`, `SelectKnownPacks`, `RegistryData`, `UpdateTags`, `FinishConfiguration`, etc.).
   - Dispatches incoming custom config payloads to registered handlers and flushes `PayloadReply` C2S frames back to the server.
4. **Play**:
   - Translates `767 ↔ 777` packet IDs and wire layouts (JoinGame, block updates/chunks, items/container slots, entities, keep-alive, movement flags, chat).
   - Remaps modded block states, items, and entity types through namespace mappers first, falling back to fallback mappers only when unclaimed.
   - Dispatches Play custom payloads to registered handlers with `PayloadReply` support.

---

## Writing a Downstream Addon

### 1. `sunrise-mod.toml`

Declare the bridge under `[dependencies]` (do **not** duplicate it in `Cargo.toml`—`cargo sunrise-mod` wires the Cargo path dependency automatically using the mod ID `sunrise_neoforge_bridge`):

```toml
id = "my_neoforge_addon"
name = "My NeoForge Addon"
version = "0.1.0"
license = "MIT"
side = "client"

[dependencies]
sunrise_neoforge_bridge = "^0.1"

[native]
game = "26.3"
sunrise = "814d486a73389a36d02a4e5b1e04e43edd13a439"
mixins = "e59da9094f0c2fdda6c627fe9eff22dec6a906f0"
```

### 2. `Cargo.toml`

```toml
[package]
name = "mod-my_neoforge_addon"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["rlib"]

[dependencies]
sunrise-mod-api = { path = ".sunrise/sdk/api/crates/sunrise-mod-api" }
```

### 3. `src/lib.rs`

Register hooks inside `Default::default()` (backed by `OnceLock<RwLock<BridgeRegistry>>`, so registration is completely init-order safe):

```rust
use mod_api::Hooks;
use sunrise_neoforge_bridge::api::{
    self, ChannelFlow, ChannelSpec, PayloadAction, PayloadReply, SessionInfo,
};

pub struct Mod;

impl Default for Mod {
    fn default() -> Self {
        api::register_config_channel(
            ChannelSpec::new("my_mod:auth", "1", ChannelFlow::Bidirectional, false),
            |_session: &SessionInfo, data: &[u8], reply: &mut PayloadReply| {
                reply.send("my_mod:auth", data);
                PayloadAction::Handled
            },
        );

        api::register_block_mapper("my_mod", |block_id| match block_id {
            "my_mod:custom_stone" => Some(1),
            _ => None,
        });

        Self
    }
}

#[mod_api::sunrise_mod]
impl Hooks for Mod {}
```

See [`examples/hello_bridge/`](examples/hello_bridge/) for a complete, build-verified addon.

---

## Public Extension API (`sunrise_neoforge_bridge::api`)

Every public signature uses only `std` types and `#[non_exhaustive]` bridge structs/enums—zero third-party crates appear in `pub mod api`, avoiding duplicate-crate mismatches when Sunrise links multiple native mods together.

### Channel Registration & Payloads
- `ChannelFlow`: `Serverbound | Clientbound | Bidirectional` (`#[non_exhaustive]`)
- `ChannelSpec`: `ChannelSpec::new(id, version, flow, optional)` (`#[non_exhaustive]`)
- `PayloadAction`: `Handled | PassThrough | Disconnect(String)` (`#[non_exhaustive]`)
- `PayloadReply::send(&mut self, channel: &str, data: &[u8])`
- `register_config_channel(spec, handler)`
- `register_play_channel(spec, handler)`

### Vanilla Play Packet Filters
- `register_clientbound_play_filter(packet_id, filter)`: sees the 767 payload before the bridge translates it, including fields a server mod added
- `register_serverbound_play_filter(packet_id, filter)`: sees the 767 payload after the bridge translated it
- `register_clientbound_play_packet_filter(packet_id, filter)` / `register_serverbound_play_packet_filter(packet_id, filter)`: 1-to-many filters returning `FilterAction` (`PassThrough | Drop | Replace { packets, replies }`)

### Content Mappers & Codec Hooks
- `register_block_mapper(namespace, mapper)` (`Fn(&str) -> Option<u32>`) / `register_contextual_block_mapper(namespace, mapper)`
- `register_block_state_counter(namespace, counter)` (`Fn(&str) -> Option<u32>`): how many block states a block has on the server. NeoForge does not send this. Block-state reconstruction stops at the first uncounted modded block so later blocks do not receive reconstructed state ranges until its counter is supplied (retaining one initial state only for an uncounted trailing modded block when no vanilla block follows).
- `register_item_mapper(namespace, mapper)` (`Fn(&str) -> Option<i32>`) / `register_extended_item_mapper(namespace, mapper)` returning `MappedItem` (with optional synthesized `ITEM_NAME`, appended `LORE`, and `EquippableSlot`)
- `register_entity_mapper(namespace, mapper)` (`Fn(&str) -> Option<i32>`) / `register_contextual_entity_mapper(namespace, mapper)`
- `register_data_component_decoder`, `register_particle_option_decoder`, `register_command_argument_skipper`, `register_entity_interact_mode`

### Fallback Provider Hooks (for `sunrise-force-join-neoforge`)
- `ChannelProbeRequest` (`#[non_exhaustive]`): `server_address: String`, `rejection_reason: String`, `advertised_channels: Vec<ChannelSpec>`
- `register_channel_probe_provider(provider)`: invoked when a NeoForge server rejects channel negotiation (`minecraft:disconnect` / setup failure), letting a plugin probe/parse missing channels and supply extra `ChannelSpec` entries for reconnect.
- `register_fallback_block_mapper(mapper)` / `register_fallback_contextual_block_mapper(mapper)`
- `register_fallback_item_mapper(mapper)` / `register_fallback_extended_item_mapper(mapper)`
- `register_fallback_entity_mapper(mapper)` / `register_fallback_contextual_entity_mapper(mapper)`

Namespace mappers always take precedence over fallback mappers; fallback mappers are consulted only when no namespace-specific mapper claims the ID.

> **Placeholder mounts (`SET_PASSENGERS`)**: Sunrise's `Entity.couldAcceptPassenger` rejects `minecraft:armor_stand` (`api::entity_placeholders::ARMOR_STAND = 5`). Downstream mods remapping rideable modded entities (seats, vehicles, contraptions) should map them to `api::entity_placeholders::MINECART` (`86`) or `api::entity_placeholders::OAK_BOAT` (`90`) instead so mounting and dismounting succeed cleanly.

### Session Lifecycle, Runtime Registries & Server Matchers
- `SessionInfo` (`#[non_exhaustive]`): `server_address: String`, `player_name: String`, `player_uuid: [u8; 16]`, `connection_id: u64`
- `register_session_hooks(on_connect, on_disconnect)`, `register_session_respawn_hook`, `register_session_reconfigure_hook`, `register_session_lifecycle_hooks` (invoked outside registry and translator locks)
- `load_sunrise_registries_json(path)` / `load_sunrise_registries_json_str(json)` (or set `SUNRISE_REGISTRIES_JSON`) to guard against ID drift and apply runtime overrides. Must be called at startup or while no bridged sessions are active (returns `Err` during an active session).
- `register_server_matcher(matcher)`: optional predicate `Fn(&str) -> Option<String>` to intercept custom server addresses without requiring the `nf://` prefix.

---

## Building & Testing

```bash
# Run unit and loopback TCP proxy tests
cargo +1.99.1 test

# Check and build the bridge .smod
cargo sunrise-mod check
cargo sunrise-mod build
# -> target/sunrise-mod/sunrise_neoforge_bridge.smod

# Verify the example addon against the local bridge
cd examples/hello_bridge
cargo sunrise-mod check --with ../..
cargo sunrise-mod build --with ../..
# -> examples/hello_bridge/target/sunrise-mod/hello_bridge.smod
```
