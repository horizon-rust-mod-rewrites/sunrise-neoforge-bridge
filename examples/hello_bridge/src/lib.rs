//! Minimal example addon demonstrating how downstream Sunrise native mods
//! plug into `sunrise_neoforge_bridge::api` without touching mixins, TCP
//! sockets, or raw 767 <-> 777 protocol framing.

use std::sync::Once;

use mod_api::Hooks;
use sunrise_neoforge_bridge::api::{
    self, ChannelFlow, ChannelSpec, PayloadAction, PayloadReply, SessionInfo,
};

static REGISTERED: Once = Once::new();

fn register_bridge_hooks() {
    REGISTERED.call_once(|| {
        // 1. Register a NeoForge Configuration channel with a C2S PayloadReply.
        api::register_config_channel(
            ChannelSpec::new("hello_bridge:handshake", "1", ChannelFlow::Bidirectional, true),
            |_session: &SessionInfo, payload: &[u8], reply: &mut PayloadReply| {
                let mut ack = b"hello_ack:".to_vec();
                ack.extend_from_slice(payload);
                reply.send("hello_bridge:handshake", &ack);
                PayloadAction::Handled
            },
        );

        // 2. Register a Play channel handler.
        api::register_play_channel(
            ChannelSpec::new("hello_bridge:ping", "1", ChannelFlow::Bidirectional, true),
            |_session: &SessionInfo, payload: &[u8], reply: &mut PayloadReply| {
                if payload == b"ping" {
                    reply.send("hello_bridge:ping", b"pong");
                    PayloadAction::Handled
                } else {
                    PayloadAction::PassThrough
                }
            },
        );

        // 3. Register namespace-scoped content mappers (block, item, entity).
        api::register_block_mapper("hello_bridge", |block_id| match block_id {
            "hello_bridge:sample_block" => Some(1), // vanilla stone state ID
            _ => None,
        });
        api::register_item_mapper("hello_bridge", |item_id| match item_id {
            "hello_bridge:sample_item" => Some(1),
            _ => None,
        });
        api::register_entity_mapper("hello_bridge", |entity_id| match entity_id {
            "hello_bridge:sample_entity" => Some(1),
            _ => None,
        });

        // 4. Register session lifecycle callbacks.
        api::register_session_hooks(
            |_session: &SessionInfo| {},
            |_session: &SessionInfo| {},
        );
    });
}

pub struct Mod;

impl Default for Mod {
    fn default() -> Self {
        register_bridge_hooks();
        Self
    }
}

#[mod_api::sunrise_mod]
impl Hooks for Mod {}
