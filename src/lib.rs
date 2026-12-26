//! `sunrise-neoforge-bridge` — shared NeoForge `1.21.1` (`21.1.248`, protocol `767`) <->
//! Sunrise `26.3` (protocol `777`) protocol bridge and extension API library mod.
//!
//! Downstream Sunrise native mods declare `sunrise_neoforge_bridge` under `[dependencies]`
//! in `sunrise-mod.toml` and register channel handlers, content mappers, fallback probe
//! providers, server matchers, and session lifecycle hooks through [`api`].

pub mod api;
pub(crate) mod diag;
pub(crate) mod neoforge;
pub(crate) mod proxy;
pub(crate) mod remap;
pub(crate) mod translate;
pub(crate) mod vanilla_map;
pub(crate) mod vanilla_registries;
pub(crate) mod wire;

use mod_api::Hooks;

#[derive(Default)]
struct Mod;

#[mod_api::sunrise_mod]
impl Hooks for Mod {}

/// Load runtime Sunrise `registries.json` once if `SUNRISE_REGISTRIES_JSON` is set.
pub(crate) fn maybe_load_env_registries() {
    static INIT: std::sync::Once = std::sync::Once::new();
    INIT.call_once(|| {
        if let Ok(path) = std::env::var("SUNRISE_REGISTRIES_JSON") {
            let trimmed = path.trim();
            if !trimmed.is_empty() {
                if let Err(err) = api::load_sunrise_registries_json(std::path::Path::new(trimmed)) {
                    eprintln!("[nf-bridge] failed to load SUNRISE_REGISTRIES_JSON ({trimmed}): {err}");
                }
            }
        }
    });
}

/// Invoked by `src/mixins/join_server_address.rs` (`HEAD` on `sunrise_client_lib::multiplayer::Screen::click`).
pub fn rewrite_join_address(address: &str) -> &str {
    maybe_load_env_registries();
    proxy::rewrite_join_address(address)
}
