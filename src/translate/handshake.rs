//! Handshake (`777 -> 767`) and Status (`767 -> 777`) packet translation.

use crate::translate::{
    PROTOCOL_NEOFORGE_767, PROTOCOL_SUNRISE_777, ProtocolState, TranslationActions, UpstreamTarget,
};
use crate::wire::{Reader, WireResult, Writer};

const INTENT_STATUS: i32 = 1;
const INTENT_LOGIN: i32 = 2;
const INTENT_TRANSFER: i32 = 3;

/// Translate C->S Handshake `Intention` (id `0x00`):
/// Rewrite protocol `777` -> `767` and replace the local proxy address with the clean
/// upstream NeoForge `host` and `port`.
pub fn translate_c2s(
    packet_id: i32,
    payload: &[u8],
    upstream: &UpstreamTarget,
) -> WireResult<TranslationActions> {
    if packet_id != 0 {
        return Ok(TranslationActions::forward_one(packet_id, payload.to_vec()));
    }

    let mut r = Reader::new(payload);
    let _client_protocol = r.varint()?;
    let _client_host = r.string(255)?;
    let _client_port = r.u16()?;
    let intent = r.varint()?;

    let mut w = Writer::new();
    w.varint(PROTOCOL_NEOFORGE_767);
    w.string(&upstream.host);
    w.u16(upstream.port);
    w.varint(intent);

    let next_state = match intent {
        INTENT_STATUS => Some(ProtocolState::Status),
        INTENT_LOGIN | INTENT_TRANSFER => Some(ProtocolState::Login),
        _ => None,
    };

    Ok(TranslationActions {
        forward: vec![(0, w.data)],
        next_state,
        ..TranslationActions::default()
    })
}

/// Translate S->C Status packets: rewrite `"protocol":767` -> `"protocol":777` in
/// `StatusResponse` (id `0x00`) so Sunrise displays the NeoForge server as compatible.
pub fn translate_status_s2c(packet_id: i32, payload: &[u8]) -> WireResult<TranslationActions> {
    if packet_id != 0 {
        return Ok(TranslationActions::forward_one(packet_id, payload.to_vec()));
    }
    let mut r = Reader::new(payload);
    let json = r.string(1_048_576)?;
    let rewritten = rewrite_status_protocol(&json, PROTOCOL_NEOFORGE_767, PROTOCOL_SUNRISE_777);
    let mut w = Writer::with_capacity(rewritten.len() + 5);
    w.string(&rewritten);
    Ok(TranslationActions::forward_one(0, w.data))
}

fn rewrite_status_protocol(json: &str, from: i32, to: i32) -> String {
    let compact_from = format!("\"protocol\":{from}");
    let compact_to = format!("\"protocol\":{to}");
    if json.contains(&compact_from) {
        return json.replacen(&compact_from, &compact_to, 1);
    }
    let spaced_from = format!("\"protocol\": {from}");
    let spaced_to = format!("\"protocol\": {to}");
    if json.contains(&spaced_from) {
        return json.replacen(&spaced_from, &spaced_to, 1);
    }
    json.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites_handshake_777_to_767_and_upstream_host() {
        let mut w = Writer::new();
        w.varint(777);
        w.string("127.0.0.1");
        w.u16(54321);
        w.varint(INTENT_LOGIN);

        let upstream = UpstreamTarget {
            host: "play.neoforge.example".into(),
            port: 25570,
        };
        let actions = translate_c2s(0, &w.data, &upstream).unwrap();
        assert_eq!(actions.next_state, Some(ProtocolState::Login));
        assert_eq!(actions.forward.len(), 1);
        assert_eq!(actions.forward[0].0, 0);

        let mut r = Reader::new(&actions.forward[0].1);
        assert_eq!(r.varint().unwrap(), 767);
        assert_eq!(r.string(255).unwrap(), "play.neoforge.example");
        assert_eq!(r.u16().unwrap(), 25570);
        assert_eq!(r.varint().unwrap(), INTENT_LOGIN);
    }

    #[test]
    fn rewrites_status_response_protocol_767_to_777() {
        let mut w = Writer::new();
        w.string(r#"{"version":{"name":"NeoForge 1.21.1","protocol":767},"players":{"max":20,"online":1}}"#);
        let actions = translate_status_s2c(0, &w.data).unwrap();
        let mut r = Reader::new(&actions.forward[0].1);
        let out = r.string(32767).unwrap();
        assert!(out.contains("\"protocol\":777"));
    }
}
