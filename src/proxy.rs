//! In-process `127.0.0.1:<port>` TCP translating proxy bridging Sunrise 26.3 (`777`)
//! clients to NeoForge 1.21.1 (`21.1.248`, protocol `767`) servers.

use std::collections::HashMap;
use std::io::{self, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::thread;
use std::time::Duration;

use crate::api::{global_registry, ChannelFlow, ChannelSpec, SessionInfo};
use crate::translate::{ConnectionTranslator, ProtocolState, UpstreamTarget};
use crate::wire::{decode_raw_frame, read_raw_frame, write_frame, write_nbt_text, Writer};

const NF_SCHEME_PREFIX: &str = "nf://";

static PROXY_CACHE: OnceLock<Mutex<HashMap<String, &'static str>>> = OnceLock::new();
static PROBED_CHANNELS: OnceLock<Mutex<HashMap<String, Vec<ChannelSpec>>>> = OnceLock::new();

fn lock_or_recover<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn escape_json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

/// Encode a clientbound `DISCONNECT` packet for fatal `Login` or `Configuration` translation errors.
fn encode_error_disconnect(state: ProtocolState, err: &str) -> Option<(i32, Vec<u8>)> {
    let msg = format!("Bridge translation error: {err}");
    match state {
        ProtocolState::Login => {
            let mut w = Writer::new();
            let json = format!("{{\"text\":\"{}\"}}", escape_json_string(&msg));
            w.string(&json);
            Some((crate::translate::login::s2c::DISCONNECT, w.data))
        }
        ProtocolState::Configuration => {
            let mut w = Writer::new();
            write_nbt_text(&mut w, &msg);
            Some((crate::translate::configuration::s2c_777::DISCONNECT, w.data))
        }
        ProtocolState::Handshake | ProtocolState::Status | ProtocolState::Play => None,
    }
}

fn proxy_cache() -> &'static Mutex<HashMap<String, &'static str>> {
    PROXY_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn probed_channels_store() -> &'static Mutex<HashMap<String, Vec<ChannelSpec>>> {
    PROBED_CHANNELS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn merge_probed_channels(entry: &mut Vec<ChannelSpec>, probed: &[ChannelSpec]) {
    for ch in probed {
        if let Some(existing) = entry.iter_mut().find(|existing| existing.id == ch.id) {
            *existing = ch.clone();
        } else {
            entry.push(ch.clone());
        }
    }
}

/// Resolve whether `address` should be intercepted by the NeoForge bridge.
///
/// Matches `nf://<host>[:port]` (case-insensitive) or any custom matcher registered via
/// [`crate::api::register_server_matcher`]. Returns `None` for all other addresses.
pub fn resolve_upstream_target(address: &str) -> Option<UpstreamTarget> {
    let trimmed = address.trim();
    if trimmed.len() >= NF_SCHEME_PREFIX.len()
        && trimmed[..NF_SCHEME_PREFIX.len()].eq_ignore_ascii_case(NF_SCHEME_PREFIX)
    {
        return UpstreamTarget::parse(&trimmed[NF_SCHEME_PREFIX.len()..]);
    }

    let matched = global_registry()
        .read()
        .ok()
        .and_then(|reg| reg.match_server(trimmed));
    matched.and_then(|raw| UpstreamTarget::parse(&raw))
}

/// Mixin entrypoint invoked by `sunrise_client_lib::multiplayer::Screen::click`.
///
/// Intercepts `nf://...` (and registered server matcher targets), binds an in-process
/// `127.0.0.1:<port>` translating proxy, and returns `"127.0.0.1:<port>"` (`&'static str`).
/// Leaves all other addresses untouched.
pub fn rewrite_join_address(address: &str) -> &str {
    let Some(upstream) = resolve_upstream_target(address) else {
        return address;
    };
    match ensure_proxy_for(upstream) {
        Ok(local_addr) => local_addr,
        Err(_) => address,
    }
}

/// Ensure a local `127.0.0.1:<port>` proxy listener is running for `upstream` and return
/// its static address string.
pub fn ensure_proxy_for(upstream: UpstreamTarget) -> io::Result<&'static str> {
    let key = upstream.socket_addr();
    {
        let cache = lock_or_recover(proxy_cache());
        if let Some(&existing) = cache.get(&key) {
            return Ok(existing);
        }
    }

    let listener = TcpListener::bind("127.0.0.1:0")?;
    let local_port = listener.local_addr()?.port();
    let local_str: &'static str = Box::leak(format!("127.0.0.1:{local_port}").into_boxed_str());

    {
        let mut cache = lock_or_recover(proxy_cache());
        cache.insert(key, local_str);
    }

    thread::Builder::new()
        .name(format!("nf-bridge-accept-{local_port}"))
        .spawn(move || {
            for incoming in listener.incoming() {
                let Ok(client_stream) = incoming else {
                    break;
                };
                let target = upstream.clone();
                let _ = thread::Builder::new()
                    .name("nf-bridge-conn".to_owned())
                    .spawn(move || {
                        let _ = handle_connection(client_stream, target);
                    });
            }
        })?;

    Ok(local_str)
}

struct DisconnectGuard {
    session: Arc<Mutex<Option<SessionInfo>>>,
}

impl Drop for DisconnectGuard {
    fn drop(&mut self) {
        let info = lock_or_recover(&self.session).take();
        if let Some(info) = info {
            let hooks = global_registry()
                .read()
                .map(|reg| reg.disconnect_hooks())
                .unwrap_or_default();
            for hook in hooks {
                hook(&info);
            }
        }
    }
}

fn handle_connection(client_stream: TcpStream, upstream: UpstreamTarget) -> io::Result<()> {
    let _active_session = crate::vanilla_registries::enter_active_session();
    let _ = client_stream.set_nodelay(true);
    let server_addr = upstream.socket_addr();
    let server_stream = TcpStream::connect(&server_addr)?;
    let _ = server_stream.set_nodelay(true);

    let extra_channels = lock_or_recover(probed_channels_store())
        .get(&server_addr)
        .cloned()
        .unwrap_or_default();

    let translator = Arc::new(Mutex::new(ConnectionTranslator::with_extra_channels(
        upstream,
        extra_channels,
    )));
    let compression: Arc<Mutex<Option<i32>>> = Arc::new(Mutex::new(None));
    let connected_session: Arc<Mutex<Option<SessionInfo>>> = Arc::new(Mutex::new(None));
    let _disconnect_guard = DisconnectGuard {
        session: Arc::clone(&connected_session),
    };

    let client_writer = Arc::new(Mutex::new(client_stream.try_clone()?));
    let server_writer = Arc::new(Mutex::new(server_stream.try_clone()?));

    // C2S pump thread (Sunrise 777 -> NeoForge 767)
    let c2s_translator = Arc::clone(&translator);
    let c2s_compression = Arc::clone(&compression);
    let c2s_server_writer = Arc::clone(&server_writer);
    let c2s_client_writer = Arc::clone(&client_writer);
    let c2s_connected = Arc::clone(&connected_session);
    let mut client_reader = client_stream;

    let c2s_handle = thread::spawn(move || {
        'c2s: loop {
            // Read the outer length-prefixed frame BEFORE sampling `c2s_compression`,
            // because the S2C thread may activate SetCompression while this thread is
            // blocked waiting for `LoginAcknowledged`.
            let raw = match read_raw_frame(&mut client_reader) {
                Ok(raw) => raw,
                Err(e) => {
                    let state = lock_or_recover(&c2s_translator).c2s_state;
                    if e.kind() != io::ErrorKind::UnexpectedEof
                        || matches!(state, ProtocolState::Configuration | ProtocolState::Play)
                    {
                        eprintln!("[nf-bridge] c2s read_raw_frame failed (state={state:?}): {e}");
                    }
                    break;
                }
            };
            let threshold = *lock_or_recover(&c2s_compression);
            let (packet_id, payload) = match decode_raw_frame(&raw, threshold) {
                Ok(frame) => frame,
                Err(e) => {
                    let state = lock_or_recover(&c2s_translator).c2s_state;
                    eprintln!(
                        "[nf-bridge] c2s decode_raw_frame failed (state={state:?}, raw_len={}, threshold={threshold:?}): {e}",
                        raw.len()
                    );
                    break;
                }
            };

            let step = {
                let mut tr = lock_or_recover(&c2s_translator);
                let prev = tr.c2s_state;
                let Ok(reg) = global_registry().read() else {
                    eprintln!("[nf-bridge] c2s global_registry lock poisoned (state={prev:?})");
                    break 'c2s;
                };
                match tr.translate_c2s(packet_id, &payload, &reg) {
                    Ok(actions) => {
                        let entered = if prev != ProtocolState::Play
                            && tr.c2s_state == ProtocolState::Play
                        {
                            Some(tr.session.clone())
                        } else {
                            None
                        };
                        // Acquire `c2s_client_writer` before releasing `tr` when replying directly to
                        // the client (e.g. `sunrise:payloads` Offer echo) so the S2C thread cannot
                        // overtake it with a subsequent `FinishConfiguration`.
                        let guard = if !actions.reply_to_sender.is_empty() {
                            Some(lock_or_recover(&c2s_client_writer))
                        } else {
                            None
                        };
                        Ok((actions, entered, tr.c2s_state, guard))
                    }
                    Err(e) => Err((prev, e)),
                }
            };
            let (actions, entered_play, state_after, client_guard) = match step {
                Ok(ok) => ok,
                Err((prev, e)) => {
                    eprintln!(
                        "[nf-bridge] c2s translate_c2s failed (state={prev:?}, packet_id=0x{packet_id:02x} ({packet_id}), payload_len={}): {e}",
                        payload.len()
                    );
                    if prev == ProtocolState::Play {
                        continue 'c2s;
                    }
                    if let Some((disc_id, disc_payload)) =
                        encode_error_disconnect(prev, &e.to_string())
                    {
                        let thr = *lock_or_recover(&c2s_compression);
                        {
                            let mut w = lock_or_recover(&c2s_client_writer);
                            let _ = write_frame(&mut *w, disc_id, &disc_payload, thr);
                            let _ = w.flush();
                            let _ = w.shutdown(Shutdown::Write);
                        }
                        let _ = lock_or_recover(&c2s_server_writer).shutdown(Shutdown::Both);
                        thread::sleep(Duration::from_millis(50));
                    }
                    break 'c2s;
                }
            };

            let current_threshold = *lock_or_recover(&c2s_compression);
            if let Some(mut w) = client_guard {
                for (rep_id, rep_payload) in actions.reply_to_sender {
                    if write_frame(&mut *w, rep_id, &rep_payload, current_threshold).is_err() {
                        break 'c2s;
                    }
                }
            }
            for (fwd_id, fwd_payload) in actions.forward {
                let mut w = lock_or_recover(&c2s_server_writer);
                if let Err(e) = write_frame(&mut *w, fwd_id, &fwd_payload, current_threshold) {
                    eprintln!(
                        "[nf-bridge] c2s forward write_frame failed (state={state_after:?}, packet_id=0x{fwd_id:02x} ({fwd_id})): {e}"
                    );
                    break 'c2s;
                }
            }

            if let Some(info) = entered_play {
                let mut guard = lock_or_recover(&c2s_connected);
                if guard.is_none() {
                    *guard = Some(info.clone());
                    drop(guard);
                    let hooks = global_registry()
                        .read()
                        .map(|reg| reg.connect_hooks())
                        .unwrap_or_default();
                    for hook in hooks {
                        hook(&info);
                    }
                }
            }
        }
        let _ = lock_or_recover(&c2s_server_writer).shutdown(Shutdown::Both);
        let _ = lock_or_recover(&c2s_client_writer).shutdown(Shutdown::Both);
    });

    // S2C pump on current thread (NeoForge 767 -> Sunrise 777)
    let mut server_reader = server_stream;
    's2c: loop {
        let raw = match read_raw_frame(&mut server_reader) {
            Ok(raw) => raw,
            Err(e) => {
                let state = lock_or_recover(&translator).s2c_state;
                if e.kind() != io::ErrorKind::UnexpectedEof
                    || matches!(state, ProtocolState::Configuration | ProtocolState::Play)
                {
                    eprintln!("[nf-bridge] s2c read_raw_frame failed (state={state:?}): {e}");
                }
                break;
            }
        };
        let threshold = *lock_or_recover(&compression);
        let (packet_id, payload) = match decode_raw_frame(&raw, threshold) {
            Ok(frame) => frame,
            Err(e) => {
                let state = lock_or_recover(&translator).s2c_state;
                eprintln!(
                    "[nf-bridge] s2c decode_raw_frame failed (state={state:?}, raw_len={}, threshold={threshold:?}): {e}",
                    raw.len()
                );
                break;
            }
        };

        let step = {
            let mut tr = lock_or_recover(&translator);
            let prev = tr.s2c_state;
            let Ok(reg) = global_registry().read() else {
                eprintln!("[nf-bridge] s2c global_registry lock poisoned (state={prev:?})");
                break;
            };
            match tr.translate_s2c(packet_id, &payload, &reg) {
                Ok(a) => {
                    let lifecycle_session = if !a.lifecycle_events.is_empty() {
                        Some(tr.session.clone())
                    } else {
                        None
                    };
                    Ok((a, tr.s2c_state, lifecycle_session))
                }
                Err(e) => Err((prev, e)),
            }
        };
        let (actions, state_after, lifecycle_session) = match step {
            Ok(ok) => ok,
            Err((prev, e)) => {
                eprintln!(
                    "[nf-bridge] s2c translate_s2c failed (state={prev:?}, packet_id=0x{packet_id:02x} ({packet_id}), payload_len={}): {e}",
                    payload.len()
                );
                if prev == ProtocolState::Play {
                    continue 's2c;
                }
                if let Some((disc_id, disc_payload)) = encode_error_disconnect(prev, &e.to_string())
                {
                    let thr = *lock_or_recover(&compression);
                    {
                        let mut w = lock_or_recover(&client_writer);
                        let _ = write_frame(&mut *w, disc_id, &disc_payload, thr);
                        let _ = w.flush();
                        let _ = w.shutdown(Shutdown::Write);
                    }
                    let _ = lock_or_recover(&server_writer).shutdown(Shutdown::Both);
                    thread::sleep(Duration::from_millis(50));
                }
                break 's2c;
            }
        };

        if !actions.probed_channels.is_empty() {
            let mut store = lock_or_recover(probed_channels_store());
            let entry = store.entry(server_addr.clone()).or_default();
            merge_probed_channels(entry, &actions.probed_channels);
            let (mut sb, mut cb, mut bi) = (0usize, 0usize, 0usize);
            for ch in entry.iter() {
                match ch.flow {
                    ChannelFlow::Serverbound => sb += 1,
                    ChannelFlow::Clientbound => cb += 1,
                    _ => bi += 1,
                }
            }
            eprintln!(
                "[nf-bridge] cached {} probed channel(s) for {} (serverbound={}, clientbound={}, bidirectional={})",
                entry.len(),
                server_addr,
                sb,
                cb,
                bi
            );
        }

        let current_threshold = *lock_or_recover(&compression);
        for (fwd_id, fwd_payload) in actions.forward {
            let mut w = lock_or_recover(&client_writer);
            if let Err(e) = write_frame(&mut *w, fwd_id, &fwd_payload, current_threshold) {
                eprintln!(
                    "[nf-bridge] s2c forward write_frame failed (state={state_after:?}, packet_id=0x{fwd_id:02x} ({fwd_id})): {e}"
                );
                break 's2c;
            }
        }
        for (rep_id, rep_payload) in actions.reply_to_sender {
            let mut w = lock_or_recover(&server_writer);
            if let Err(e) = write_frame(&mut *w, rep_id, &rep_payload, current_threshold) {
                eprintln!(
                    "[nf-bridge] s2c reply write_frame failed (state={state_after:?}, packet_id=0x{rep_id:02x} ({rep_id})): {e}"
                );
                break 's2c;
            }
        }

        if let Some(new_threshold) = actions.set_compression {
            *lock_or_recover(&compression) = new_threshold;
        }

        if let Some(session_info) = lifecycle_session {
            for event in actions.lifecycle_events {
                let hooks = global_registry()
                    .read()
                    .map(|reg| match event {
                        crate::translate::LifecycleEvent::Respawn => reg.respawn_hooks(),
                        crate::translate::LifecycleEvent::StartConfiguration => {
                            reg.start_configuration_hooks()
                        }
                    })
                    .unwrap_or_default();
                for hook in hooks {
                    hook(&session_info);
                }
            }
        }

        if actions.disconnect_reason.is_some() {
            {
                let mut w = lock_or_recover(&client_writer);
                let _ = w.flush();
                let _ = w.shutdown(Shutdown::Write);
            }
            let _ = lock_or_recover(&server_writer).shutdown(Shutdown::Both);
            thread::sleep(Duration::from_millis(50));
            break;
        }
    }

    let _ = lock_or_recover(&client_writer).shutdown(Shutdown::Both);
    let _ = lock_or_recover(&server_writer).shutdown(Shutdown::Both);
    let _ = c2s_handle.join();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_non_nf_addresses_untouched_and_intercepts_nf_scheme() {
        assert_eq!(
            resolve_upstream_target("play.hypixel.net:25565"),
            None
        );
        assert_eq!(
            resolve_upstream_target("nf://example.org:25570"),
            Some(UpstreamTarget {
                host: "example.org".into(),
                port: 25570,
            })
        );
        assert_eq!(
            resolve_upstream_target("NF://neoforge.local"),
            Some(UpstreamTarget {
                host: "neoforge.local".into(),
                port: 25565,
            })
        );
        assert_eq!(
            rewrite_join_address("vanilla.example.com:25565"),
            "vanilla.example.com:25565"
        );
    }

    #[test]
    fn rewrites_nf_address_to_loopback_proxy_and_reuses_binding() {
        let first = rewrite_join_address("nf://127.0.0.1:25999");
        let second = rewrite_join_address("nf://127.0.0.1:25999");
        assert!(first.starts_with("127.0.0.1:"));
        assert_eq!(first, second);
    }

    #[test]
    fn end_to_end_tcp_proxy_bridges_777_client_to_767_server_with_config_reply() {
        use crate::api::{self, ChannelFlow, ChannelSpec, PayloadAction};
        use crate::wire::{self, Reader, Writer};

        let chan = "e2e_proxy_test:auth";
        api::register_config_channel(
            ChannelSpec::new(chan, "1", ChannelFlow::Bidirectional, false),
            |_session, data, reply| {
                let mut out = b"ok:".to_vec();
                out.extend_from_slice(data);
                reply.send(chan, &out);
                PayloadAction::Handled
            },
        );

        let server_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server_port = server_listener.local_addr().unwrap().port();
        let server_thread = thread::spawn(move || {
            let (mut sock, _) = server_listener.accept().unwrap();
            sock.set_read_timeout(Some(Duration::from_secs(5))).unwrap();

            // 1. Expect rewritten 767 Handshake.
            let (id, hs) = wire::read_frame(&mut sock, None).unwrap();
            assert_eq!(id, 0x00);
            let mut r = Reader::new(&hs);
            assert_eq!(r.varint().unwrap(), 767);
            assert_eq!(r.string(255).unwrap(), "127.0.0.1");
            assert_eq!(r.u16().unwrap(), server_port);
            assert_eq!(r.varint().unwrap(), 2); // Login

            // 2. Expect LoginHello.
            let (id, hello) = wire::read_frame(&mut sock, None).unwrap();
            assert_eq!(id, 0x00);
            let mut r = Reader::new(&hello);
            assert_eq!(r.string(16).unwrap(), "BridgeTester");

            // 3. Send 767 LoginFinished (trailing strict_error_handling: bool).
            let mut lf = Writer::new();
            lf.bytes(&[0x11; 16]);
            lf.string("BridgeTester");
            lf.varint(0);
            lf.bool(true);
            wire::write_frame(&mut sock, 0x02, &lf.data, None).unwrap();

            // 4. Expect LoginAcknowledged (0x03).
            let (id, _ack) = wire::read_frame(&mut sock, None).unwrap();
            assert_eq!(id, 0x03);

            // 5. Send S2C custom config payload on e2e_proxy_test:auth.
            let mut cfg = Writer::new();
            cfg.string(chan);
            cfg.bytes(b"nonce42");
            wire::write_frame(&mut sock, 0x01, &cfg.data, None).unwrap();

            // 6. Expect C2S PayloadReply from the registered addon handler.
            let (id, reply_pkt) = wire::read_frame(&mut sock, None).unwrap();
            assert_eq!(id, 0x02);
            let mut r = Reader::new(&reply_pkt);
            assert_eq!(r.string(32767).unwrap(), chan);
            assert_eq!(r.rest(), b"ok:nonce42");

            // 7. Send FinishConfiguration (0x03) and wait for client ack before closing socket.
            wire::write_frame(&mut sock, 0x03, &[], None).unwrap();
            let (id, _) = wire::read_frame(&mut sock, None).unwrap();
            assert_eq!(id, 0x03);
        });

        let nf_addr = format!("nf://127.0.0.1:{server_port}");
        let proxy_addr = rewrite_join_address(&nf_addr);
        let mut client = TcpStream::connect(proxy_addr).unwrap();
        client.set_read_timeout(Some(Duration::from_secs(5))).unwrap();

        // Client sends 777 Handshake.
        let mut hs = Writer::new();
        hs.varint(777);
        hs.string("127.0.0.1");
        hs.u16(25565);
        hs.varint(2);
        wire::write_frame(&mut client, 0x00, &hs.data, None).unwrap();

        // Client sends LoginHello.
        let mut hello = Writer::new();
        hello.string("BridgeTester");
        hello.bytes(&[0x11; 16]);
        wire::write_frame(&mut client, 0x00, &hello.data, None).unwrap();

        // Client receives translated 777 LoginFinished (trailing u128 session = 0).
        let (id, lf) = wire::read_frame(&mut client, None).unwrap();
        assert_eq!(id, 0x02);
        let mut r = Reader::new(&lf);
        assert_eq!(r.bytes(16).unwrap(), &[0x11; 16]);
        assert_eq!(r.string(16).unwrap(), "BridgeTester");
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.bytes(16).unwrap(), &[0u8; 16]);

        // Client sends LoginAcknowledged.
        wire::write_frame(&mut client, 0x03, &[], None).unwrap();

        // Proxy sends proactive sunrise:payloads Query and sunrise:menu_extra Query; client answers Offer.
        let (id, _q) = wire::read_frame(&mut client, None).unwrap();
        assert_eq!(id, 0x01);
        let (id, _mq) = wire::read_frame(&mut client, None).unwrap();
        assert_eq!(id, 0x01);
        let mut offer = Writer::new();
        offer.string("sunrise:payloads");
        offer.bytes(&[0x01, 0x01, 0x00]); // Offer, RAW_PROTOCOL=1, 0 entries
        wire::write_frame(&mut client, 0x02, &offer.data, None).unwrap();

        // Client receives echoed Offer (0x01), then FinishConfiguration (0x03).
        let (id, _o) = wire::read_frame(&mut client, None).unwrap();
        assert_eq!(id, 0x01);
        let (id, _fin) = wire::read_frame(&mut client, None).unwrap();
        assert_eq!(id, 0x03);
        wire::write_frame(&mut client, 0x03, &[], None).unwrap();

        drop(client);
        server_thread.join().unwrap();
    }

    #[test]
    fn end_to_end_tcp_proxy_handles_compression_activated_before_login_acknowledged() {
        use crate::wire::{self, Reader, Writer};

        let server_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server_port = server_listener.local_addr().unwrap().port();
        let server_thread = thread::spawn(move || {
            let (mut sock, _) = server_listener.accept().unwrap();
            sock.set_read_timeout(Some(Duration::from_secs(5))).unwrap();

            let (id, _) = wire::read_frame(&mut sock, None).unwrap();
            assert_eq!(id, 0x00); // Handshake
            let (id, _) = wire::read_frame(&mut sock, None).unwrap();
            assert_eq!(id, 0x00); // LoginHello

            // Enable compression (threshold 256) before LoginFinished, like NeoForge/vanilla.
            let mut comp = Writer::new();
            comp.varint(256);
            wire::write_frame(&mut sock, 0x03, &comp.data, None).unwrap();

            let mut lf = Writer::new();
            lf.bytes(&[0x22; 16]);
            lf.string("CompTester");
            lf.varint(0);
            lf.bool(true);
            wire::write_frame(&mut sock, 0x02, &lf.data, Some(256)).unwrap();

            // Expect compressed LoginAcknowledged (0x03).
            let (id, ack) = wire::read_frame(&mut sock, Some(256)).unwrap();
            assert_eq!(id, 0x03);
            assert!(ack.is_empty());

            // Send compressed FinishConfiguration (0x03) and wait for client ack before closing socket.
            wire::write_frame(&mut sock, 0x03, &[], Some(256)).unwrap();
            let (id, _) = wire::read_frame(&mut sock, Some(256)).unwrap();
            assert_eq!(id, 0x03);
        });

        let nf_addr = format!("nf://127.0.0.1:{server_port}");
        let proxy_addr = rewrite_join_address(&nf_addr);
        let mut client = TcpStream::connect(proxy_addr).unwrap();
        client.set_read_timeout(Some(Duration::from_secs(5))).unwrap();

        let mut hs = Writer::new();
        hs.varint(777);
        hs.string("127.0.0.1");
        hs.u16(25565);
        hs.varint(2);
        wire::write_frame(&mut client, 0x00, &hs.data, None).unwrap();

        let mut hello = Writer::new();
        hello.string("CompTester");
        hello.bytes(&[0x22; 16]);
        wire::write_frame(&mut client, 0x00, &hello.data, None).unwrap();

        let (id, comp) = wire::read_frame(&mut client, None).unwrap();
        assert_eq!(id, 0x03);
        let mut r = Reader::new(&comp);
        assert_eq!(r.varint().unwrap(), 256);

        let (id, _lf) = wire::read_frame(&mut client, Some(256)).unwrap();
        assert_eq!(id, 0x02);

        // Client now sends compressed LoginAcknowledged.
        wire::write_frame(&mut client, 0x03, &[], Some(256)).unwrap();

        // Proxy sends proactive sunrise:payloads Query and sunrise:menu_extra Query; client answers Offer.
        let (id, _q) = wire::read_frame(&mut client, Some(256)).unwrap();
        assert_eq!(id, 0x01);
        let (id, _mq) = wire::read_frame(&mut client, Some(256)).unwrap();
        assert_eq!(id, 0x01);
        let mut offer = Writer::new();
        offer.string("sunrise:payloads");
        offer.bytes(&[0x01, 0x01, 0x00]);
        wire::write_frame(&mut client, 0x02, &offer.data, Some(256)).unwrap();

        let (id, _o) = wire::read_frame(&mut client, Some(256)).unwrap();
        assert_eq!(id, 0x01);
        let (id, _fin) = wire::read_frame(&mut client, Some(256)).unwrap();
        assert_eq!(id, 0x03);
        wire::write_frame(&mut client, 0x03, &[], Some(256)).unwrap();

        drop(client);
        server_thread.join().unwrap();
    }

    #[test]
    fn merge_probed_channels_updates_existing_flow_and_version() {
        use crate::api::ChannelFlow;

        let mut cache = vec![ChannelSpec::new(
            "create:toolbox_dispose_all",
            "1",
            ChannelFlow::Bidirectional,
            true,
        )];

        let refined = vec![
            ChannelSpec::new(
                "create:toolbox_dispose_all",
                "6.0.10",
                ChannelFlow::Serverbound,
                true,
            ),
            ChannelSpec::new(
                "sable:stop_tracking_sub_level",
                "1",
                ChannelFlow::Clientbound,
                true,
            ),
        ];

        merge_probed_channels(&mut cache, &refined);

        assert_eq!(cache.len(), 2);
        assert_eq!(cache[0].id, "create:toolbox_dispose_all");
        assert_eq!(cache[0].version, "6.0.10");
        assert_eq!(cache[0].flow, ChannelFlow::Serverbound);
        assert_eq!(cache[1].id, "sable:stop_tracking_sub_level");
        assert_eq!(cache[1].flow, ChannelFlow::Clientbound);
    }

    #[test]
    fn end_to_end_tcp_proxy_mirrors_sunrise_payloads_and_orders_finish_configuration() {
        use crate::translate::configuration::SUNRISE_PAYLOADS_CHANNEL;
        use crate::wire::{self, Reader, Writer};

        let server_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server_port = server_listener.local_addr().unwrap().port();
        let server_thread = thread::spawn(move || {
            let (mut sock, _) = server_listener.accept().unwrap();
            sock.set_read_timeout(Some(Duration::from_secs(5))).unwrap();

            // 1. Handshake + LoginHello
            let (id, _) = wire::read_frame(&mut sock, None).unwrap();
            assert_eq!(id, 0x00);
            let (id, _) = wire::read_frame(&mut sock, None).unwrap();
            assert_eq!(id, 0x00);

            // 2. Send 767 LoginFinished
            let mut lf = Writer::new();
            lf.bytes(&[0x33; 16]);
            lf.string("PayloadTester");
            lf.varint(0);
            lf.bool(true);
            wire::write_frame(&mut sock, 0x02, &lf.data, None).unwrap();

            // 3. Expect LoginAcknowledged (0x03)
            let (id, _) = wire::read_frame(&mut sock, None).unwrap();
            assert_eq!(id, 0x03);

            // 4. Send FinishConfiguration immediately (before client completes sunrise:payloads).
            // Give the client thread a tiny moment to send its Query first so FinishConfiguration
            // exercises the hold-and-release path.
            thread::sleep(Duration::from_millis(50));
            wire::write_frame(&mut sock, 0x03, &[], None).unwrap();

            // 5. Server must NEVER receive sunrise:payloads; next packet from client is FinishConfiguration ack (0x03).
            let (id, _) = wire::read_frame(&mut sock, None).unwrap();
            assert_eq!(id, 0x03);
        });

        let nf_addr = format!("nf://127.0.0.1:{server_port}");
        let proxy_addr = rewrite_join_address(&nf_addr);
        let mut client = TcpStream::connect(proxy_addr).unwrap();
        client.set_read_timeout(Some(Duration::from_secs(5))).unwrap();

        let mut hs = Writer::new();
        hs.varint(777);
        hs.string("127.0.0.1");
        hs.u16(25565);
        hs.varint(2);
        wire::write_frame(&mut client, 0x00, &hs.data, None).unwrap();

        let mut hello = Writer::new();
        hello.string("PayloadTester");
        hello.bytes(&[0x33; 16]);
        wire::write_frame(&mut client, 0x00, &hello.data, None).unwrap();

        let (id, _) = wire::read_frame(&mut client, None).unwrap();
        assert_eq!(id, 0x02); // LoginFinished

        wire::write_frame(&mut client, 0x03, &[], None).unwrap(); // LoginAcknowledged

        // Proxy proactively sends server-initiated sunrise:payloads Query ([0x00, 0x01])
        // immediately upon entering Configuration (Sunrise 26.3 never speaks first).
        let (id, q_reply) = wire::read_frame(&mut client, None).unwrap();
        assert_eq!(id, 0x01);
        let mut qr = Reader::new(&q_reply);
        assert_eq!(qr.string(256).unwrap(), SUNRISE_PAYLOADS_CHANNEL);
        assert_eq!(qr.rest(), &[0x00, 0x01]);
        let (id, mq_reply) = wire::read_frame(&mut client, None).unwrap();
        assert_eq!(id, 0x01);
        let mut mqr = Reader::new(&mq_reply);
        assert_eq!(mqr.string(256).unwrap(), crate::translate::configuration::SUNRISE_MENU_EXTRA_CHANNEL);
        assert_eq!(mqr.rest(), &[0x00, crate::translate::configuration::SUNRISE_MENU_EXTRA_REVISION]);

        // Sleep briefly so server's FinishConfiguration arrives while Offer is still pending.
        thread::sleep(Duration::from_millis(100));

        // Client sends Offer with a required Play payload.
        let mut offer_body = Writer::new();
        offer_body.u8(1); // Control::Offer
        offer_body.u8(1); // RAW_PROTOCOL
        offer_body.varint(1);
        offer_body.u8(1); // Phase::Play
        offer_body.string("geckolib:block_entity_anim_trigger");
        offer_body.u8(0); // Flow::ToClient
        offer_body.string("1+payload-schema.64ddc052391554bd");
        offer_body.bool(false);
        let mut offer_pkt = Writer::new();
        offer_pkt.string(SUNRISE_PAYLOADS_CHANNEL);
        offer_pkt.bytes(&offer_body.data);
        wire::write_frame(&mut client, 0x02, &offer_pkt.data, None).unwrap();

        // Client must receive echoed Offer BEFORE FinishConfiguration.
        let (id, o_reply) = wire::read_frame(&mut client, None).unwrap();
        assert_eq!(id, 0x01);
        let mut or = Reader::new(&o_reply);
        assert_eq!(or.string(256).unwrap(), SUNRISE_PAYLOADS_CHANNEL);
        assert_eq!(or.rest(), offer_body.data.as_slice());

        let (id, _fin) = wire::read_frame(&mut client, None).unwrap();
        assert_eq!(id, 0x03); // FinishConfiguration

        // Client acknowledges FinishConfiguration.
        wire::write_frame(&mut client, 0x03, &[], None).unwrap();

        drop(client);
        server_thread.join().unwrap();
    }

    #[test]
    fn lock_or_recover_survives_poisoned_mutex() {
        let mutex = Arc::new(Mutex::new(42i32));
        let poisoned = Arc::clone(&mutex);
        let _ = thread::spawn(move || {
            let mut guard = poisoned.lock().unwrap();
            *guard = 99;
            panic!("intentional poison");
        })
        .join();
        assert!(mutex.is_poisoned());
        assert_eq!(*lock_or_recover(&mutex), 99);
    }

    #[test]
    fn encode_error_disconnect_formats_login_json_and_config_nbt() {
        use crate::wire::{read_nbt_value, Reader};

        let (login_id, login_body) =
            encode_error_disconnect(ProtocolState::Login, "bad \"pkt\" \\ line\nbreak").unwrap();
        assert_eq!(login_id, crate::translate::login::s2c::DISCONNECT);
        let mut r = Reader::new(&login_body);
        let json = r.string(32767).unwrap();
        assert_eq!(
            json,
            r#"{"text":"Bridge translation error: bad \"pkt\" \\ line\nbreak"}"#
        );
        assert_eq!(r.remaining(), 0);

        let (cfg_id, cfg_body) =
            encode_error_disconnect(ProtocolState::Configuration, "bad registry").unwrap();
        assert_eq!(cfg_id, crate::translate::configuration::s2c_777::DISCONNECT);
        let mut r = Reader::new(&cfg_body);
        let val = read_nbt_value(&mut r).unwrap();
        assert_eq!(
            val.to_plain_text(),
            "Bridge translation error: bad registry"
        );
        assert_eq!(r.remaining(), 0);

        assert_eq!(encode_error_disconnect(ProtocolState::Play, "ignored"), None);
        assert_eq!(
            encode_error_disconnect(ProtocolState::Handshake, "ignored"),
            None
        );
        assert_eq!(
            encode_error_disconnect(ProtocolState::Status, "ignored"),
            None
        );
    }

    #[test]
    fn a_play_packet_that_cannot_be_translated_is_dropped_and_the_session_goes_on() {
        use crate::translate::play;
        use crate::wire::{self, Writer};

        let server_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server_port = server_listener.local_addr().unwrap().port();
        let server_thread = thread::spawn(move || {
            let (mut sock, _) = server_listener.accept().unwrap();
            sock.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            for expected in [0x00, 0x00] {
                assert_eq!(wire::read_frame(&mut sock, None).unwrap().0, expected);
            }
            let mut lf = Writer::new();
            lf.bytes(&[0x44; 16]);
            lf.string("DropTester");
            lf.varint(0);
            lf.bool(true);
            wire::write_frame(&mut sock, 0x02, &lf.data, None).unwrap();
            assert_eq!(wire::read_frame(&mut sock, None).unwrap().0, 0x03);
            wire::write_frame(&mut sock, 0x03, &[], None).unwrap();
            assert_eq!(wire::read_frame(&mut sock, None).unwrap().0, 0x03);

            // Both sides are in Play. A cut-off TeleportEntity, then a KeepAlive.
            wire::write_frame(&mut sock, play::s2c_767::TELEPORT_ENTITY, &[1], None).unwrap();
            wire::write_frame(&mut sock, play::s2c_767::KEEP_ALIVE, &[7; 8], None).unwrap();

            // The client's cut-off MovePlayerPos never arrives, but its KeepAlive does.
            let (id, payload) = wire::read_frame(&mut sock, None).unwrap();
            assert_eq!(id, play::c2s_767::KEEP_ALIVE);
            assert_eq!(payload, vec![7; 8]);
        });

        let proxy_addr = rewrite_join_address(&format!("nf://127.0.0.1:{server_port}")).to_owned();
        let mut client = TcpStream::connect(proxy_addr).unwrap();
        client.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut hs = Writer::new();
        hs.varint(777);
        hs.string("127.0.0.1");
        hs.u16(25565);
        hs.varint(2);
        wire::write_frame(&mut client, 0x00, &hs.data, None).unwrap();
        let mut hello = Writer::new();
        hello.string("DropTester");
        hello.bytes(&[0x44; 16]);
        wire::write_frame(&mut client, 0x00, &hello.data, None).unwrap();
        assert_eq!(wire::read_frame(&mut client, None).unwrap().0, 0x02);
        wire::write_frame(&mut client, 0x03, &[], None).unwrap();
        assert_eq!(wire::read_frame(&mut client, None).unwrap().0, 0x01); // sunrise:payloads Query
        assert_eq!(wire::read_frame(&mut client, None).unwrap().0, 0x01); // sunrise:menu_extra Query
        let mut offer = Writer::new();
        offer.string("sunrise:payloads");
        offer.bytes(&[0x01, 0x01, 0x00]);
        wire::write_frame(&mut client, 0x02, &offer.data, None).unwrap();
        assert_eq!(wire::read_frame(&mut client, None).unwrap().0, 0x01); // Offer
        assert_eq!(wire::read_frame(&mut client, None).unwrap().0, 0x03); // Finish
        wire::write_frame(&mut client, 0x03, &[], None).unwrap();

        let (id, payload) = wire::read_frame(&mut client, None).unwrap();
        assert_eq!(id, play::s2c_777::KEEP_ALIVE);
        assert_eq!(payload, vec![7; 8]);
        wire::write_frame(&mut client, play::c2s_777::MOVE_PLAYER_POS, &[1], None).unwrap();
        wire::write_frame(&mut client, play::c2s_777::KEEP_ALIVE, &[7; 8], None).unwrap();
        drop(client);
        server_thread.join().unwrap();
    }

    #[test]
    fn end_to_end_tcp_proxy_splits_set_slot_cursor_and_player_inventory() {
        use crate::translate::containers::{S2C_777_SET_CURSOR_ITEM, S2C_777_SET_PLAYER_INVENTORY};
        use crate::translate::play;
        use crate::wire::{self, Reader, Writer};

        let server_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server_port = server_listener.local_addr().unwrap().port();
        let server_thread = thread::spawn(move || {
            let (mut sock, _) = server_listener.accept().unwrap();
            sock.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            for expected in [0x00, 0x00] {
                assert_eq!(wire::read_frame(&mut sock, None).unwrap().0, expected);
            }
            let mut lf = Writer::new();
            lf.bytes(&[0x55; 16]);
            lf.string("SlotTester");
            lf.varint(0);
            lf.bool(true);
            wire::write_frame(&mut sock, 0x02, &lf.data, None).unwrap();
            assert_eq!(wire::read_frame(&mut sock, None).unwrap().0, 0x03);
            wire::write_frame(&mut sock, 0x03, &[], None).unwrap();
            assert_eq!(wire::read_frame(&mut sock, None).unwrap().0, 0x03);

            // Play 0x15 window_id = -1 (cursor item) -> 777 SET_CURSOR_ITEM (98).
            let mut cursor = Writer::new();
            cursor.i8(-1);
            cursor.varint(4);
            cursor.i16(-1);
            cursor.varint(3); // count
            cursor.varint(10); // item_id
            cursor.varint(0);
            cursor.varint(0);
            wire::write_frame(&mut sock, play::s2c_767::CONTAINER_SET_SLOT, &cursor.data, None)
                .unwrap();

            // Play 0x15 window_id = -2 (player inventory) -> 777 SET_PLAYER_INVENTORY (110).
            let mut inv = Writer::new();
            inv.i8(-2);
            inv.varint(5);
            inv.i16(7);
            inv.varint(12); // count
            inv.varint(10); // item_id
            inv.varint(0);
            inv.varint(0);
            wire::write_frame(&mut sock, play::s2c_767::CONTAINER_SET_SLOT, &inv.data, None)
                .unwrap();
        });

        let proxy_addr = rewrite_join_address(&format!("nf://127.0.0.1:{server_port}")).to_owned();
        let mut client = TcpStream::connect(proxy_addr).unwrap();
        client.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut hs = Writer::new();
        hs.varint(777);
        hs.string("127.0.0.1");
        hs.u16(25565);
        hs.varint(2);
        wire::write_frame(&mut client, 0x00, &hs.data, None).unwrap();
        let mut hello = Writer::new();
        hello.string("SlotTester");
        hello.bytes(&[0x55; 16]);
        wire::write_frame(&mut client, 0x00, &hello.data, None).unwrap();
        assert_eq!(wire::read_frame(&mut client, None).unwrap().0, 0x02);
        wire::write_frame(&mut client, 0x03, &[], None).unwrap();
        assert_eq!(wire::read_frame(&mut client, None).unwrap().0, 0x01); // sunrise:payloads Query
        assert_eq!(wire::read_frame(&mut client, None).unwrap().0, 0x01); // sunrise:menu_extra Query
        let mut offer = Writer::new();
        offer.string("sunrise:payloads");
        offer.bytes(&[0x01, 0x01, 0x00]);
        wire::write_frame(&mut client, 0x02, &offer.data, None).unwrap();
        assert_eq!(wire::read_frame(&mut client, None).unwrap().0, 0x01); // Offer
        assert_eq!(wire::read_frame(&mut client, None).unwrap().0, 0x03); // Finish
        wire::write_frame(&mut client, 0x03, &[], None).unwrap();

        let (cid, cpayload) = wire::read_frame(&mut client, None).unwrap();
        assert_eq!(cid, S2C_777_SET_CURSOR_ITEM);
        let mut cr = Reader::new(&cpayload);
        assert_eq!(cr.varint().unwrap(), 3);
        assert_eq!(cr.varint().unwrap(), 10);

        let (iid, ipayload) = wire::read_frame(&mut client, None).unwrap();
        assert_eq!(iid, S2C_777_SET_PLAYER_INVENTORY);
        let mut ir = Reader::new(&ipayload);
        assert_eq!(ir.varint().unwrap(), 7);
        assert_eq!(ir.varint().unwrap(), 12);
        assert_eq!(ir.varint().unwrap(), 10);

        drop(client);
        server_thread.join().unwrap();
    }

    #[test]
    fn lifecycle_hooks_can_register_channels_without_deadlocking_over_loopback() {
        use crate::translate::play;
        use crate::wire::{self, Writer};
        use std::sync::atomic::{AtomicUsize, Ordering};

        const PLAYER: &str = "LockFreeHookTester";
        let on_connect = Arc::new(AtomicUsize::new(0));
        let on_respawn = Arc::new(AtomicUsize::new(0));
        let on_reconfig = Arc::new(AtomicUsize::new(0));
        let on_disconnect = Arc::new(AtomicUsize::new(0));

        let c_cnt = Arc::clone(&on_connect);
        let r_cnt = Arc::clone(&on_respawn);
        let s_cnt = Arc::clone(&on_reconfig);
        let d_cnt = Arc::clone(&on_disconnect);

        let reg_chan = |tag: &'static str| {
            crate::api::register_play_channel(
                ChannelSpec::new(
                    format!("locktest:{tag}"),
                    "1",
                    ChannelFlow::Bidirectional,
                    true,
                ),
                |_, _, _| crate::api::PayloadAction::Handled,
            );
        };

        let mut hooks = crate::api::SessionLifecycleHooks::default();
        hooks.on_connect = Some(Arc::new(move |s| {
            if s.player_name == PLAYER {
                reg_chan("connect");
                c_cnt.fetch_add(1, Ordering::SeqCst);
            }
        }));
        hooks.on_respawn = Some(Arc::new(move |s| {
            if s.player_name == PLAYER {
                reg_chan("respawn");
                r_cnt.fetch_add(1, Ordering::SeqCst);
            }
        }));
        hooks.on_start_configuration = Some(Arc::new(move |s| {
            if s.player_name == PLAYER {
                reg_chan("reconfig");
                s_cnt.fetch_add(1, Ordering::SeqCst);
            }
        }));
        hooks.on_disconnect = Some(Arc::new(move |s| {
            if s.player_name == PLAYER {
                reg_chan("disconnect");
                d_cnt.fetch_add(1, Ordering::SeqCst);
            }
        }));
        crate::api::register_session_lifecycle_hooks(hooks);

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server_port = listener.local_addr().unwrap().port();
        let server_thread = thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            sock.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let _ = wire::read_frame(&mut sock, None).unwrap(); // Handshake
            let _ = wire::read_frame(&mut sock, None).unwrap(); // Hello
            let mut login_ok = Writer::new();
            login_ok.bytes(&[0x42; 16]);
            login_ok.string(PLAYER);
            login_ok.varint(0);
            login_ok.bool(false);
            wire::write_frame(&mut sock, 0x02, &login_ok.data, None).unwrap();
            let _ = wire::read_frame(&mut sock, None).unwrap(); // LoginAck
            wire::write_frame(&mut sock, 0x03, &[], None).unwrap(); // FinishConfiguration
            let _ = wire::read_frame(&mut sock, None).unwrap(); // FinishConfiguration Ack

            // Send RESPAWN in Play.
            let mut respawn = Writer::new();
            respawn.varint(0); // dim_type
            respawn.string("minecraft:overworld");
            respawn.i64(0); // seed
            respawn.u8(0); // game_type
            respawn.i8(-1); // prev_game_type
            respawn.bool(false); // is_debug
            respawn.bool(false); // is_flat
            respawn.bool(false); // has_death
            respawn.varint(0); // portal_cooldown
            respawn.u8(0); // data_to_keep
            wire::write_frame(&mut sock, play::s2c_767::RESPAWN, &respawn.data, None).unwrap();

            // Send START_CONFIGURATION in Play.
            wire::write_frame(&mut sock, play::s2c_767::START_CONFIGURATION, &[], None).unwrap();
            thread::sleep(Duration::from_millis(50));
        });

        let proxy_addr = rewrite_join_address(&format!("nf://127.0.0.1:{server_port}")).to_owned();
        let mut client = TcpStream::connect(proxy_addr).unwrap();
        client.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut hs = Writer::new();
        hs.varint(777);
        hs.string("127.0.0.1");
        hs.u16(25565);
        hs.varint(2);
        wire::write_frame(&mut client, 0x00, &hs.data, None).unwrap();
        let mut hello = Writer::new();
        hello.string(PLAYER);
        hello.bytes(&[0x42; 16]);
        wire::write_frame(&mut client, 0x00, &hello.data, None).unwrap();
        assert_eq!(wire::read_frame(&mut client, None).unwrap().0, 0x02); // LoginSuccess
        wire::write_frame(&mut client, 0x03, &[], None).unwrap(); // LoginAck
        assert_eq!(wire::read_frame(&mut client, None).unwrap().0, 0x01); // sunrise:payloads Query
        assert_eq!(wire::read_frame(&mut client, None).unwrap().0, 0x01); // sunrise:menu_extra Query
        let mut offer = Writer::new();
        offer.string("sunrise:payloads");
        offer.bytes(&[0x01, 0x01, 0x00]);
        wire::write_frame(&mut client, 0x02, &offer.data, None).unwrap();
        assert_eq!(wire::read_frame(&mut client, None).unwrap().0, 0x01); // Offer
        assert_eq!(wire::read_frame(&mut client, None).unwrap().0, 0x03); // Finish
        wire::write_frame(&mut client, 0x03, &[], None).unwrap(); // FinishAck -> enters Play

        assert_eq!(wire::read_frame(&mut client, None).unwrap().0, play::s2c_777::RESPAWN);
        assert_eq!(
            wire::read_frame(&mut client, None).unwrap().0,
            play::s2c_777::START_CONFIGURATION
        );
        // Drain the two proactive reconfiguration queries.
        assert_eq!(wire::read_frame(&mut client, None).unwrap().0, 0x01);
        assert_eq!(wire::read_frame(&mut client, None).unwrap().0, 0x01);
        drop(client);
        server_thread.join().unwrap();

        // Wait briefly for DisconnectGuard::drop on the proxy connection thread.
        for _ in 0..50 {
            if on_disconnect.load(Ordering::SeqCst) >= 1 {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }

        assert_eq!(on_connect.load(Ordering::SeqCst), 1);
        assert_eq!(on_respawn.load(Ordering::SeqCst), 1);
        assert_eq!(on_reconfig.load(Ordering::SeqCst), 1);
        assert_eq!(on_disconnect.load(Ordering::SeqCst), 1);
    }
}
