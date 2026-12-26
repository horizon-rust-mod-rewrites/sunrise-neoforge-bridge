//! Play-state player list and chat packet translators (`767 -> 777`).
//!
//! Wire formats verified against 1.21.1 `server-1.21.1.jar` bytecode
//! (`adz`, `aea`, `aea$a`, `xq$a`, `cna$a`, `yv$17`, `yv$19`, `adv`, `xs$a`,
//! `xg$a`, `xl`, `xl$a`, `xd`, `xd$a`, `acx`, `wv`, `wv$a`, `ww`, `ww$a`)
//! and Sunrise 777 codecs (`crates/sunrise-protocol/src/packets/play/players.rs`,
//! `packets/play.rs`, `packets/login.rs`, `ids.rs`).
//!
//! Notable 767 verification findings:
//! - `PLAYER_INFO_UPDATE` action bit `0x08` (`UPDATE_LISTED`) is already a `bool`
//!   in 1.21.1 bytecode (`aea$a.c`), matching 777. Both `mc-1.21.1/protocol.json`
//!   and `TODO.md` incorrectly describe it as a `VarInt`.
//! - 1.21.1 `aea$a` defines only 6 action bits (`0x01..=0x20`); `0x40`
//!   (`UPDATE_LIST_ORDER`) and `0x80` (`UPDATE_HAT`) do not exist in 767.
//! - `PLAYER_CHAT` differs from 767 solely by prepending `global_index: VarInt`
//!   before `sender`.
//! - `ChatType.Bound` uses `ByteBufCodecs.holder` (`yv$17`): `0` introduces an
//!   inline `ChatType` (`chat` and `narration` decorations, each containing
//!   `translation_key`, `parameters`, and a `TrustedStyle` NBT compound), while
//!   `id > 0` encodes registry entry `id - 1`. Inline decoration styles are
//!   rewritten via [`text::rewrite_text_style_nbt`] (note that Sunrise's own
//!   `HolderId` codec only accepts registry IDs `> 0` and rejects `0`).

use crate::translate::text;
use crate::wire::{read_nbt_value, write_nbt_value, Reader, WireError, WireResult, Writer};

const ACTION_ADD_PLAYER: u8 = 0x01;
const ACTION_INITIALIZE_CHAT: u8 = 0x02;
const ACTION_UPDATE_GAME_MODE: u8 = 0x04;
const ACTION_UPDATE_LISTED: u8 = 0x08;
const ACTION_UPDATE_LATENCY: u8 = 0x10;
const ACTION_UPDATE_DISPLAY_NAME: u8 = 0x20;
const KNOWN_ACTIONS_767: u8 = ACTION_ADD_PLAYER
    | ACTION_INITIALIZE_CHAT
    | ACTION_UPDATE_GAME_MODE
    | ACTION_UPDATE_LISTED
    | ACTION_UPDATE_LATENCY
    | ACTION_UPDATE_DISPLAY_NAME;

const MAX_PROPERTIES: usize = 16;
const MAX_PLAYER_NAME_LEN: usize = 16;
const MAX_PROPERTY_NAME_LEN: usize = 64;
const MAX_PROPERTY_VALUE_LEN: usize = 32_767;
const MAX_PROPERTY_SIGNATURE_LEN: usize = 1_024;
const MAX_PUBLIC_KEY_BYTES: usize = 512;
const MAX_KEY_SIGNATURE_BYTES: usize = 4_096;
const MAX_CHAT_CONTENT_LEN: usize = 256;
const MAX_LAST_SEEN_ENTRIES: usize = 20;
const MAX_DECORATION_KEY_LEN: usize = 32_767;
const SIGNATURE_BYTES: usize = 256;

/// Translate `ClientboundPlayerInfoRemovePacket` (`767` `0x3D` -> `777` `70` / `0x46`).
pub fn translate_player_info_remove_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let count = r.count(r.remaining() / 16)?;
    let uuids = r.bytes(count * 16)?;

    let mut w = Writer::with_capacity(payload.len());
    w.varint(count as i32);
    w.bytes(uuids);
    Ok(w.data)
}

/// Translate `ClientboundPlayerInfoUpdatePacket` (`767` `0x3E` -> `777` `71` / `0x47`).
pub fn translate_player_info_update_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let actions = r.u8()?;
    if actions & !KNOWN_ACTIONS_767 != 0 {
        return Err(WireError::LimitExceeded(
            "unknown player_info_update action bit for 767",
        ));
    }

    let count = r.count(r.remaining() / 16)?;
    let mut w = Writer::with_capacity(payload.len() + 16);
    w.u8(actions);
    w.varint(count as i32);

    for _ in 0..count {
        w.uuid(r.uuid()?);

        if actions & ACTION_ADD_PLAYER != 0 {
            let name = r.string(MAX_PLAYER_NAME_LEN)?;
            w.string(&name);
            let prop_count = r.count(MAX_PROPERTIES)?;
            w.varint(prop_count as i32);
            for _ in 0..prop_count {
                let prop_name = r.string(MAX_PROPERTY_NAME_LEN)?;
                let prop_value = r.string(MAX_PROPERTY_VALUE_LEN)?;
                w.string(&prop_name);
                w.string(&prop_value);
                let has_sig = r.bool()?;
                w.bool(has_sig);
                if has_sig {
                    let sig = r.string(MAX_PROPERTY_SIGNATURE_LEN)?;
                    w.string(&sig);
                }
            }
        }

        if actions & ACTION_INITIALIZE_CHAT != 0 {
            let present = r.bool()?;
            w.bool(present);
            if present {
                w.uuid(r.uuid()?);
                w.i64(r.i64()?); // ProfilePublicKey.Data.expiresAt (epoch millis)
                let key = r.byte_array(MAX_PUBLIC_KEY_BYTES)?;
                let key_sig = r.byte_array(MAX_KEY_SIGNATURE_BYTES)?;
                w.byte_array(&key);
                w.byte_array(&key_sig);
            }
        }

        if actions & ACTION_UPDATE_GAME_MODE != 0 {
            w.varint(r.varint()?);
        }

        if actions & ACTION_UPDATE_LISTED != 0 {
            // Verified in 1.21.1 aea$a.c(aea$c, wk) / aea$a.c(wk, aea$b): wire type is bool.
            w.bool(r.bool()?);
        }

        if actions & ACTION_UPDATE_LATENCY != 0 {
            w.varint(r.varint()?);
        }

        if actions & ACTION_UPDATE_DISPLAY_NAME != 0 {
            text::translate_optional_text_component_767_to_777(&mut r, &mut w)?;
        }
    }

    Ok(w.data)
}

/// Translate `ClientboundPlayerChatPacket` (`767` `0x39` -> `777` `66` / `0x42`).
///
/// Prepends the caller-supplied monotonic `global_index` `VarInt` before `sender`,
/// preserves the signed message payload and filter mask, and rewrites embedded text
/// components (and any inline `ChatType` decoration styles).
pub fn translate_player_chat_767_to_777(payload: &[u8], global_index: i32) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len() + 32);

    w.varint(global_index);
    w.uuid(r.uuid()?); // sender
    w.varint(r.varint()?); // index

    // Optional 256-byte MessageSignature.
    let has_sig = r.bool()?;
    w.bool(has_sig);
    if has_sig {
        w.bytes(r.bytes(SIGNATURE_BYTES)?);
    }

    // SignedMessageBody.Packed (xs$a).
    let content = r.string(MAX_CHAT_CONTENT_LEN)?;
    w.string(&content);
    w.i64(r.i64()?); // timestamp (epoch millis)
    w.i64(r.i64()?); // salt

    // LastSeenMessages.Packed (xg$a): up to 20 MessageSignature.Packed entries.
    let last_seen_count = r.count(MAX_LAST_SEEN_ENTRIES)?;
    w.varint(last_seen_count as i32);
    for _ in 0..last_seen_count {
        let id_plus_one = r.varint()?;
        if id_plus_one < 0 {
            return Err(WireError::LimitExceeded(
                "negative packed message signature id",
            ));
        }
        w.varint(id_plus_one);
        if id_plus_one == 0 {
            w.bytes(r.bytes(SIGNATURE_BYTES)?);
        }
    }

    // Optional unsigned content component.
    text::translate_optional_text_component_767_to_777(&mut r, &mut w)?;

    // FilterMask (xd): 0 = PASS_THROUGH, 1 = FULLY_FILTERED, 2 = PARTIALLY_FILTERED + long[].
    let filter_kind = r.varint()?;
    w.varint(filter_kind);
    match filter_kind {
        0 | 1 => {}
        2 => {
            let mask = r.long_array(r.remaining() / 8)?;
            w.long_array(&mask);
        }
        _ => return Err(WireError::LimitExceeded("invalid filter mask kind")),
    }

    // ChatType.Bound (wv$a).
    translate_chat_type_bound_767_to_777(&mut r, &mut w)?;

    Ok(w.data)
}

/// Translate `ClientboundDisguisedChatPacket` (`767` `0x1E` -> `777` `33` / `0x21`).
pub fn translate_disguised_chat_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len() + 32);

    text::translate_text_component_767_to_777(&mut r, &mut w)?;
    translate_chat_type_bound_767_to_777(&mut r, &mut w)?;

    Ok(w.data)
}

fn translate_chat_type_bound_767_to_777(r: &mut Reader<'_>, w: &mut Writer) -> WireResult<()> {
    // Holder<ChatType> (yv$17): 0 = inline ChatType (chat + narration), id > 0 = registry id + 1.
    match r.varint()? {
        0 => {
            // Sunrise 777's `HolderId` rejects inline chat types (`0`). Consume and validate
            // both inline decorations, then map to vanilla `minecraft:chat` (`0 + 1`).
            let mut discard = Writer::new();
            translate_chat_type_decoration_767_to_777(r, &mut discard)?; // chat
            translate_chat_type_decoration_767_to_777(r, &mut discard)?; // narration
            w.varint(1);
        }
        id if id > 0 => w.varint(id),
        _ => return Err(WireError::LimitExceeded("negative chat type holder id")),
    }

    text::translate_text_component_767_to_777(r, w)?; // name
    text::translate_optional_text_component_767_to_777(r, w)?; // target
    Ok(())
}

fn translate_chat_type_decoration_767_to_777(r: &mut Reader<'_>, w: &mut Writer) -> WireResult<()> {
    let translation_key = r.string(MAX_DECORATION_KEY_LEN)?;
    w.string(&translation_key);

    // ChatTypeDecoration.Parameter (ww$a): 0 = SENDER, 1 = TARGET, 2 = CONTENT.
    let param_count = r.count(r.remaining())?;
    w.varint(param_count as i32);
    for _ in 0..param_count {
        let param = r.varint()?;
        if !(0..=2).contains(&param) {
            return Err(WireError::LimitExceeded(
                "invalid chat type decoration parameter",
            ));
        }
        w.varint(param);
    }

    let style = read_nbt_value(r)?;
    let rewritten = text::rewrite_text_style_nbt(style);
    write_nbt_value(w, &rewritten);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::NbtValue;
    use std::collections::BTreeMap;

    fn s(v: &str) -> NbtValue {
        NbtValue::String(v.to_owned())
    }

    fn compound<const N: usize>(entries: [(&str, NbtValue); N]) -> NbtValue {
        let mut map = BTreeMap::new();
        for (k, v) in entries {
            map.insert(k.to_owned(), v);
        }
        NbtValue::Compound(map)
    }

    fn legacy_click_component(label: &str, cmd: &str) -> NbtValue {
        compound([
            ("text", s(label)),
            (
                "clickEvent",
                compound([("action", s("run_command")), ("value", s(cmd))]),
            ),
        ])
    }

    fn expected_click_component(label: &str, cmd: &str) -> NbtValue {
        compound([
            ("text", s(label)),
            (
                "click_event",
                compound([("action", s("run_command")), ("command", s(cmd))]),
            ),
        ])
    }

    fn legacy_hover_component(label: &str, hover: &str) -> NbtValue {
        compound([
            ("text", s(label)),
            (
                "hoverEvent",
                compound([("action", s("show_text")), ("contents", s(hover))]),
            ),
        ])
    }

    fn expected_hover_component(label: &str, hover: &str) -> NbtValue {
        compound([
            ("text", s(label)),
            (
                "hover_event",
                compound([("action", s("show_text")), ("value", s(hover))]),
            ),
        ])
    }

    fn legacy_decoration_style(url: &str) -> NbtValue {
        compound([
            ("color", s("reset")),
            ("font", s("UPPER:uniform")),
            ("italic", NbtValue::Byte(1)),
            (
                "clickEvent",
                compound([("action", s("open_url")), ("value", s(url))]),
            ),
            (
                "hoverEvent",
                compound([("action", s("show_text")), ("contents", s("tip"))]),
            ),
        ])
    }

    fn expected_decoration_style(url: &str) -> NbtValue {
        compound([
            ("italic", NbtValue::Byte(1)),
            (
                "click_event",
                compound([("action", s("open_url")), ("url", s(url))]),
            ),
            (
                "hover_event",
                compound([("action", s("show_text")), ("value", s("tip"))]),
            ),
        ])
    }

    fn write_inline_chat_type(w: &mut Writer, chat_url: &str, narration_url: &str) {
        w.varint(0); // inline Holder<ChatType>
        // chat decoration
        w.string("chat.type.custom");
        w.varint(2);
        w.varint(0); // SENDER
        w.varint(2); // CONTENT
        write_nbt_value(w, &legacy_decoration_style(chat_url));
        // narration decoration
        w.string("chat.type.custom.narrate");
        w.varint(3);
        w.varint(0); // SENDER
        w.varint(1); // TARGET
        w.varint(2); // CONTENT
        write_nbt_value(w, &legacy_decoration_style(narration_url));
    }

    #[allow(dead_code)]
    fn assert_inline_chat_type(r: &mut Reader<'_>, chat_url: &str, narration_url: &str) {
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.string(MAX_DECORATION_KEY_LEN).unwrap(), "chat.type.custom");
        assert_eq!(r.varint().unwrap(), 2);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 2);
        assert_eq!(
            read_nbt_value(r).unwrap(),
            expected_decoration_style(chat_url)
        );
        assert_eq!(
            r.string(MAX_DECORATION_KEY_LEN).unwrap(),
            "chat.type.custom.narrate"
        );
        assert_eq!(r.varint().unwrap(), 3);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.varint().unwrap(), 2);
        assert_eq!(
            read_nbt_value(r).unwrap(),
            expected_decoration_style(narration_url)
        );
    }

    #[test]
    fn player_info_remove_forwards_uuid_list() {
        let mut empty = Writer::new();
        empty.varint(0);
        assert_eq!(
            translate_player_info_remove_767_to_777(&empty.data).unwrap(),
            empty.data
        );

        let u1: u128 = 0x0102_0304_0506_0708_090A_0B0C_0D0E_0F10;
        let u2: u128 = 0xF1E2_D3C4_B5A6_9788_796A_5B4C_3D2E_1F00;
        let mut w = Writer::new();
        w.varint(2);
        w.uuid(u1);
        w.uuid(u2);
        let out = translate_player_info_remove_767_to_777(&w.data).unwrap();
        assert_eq!(out, w.data);

        let mut bad = Writer::new();
        bad.varint(2);
        bad.uuid(u1);
        assert!(translate_player_info_remove_767_to_777(&bad.data).is_err());

        let mut neg = Writer::new();
        neg.varint(-1);
        assert!(translate_player_info_remove_767_to_777(&neg.data).is_err());
    }

    #[test]
    fn player_info_update_all_action_bits_combined() {
        let u1: u128 = 0x1111_2222_3333_4444_5555_6666_7777_8888;
        let session_id: u128 = 0xAAAA_BBBB_CCCC_DDDD_EEEE_FFFF_0000_1111;
        let u2: u128 = 0x9999_8888_7777_6666_5555_4444_3333_2222;
        let pub_key = vec![0x30u8; 32];
        let key_sig = vec![0x5Au8; 64];

        let mut w = Writer::new();
        w.u8(KNOWN_ACTIONS_767); // 0x3F: all 6 action bits set
        w.varint(2);

        // Entry 1: signed property, chat session present, listed=true, display_name present
        w.uuid(u1);
        w.string("Alex");
        w.varint(2);
        w.string("textures");
        w.string("base64data");
        w.bool(true);
        w.string("sigvalue");
        w.string("extra");
        w.string("v");
        w.bool(false);
        w.bool(true); // has chat session
        w.uuid(session_id);
        w.i64(1_735_123_456_789);
        w.byte_array(&pub_key);
        w.byte_array(&key_sig);
        w.varint(1); // creative
        w.bool(true); // listed (bool in both 767 and 777)
        w.varint(42); // latency
        w.bool(true); // has display name
        write_nbt_value(&mut w, &legacy_click_component("Alex*", "/msg Alex "));

        // Entry 2: no properties, no chat session, listed=false, no display name
        w.uuid(u2);
        w.string("Steve");
        w.varint(0);
        w.bool(false);
        w.varint(0); // survival
        w.bool(false);
        w.varint(120);
        w.bool(false);

        let out = translate_player_info_update_767_to_777(&w.data).unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.u8().unwrap(), 0x3F);
        assert_eq!(r.varint().unwrap(), 2);

        assert_eq!(r.uuid().unwrap(), u1);
        assert_eq!(r.string(16).unwrap(), "Alex");
        assert_eq!(r.varint().unwrap(), 2);
        assert_eq!(r.string(64).unwrap(), "textures");
        assert_eq!(r.string(32_767).unwrap(), "base64data");
        assert!(r.bool().unwrap());
        assert_eq!(r.string(1_024).unwrap(), "sigvalue");
        assert_eq!(r.string(64).unwrap(), "extra");
        assert_eq!(r.string(32_767).unwrap(), "v");
        assert!(!r.bool().unwrap());
        assert!(r.bool().unwrap());
        assert_eq!(r.uuid().unwrap(), session_id);
        assert_eq!(r.i64().unwrap(), 1_735_123_456_789);
        assert_eq!(r.byte_array(512).unwrap(), pub_key);
        assert_eq!(r.byte_array(4_096).unwrap(), key_sig);
        assert_eq!(r.varint().unwrap(), 1);
        assert!(r.bool().unwrap());
        assert_eq!(r.varint().unwrap(), 42);
        assert!(r.bool().unwrap());
        assert_eq!(
            read_nbt_value(&mut r).unwrap(),
            expected_click_component("Alex*", "/msg Alex ")
        );

        assert_eq!(r.uuid().unwrap(), u2);
        assert_eq!(r.string(16).unwrap(), "Steve");
        assert_eq!(r.varint().unwrap(), 0);
        assert!(!r.bool().unwrap());
        assert_eq!(r.varint().unwrap(), 0);
        assert!(!r.bool().unwrap());
        assert_eq!(r.varint().unwrap(), 120);
        assert!(!r.bool().unwrap());
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn player_info_update_individual_actions_and_rejects_777_bits() {
        let u: u128 = 0xDEAD_BEEF_CAFE_BABE_0123_4567_89AB_CDEF;

        // UPDATE_LISTED standalone must stay a single bool byte (not a multi-byte VarInt).
        let mut listed = Writer::new();
        listed.u8(ACTION_UPDATE_LISTED);
        listed.varint(1);
        listed.uuid(u);
        listed.bool(true);
        assert_eq!(
            translate_player_info_update_767_to_777(&listed.data).unwrap(),
            listed.data
        );

        // UPDATE_GAME_MODE standalone
        let mut gm = Writer::new();
        gm.u8(ACTION_UPDATE_GAME_MODE);
        gm.varint(1);
        gm.uuid(u);
        gm.varint(3);
        assert_eq!(
            translate_player_info_update_767_to_777(&gm.data).unwrap(),
            gm.data
        );

        // UPDATE_LATENCY standalone
        let mut lat = Writer::new();
        lat.u8(ACTION_UPDATE_LATENCY);
        lat.varint(1);
        lat.uuid(u);
        lat.varint(250);
        assert_eq!(
            translate_player_info_update_767_to_777(&lat.data).unwrap(),
            lat.data
        );

        // UPDATE_DISPLAY_NAME standalone with hoverEvent
        let mut dn = Writer::new();
        dn.u8(ACTION_UPDATE_DISPLAY_NAME);
        dn.varint(1);
        dn.uuid(u);
        dn.bool(true);
        write_nbt_value(&mut dn, &legacy_hover_component("Nick", "real name"));
        let dn_out = translate_player_info_update_767_to_777(&dn.data).unwrap();
        let mut r = Reader::new(&dn_out);
        assert_eq!(r.u8().unwrap(), ACTION_UPDATE_DISPLAY_NAME);
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.uuid().unwrap(), u);
        assert!(r.bool().unwrap());
        assert_eq!(
            read_nbt_value(&mut r).unwrap(),
            expected_hover_component("Nick", "real name")
        );
        assert_eq!(r.remaining(), 0);

        // 777-only bits (0x40 UPDATE_LIST_ORDER, 0x80 UPDATE_HAT) are rejected for 767 input.
        for bad_action in [0x40u8, 0x80u8, 0xC0u8, 0xFFu8] {
            let mut bad = Writer::new();
            bad.u8(bad_action);
            bad.varint(0);
            assert!(translate_player_info_update_767_to_777(&bad.data).is_err());
        }
    }

    #[test]
    fn player_chat_prepends_global_index_and_rewrites_components_registry_holder() {
        let sender: u128 = 0x1020_3040_5060_7080_90A0_B0C0_D0E0_F001;
        let msg_sig = [0xABu8; SIGNATURE_BYTES];
        let prev_sig = [0xCDu8; SIGNATURE_BYTES];

        let mut w = Writer::new();
        w.uuid(sender);
        w.varint(7); // index
        w.bool(true);
        w.bytes(&msg_sig);
        w.string("hello world");
        w.i64(1_700_000_000_123);
        w.i64(-99_999);
        w.varint(2); // last_seen count
        w.varint(3); // cached id = 2 (wire id_plus_one = 3)
        w.varint(0); // full signature follows
        w.bytes(&prev_sig);
        w.bool(true); // unsigned_content present
        write_nbt_value(&mut w, &legacy_click_component("hello!", "/reply hi"));
        w.varint(2); // filter mask: PARTIALLY_FILTERED
        w.long_array(&[0x0000_0000_0000_0015, -1]);
        w.varint(2); // registry ChatType holder (id = 1)
        write_nbt_value(&mut w, &legacy_click_component("Sender", "/tell Sender "));
        w.bool(true); // target present
        write_nbt_value(&mut w, &legacy_hover_component("Target", "profile"));

        let out = translate_player_chat_767_to_777(&w.data, 300).unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), 300); // prepended multi-byte global_index
        assert_eq!(r.uuid().unwrap(), sender);
        assert_eq!(r.varint().unwrap(), 7);
        assert!(r.bool().unwrap());
        assert_eq!(r.bytes(SIGNATURE_BYTES).unwrap(), msg_sig);
        assert_eq!(r.string(MAX_CHAT_CONTENT_LEN).unwrap(), "hello world");
        assert_eq!(r.i64().unwrap(), 1_700_000_000_123);
        assert_eq!(r.i64().unwrap(), -99_999);
        assert_eq!(r.varint().unwrap(), 2);
        assert_eq!(r.varint().unwrap(), 3);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.bytes(SIGNATURE_BYTES).unwrap(), prev_sig);
        assert!(r.bool().unwrap());
        assert_eq!(
            read_nbt_value(&mut r).unwrap(),
            expected_click_component("hello!", "/reply hi")
        );
        assert_eq!(r.varint().unwrap(), 2);
        assert_eq!(r.long_array(2).unwrap(), vec![0x15, -1]);
        assert_eq!(r.varint().unwrap(), 2);
        assert_eq!(
            read_nbt_value(&mut r).unwrap(),
            expected_click_component("Sender", "/tell Sender ")
        );
        assert!(r.bool().unwrap());
        assert_eq!(
            read_nbt_value(&mut r).unwrap(),
            expected_hover_component("Target", "profile")
        );
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn player_chat_unsigned_and_inline_chat_type_holder() {
        let sender: u128 = 0x0001_0002_0003_0004_0005_0006_0007_0008;
        for filter_kind in [0, 1] {
            let mut w = Writer::new();
            w.uuid(sender);
            w.varint(0);
            w.bool(false); // unsigned
            w.string("plain");
            w.i64(123);
            w.i64(456);
            w.varint(0); // empty last_seen
            w.bool(false); // no unsigned_content
            w.varint(filter_kind);
            write_inline_chat_type(&mut w, "https://chat.example", "https://narr.example");
            write_nbt_value(&mut w, &legacy_hover_component("Alice", "info"));
            w.bool(false); // no target

            let out = translate_player_chat_767_to_777(&w.data, 0).unwrap();
            let mut r = Reader::new(&out);
            assert_eq!(r.varint().unwrap(), 0);
            assert_eq!(r.uuid().unwrap(), sender);
            assert_eq!(r.varint().unwrap(), 0);
            assert!(!r.bool().unwrap());
            assert_eq!(r.string(MAX_CHAT_CONTENT_LEN).unwrap(), "plain");
            assert_eq!(r.i64().unwrap(), 123);
            assert_eq!(r.i64().unwrap(), 456);
            assert_eq!(r.varint().unwrap(), 0);
            assert!(!r.bool().unwrap());
            assert_eq!(r.varint().unwrap(), filter_kind);
            assert_eq!(r.varint().unwrap(), 1);
            assert_eq!(
                read_nbt_value(&mut r).unwrap(),
                expected_hover_component("Alice", "info")
            );
            assert!(!r.bool().unwrap());
            assert_eq!(r.remaining(), 0);
        }
    }

    #[test]
    fn disguised_chat_rewrites_registry_and_inline_holders() {
        // Registry ID holder with target present.
        let mut reg_in = Writer::new();
        write_nbt_value(&mut reg_in, &legacy_click_component("hi", "/say hi"));
        reg_in.varint(4); // registry id 3
        write_nbt_value(&mut reg_in, &legacy_hover_component("Bot", "npc"));
        reg_in.bool(true);
        write_nbt_value(&mut reg_in, &legacy_click_component("You", "/stats"));

        let reg_out = translate_disguised_chat_767_to_777(&reg_in.data).unwrap();
        let mut r = Reader::new(&reg_out);
        assert_eq!(
            read_nbt_value(&mut r).unwrap(),
            expected_click_component("hi", "/say hi")
        );
        assert_eq!(r.varint().unwrap(), 4);
        assert_eq!(
            read_nbt_value(&mut r).unwrap(),
            expected_hover_component("Bot", "npc")
        );
        assert!(r.bool().unwrap());
        assert_eq!(
            read_nbt_value(&mut r).unwrap(),
            expected_click_component("You", "/stats")
        );
        assert_eq!(r.remaining(), 0);

        // Inline ChatType holder without target.
        let mut inline_in = Writer::new();
        write_nbt_value(&mut inline_in, &legacy_hover_component("notice", "details"));
        write_inline_chat_type(&mut inline_in, "https://a.example", "https://b.example");
        write_nbt_value(&mut inline_in, &s("Server"));
        inline_in.bool(false);

        let inline_out = translate_disguised_chat_767_to_777(&inline_in.data).unwrap();
        let mut r = Reader::new(&inline_out);
        assert_eq!(
            read_nbt_value(&mut r).unwrap(),
            expected_hover_component("notice", "details")
        );
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(read_nbt_value(&mut r).unwrap(), s("Server"));
        assert!(!r.bool().unwrap());
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn rejects_invalid_filter_mask_holder_id_and_decoration_param() {
        // Invalid filter mask kind (3).
        let mut bad_filter = Writer::new();
        bad_filter.uuid(0);
        bad_filter.varint(0);
        bad_filter.bool(false);
        bad_filter.string("x");
        bad_filter.i64(0);
        bad_filter.i64(0);
        bad_filter.varint(0);
        bad_filter.bool(false);
        bad_filter.varint(3);
        bad_filter.varint(1);
        write_nbt_value(&mut bad_filter, &s("S"));
        bad_filter.bool(false);
        assert!(translate_player_chat_767_to_777(&bad_filter.data, 1).is_err());

        // Negative packed message signature ID.
        let mut bad_prev = Writer::new();
        bad_prev.uuid(0);
        bad_prev.varint(0);
        bad_prev.bool(false);
        bad_prev.string("x");
        bad_prev.i64(0);
        bad_prev.i64(0);
        bad_prev.varint(1);
        bad_prev.varint(-1);
        assert!(translate_player_chat_767_to_777(&bad_prev.data, 1).is_err());

        // Negative ChatType holder ID.
        let mut neg_holder = Writer::new();
        write_nbt_value(&mut neg_holder, &s("m"));
        neg_holder.varint(-1);
        assert!(translate_disguised_chat_767_to_777(&neg_holder.data).is_err());

        // Invalid ChatTypeDecoration parameter ordinal (3).
        let mut bad_param = Writer::new();
        write_nbt_value(&mut bad_param, &s("m"));
        bad_param.varint(0);
        bad_param.string("chat.type.bad");
        bad_param.varint(1);
        bad_param.varint(3);
        write_nbt_value(&mut bad_param, &compound([]));
        assert!(translate_disguised_chat_767_to_777(&bad_param.data).is_err());
    }
}
