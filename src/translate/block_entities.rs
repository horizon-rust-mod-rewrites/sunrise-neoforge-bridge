//! `767 -> 777` block entity type and NBT translator (`ClientboundBlockEntityDataPacket`).
//!
//! Verified against:
//! - MC `1.21.1` (`767`): `mc-reports/1.21.1/generated/reports/packets.json`
//!   (`minecraft:block_entity_data` = `0x07`), `registries.json` (`minecraft:block_entity_type`,
//!   IDs `0..=43`).
//! - Sunrise `26.3` (`777`):
//!   - `sunrise-protocol/src/ids.rs` (`BLOCK_ENTITY_DATA = 6`)
//!   - `sunrise-protocol/src/packets/play.rs` (`BlockEntityData { pos: Pos, kind: VarInt, tag: TrustedCompound }`)
//!   - `sunrise-protocol/src/buf.rs` (`TrustedCompound` strictly requires a `TAG_Compound` root
//!     and rejects `TAG_End`)
//!   - `sunrise-game-data/src/block_entity_nbt.rs` (canonical 26.3 field schemas)
//!   - `sunrise-world/src/datafix/{text,fixes_b,fixes_c}.rs` (JSON->NBT text unflattening,
//!     `Lock`->`lock`, furnace burn-time renames, `decorated_pot` `sherds` list->compound,
//!     `minecraft:chain`->`minecraft:iron_chain`, removed `minecraft:bed`).

use std::collections::BTreeMap;

use crate::diag;
use crate::remap::RemapTable;
use crate::translate::text;
use crate::vanilla_registries::map_vanilla_block_entity_type_767_to_777;
use crate::wire::{read_nbt_value, write_nbt_value, NbtValue, Reader, WireResult, Writer};

/// Highest vanilla `minecraft:block_entity_type` protocol ID in MC `1.21.1` (`767`):
/// `minecraft:vault` (`43`).
pub const VANILLA_1_21_1_MAX_BLOCK_ENTITY_TYPE_ID: i32 = 43;

/// `1.21.1` (`767`) `minecraft:block_entity_type` protocol IDs referenced by NBT translation.
mod be_767 {
    pub const FURNACE: i32 = 0;
    pub const CHEST: i32 = 1;
    pub const TRAPPED_CHEST: i32 = 2;
    pub const JUKEBOX: i32 = 4;
    pub const DISPENSER: i32 = 5;
    pub const DROPPER: i32 = 6;
    pub const SIGN: i32 = 7;
    pub const HANGING_SIGN: i32 = 8;
    pub const BREWING_STAND: i32 = 11;
    pub const ENCHANTING_TABLE: i32 = 12;
    pub const BEACON: i32 = 14;
    pub const SKULL: i32 = 15;
    pub const HOPPER: i32 = 17;
    pub const BANNER: i32 = 19;
    pub const COMMAND_BLOCK: i32 = 22;
    pub const SHULKER_BOX: i32 = 23;
    #[cfg(test)]
    pub const BED: i32 = 24;
    pub const BARREL: i32 = 26;
    pub const SMOKER: i32 = 27;
    pub const BLAST_FURNACE: i32 = 28;
    pub const LECTERN: i32 = 29;
    pub const CAMPFIRE: i32 = 32;
    pub const CHISELED_BOOKSHELF: i32 = 38;
    pub const BRUSHABLE_BLOCK: i32 = 39;
    pub const DECORATED_POT: i32 = 40;
    pub const CRAFTER: i32 = 41;
    pub const VAULT: i32 = 43;
}

/// Maximum nesting depth when parsing JSON text components or normalizing nested items.
const MAX_JSON_DEPTH: usize = 128;
const MAX_ITEM_DEPTH: usize = 64;

/// Map a `767` `minecraft:block_entity_type` protocol ID to `777`.
///
/// Verified vanilla `767 -> 777` shifts (matching `BLOCK_ENTITY_TYPE_RUNS_767_TO_777`):
/// - `0..=9` (`furnace`..`mob_spawner`) -> unchanged (`0..=9`)
/// - `10..=23` (`piston`..`shulker_box`) -> `+1` (`11..=24`; `creaking_heart` inserted at `10`)
/// - `24` (`minecraft:bed`) -> `None` (removed in `777`)
/// - `25..=38` (`conduit`..`chiseled_bookshelf`) -> unchanged (`25..=38`; `+1` and `-1` cancel)
/// - `39..=43` (`brushable_block`..`vault`) -> `+1` (`40..=44`; `shelf` inserted at `39`)
/// - `>= 44` (unmapped modded types) -> `None` (dropped to avoid colliding with `777` vanilla IDs
///   `44..=48` or referencing unregistered entries)
/// - `< 0` -> `None`
#[allow(dead_code)]
pub fn translate_block_entity_type_767_to_777(be_type_767: i32) -> Option<i32> {
    if !(0..=VANILLA_1_21_1_MAX_BLOCK_ENTITY_TYPE_ID).contains(&be_type_767) {
        return None;
    }
    map_vanilla_block_entity_type_767_to_777(be_type_767)
}

/// Translate `BLOCK_ENTITY_DATA` (`0x07` in `767` -> `6` in `777`).
///
/// Reads `(pos: i64, be_type: VarInt, nbt)`. Returns `Ok(None)` when the block entity type was
/// removed in `777` (currently `minecraft:bed`, ID `24`) or is an unmapped modded type (`>= 44`),
/// logging a deduplicated warning. Empty (`NbtValue::End`) or non-compound roots are upgraded to
/// an empty `NbtValue::Compound` because `777` uses `TrustedCompound`.
pub fn translate_block_entity_data_767_to_777(
    payload: &[u8],
    remap: &RemapTable,
) -> WireResult<Option<Vec<u8>>> {
    let mut r = Reader::new(payload);
    let pos = r.i64()?;
    let be_type_767 = r.varint()?;
    let nbt = read_nbt_value(&mut r)?;

    let Some(be_type_777) = remap.remap_block_entity_type(be_type_767) else {
        let name = remap
            .block_entity_type_name(be_type_767)
            .unwrap_or_else(|| format!("unknown:block_entity_{be_type_767}"));
        diag::warn_once(
            "dropped_block_entity",
            &name,
            &format!("dropping BLOCK_ENTITY_DATA for unmapped/removed block entity '{name}' (wire id {be_type_767})"),
        );
        return Ok(None);
    };

    let canonical_767 = remap
        .canonical_vanilla_block_entity_767(be_type_767)
        .unwrap_or(be_type_767);
    let translated_nbt = translate_block_entity_nbt(canonical_767, nbt);
    let mut w = Writer::with_capacity(payload.len() + 16);
    w.i64(pos);
    w.varint(be_type_777);
    write_nbt_value(&mut w, &translated_nbt);
    Ok(Some(w.data))
}

/// Translate a `767` block entity NBT payload into `777`-compatible NBT.
///
/// `NbtValue::End` and any non-compound roots become an empty `NbtValue::Compound` because
/// Sunrise `26.3` `ClientboundBlockEntityDataPacket` enforces `TrustedCompound` (which rejects
/// `TAG_End`).
pub fn translate_block_entity_nbt(be_type_767: i32, nbt: NbtValue) -> NbtValue {
    let NbtValue::Compound(mut map) = nbt else {
        return NbtValue::Compound(BTreeMap::new());
    };

    // Text components: `CustomName` is used by BaseContainerBlockEntity, enchanting_table,
    // beacon, banner, and command_block (and occasionally custom/modded block entities).
    if let Some(name) = map.remove("CustomName") {
        map.insert("CustomName".to_owned(), rewrite_text_field(name));
    }

    match be_type_767 {
        be_767::SIGN | be_767::HANGING_SIGN => {
            rewrite_sign_side(&mut map, "front_text");
            rewrite_sign_side(&mut map, "back_text");
        }
        be_767::FURNACE | be_767::SMOKER | be_767::BLAST_FURNACE => {
            translate_legacy_lock(&mut map);
            translate_furnace_burn_times(&mut map);
            normalize_items_list(&mut map, "Items", 0);
        }
        be_767::CHEST
        | be_767::TRAPPED_CHEST
        | be_767::DISPENSER
        | be_767::DROPPER
        | be_767::BREWING_STAND
        | be_767::HOPPER
        | be_767::SHULKER_BOX
        | be_767::BARREL
        | be_767::CRAFTER => {
            translate_legacy_lock(&mut map);
            normalize_items_list(&mut map, "Items", 0);
        }
        be_767::BEACON | be_767::ENCHANTING_TABLE => {
            if be_type_767 == be_767::BEACON {
                translate_legacy_lock(&mut map);
            }
        }
        be_767::SKULL => {
            // `skull` uses lowercase snake_case `custom_name` in both 1.21.1 and 26.3.
            if let Some(name) = map.remove("custom_name") {
                map.insert("custom_name".to_owned(), rewrite_text_field(name));
            }
        }
        be_767::BANNER => {
            if matches!(map.get("patterns"), Some(NbtValue::List(list)) if list.is_empty()) {
                map.remove("patterns");
            }
        }
        be_767::COMMAND_BLOCK => {
            if let Some(output) = map.remove("LastOutput") {
                map.insert("LastOutput".to_owned(), rewrite_text_field(output));
            }
        }
        be_767::JUKEBOX => {
            normalize_item_field(&mut map, "RecordItem", 0);
        }
        be_767::LECTERN => {
            normalize_item_field(&mut map, "Book", 0);
        }
        be_767::CAMPFIRE | be_767::CHISELED_BOOKSHELF => {
            normalize_items_list(&mut map, "Items", 0);
        }
        be_767::BRUSHABLE_BLOCK => {
            normalize_item_field(&mut map, "item", 0);
        }
        be_767::DECORATED_POT => {
            if let Some(sherds) = map.remove("sherds") {
                map.insert("sherds".to_owned(), unpack_pot_decorations(sherds));
            }
            normalize_item_field(&mut map, "item", 0);
        }
        be_767::VAULT => {
            if let Some(NbtValue::Compound(config)) = map.get_mut("config") {
                normalize_item_field(config, "key_item", 0);
            }
            if let Some(NbtValue::Compound(shared)) = map.get_mut("shared_data") {
                normalize_item_field(shared, "display_item", 0);
            }
        }
        _ => {
            // For modded or other block entities, safely normalize any standard container/item
            // fields if present without disturbing custom schemas.
            translate_legacy_lock(&mut map);
            normalize_items_list(&mut map, "Items", 0);
            normalize_item_field(&mut map, "item", 0);
            normalize_item_field(&mut map, "Book", 0);
            normalize_item_field(&mut map, "RecordItem", 0);
        }
    }

    NbtValue::Compound(map)
}

fn rewrite_sign_side(map: &mut BTreeMap<String, NbtValue>, key: &str) {
    let Some(NbtValue::Compound(side)) = map.get_mut(key) else {
        return;
    };
    for list_key in ["messages", "filtered_messages"] {
        if let Some(NbtValue::List(lines)) = side.remove(list_key) {
            let rewritten: Vec<NbtValue> = lines.into_iter().map(rewrite_text_field).collect();
            side.insert(
                list_key.to_owned(),
                NbtValue::List(homogenize_text_list(rewritten)),
            );
        }
    }
}

/// Convert legacy `1.21.1` `Lock: "Key"` string into `26.3` `lock: {components: {"minecraft:custom_name": "Key"}}`.
/// Drops empty `Lock: ""` (matching DataFix `4068` + `4176`).
fn translate_legacy_lock(map: &mut BTreeMap<String, NbtValue>) {
    if map.contains_key("lock") {
        return;
    }
    let Some(NbtValue::String(name)) = map.get("Lock").cloned() else {
        return;
    };
    map.remove("Lock");
    if name.is_empty() {
        return;
    }
    let mut components = BTreeMap::new();
    components.insert("minecraft:custom_name".to_owned(), NbtValue::String(name));
    let mut lock = BTreeMap::new();
    lock.insert("components".to_owned(), NbtValue::Compound(components));
    map.insert("lock".to_owned(), NbtValue::Compound(lock));
}

/// Rename furnace `1.21.1` burn-time keys to `26.3` snake_case names (DataFix `4181`).
fn translate_furnace_burn_times(map: &mut BTreeMap<String, NbtValue>) {
    for (old, new) in [
        ("CookTime", "cooking_time_spent"),
        ("CookTimeTotal", "cooking_total_time"),
        ("BurnTime", "lit_time_remaining"),
    ] {
        if !map.contains_key(new) {
            if let Some(val) = map.remove(old) {
                map.insert(new.to_owned(), val);
            }
        }
    }
    if !map.contains_key("lit_total_time") {
        if let Some(lit) = map.get("lit_time_remaining").cloned() {
            map.insert("lit_total_time".to_owned(), lit);
        }
    }
}

/// Convert `1.21.1` `sherds` / `minecraft:pot_decorations` list (`[back, left, right, front]`)
/// into `26.3` compound `{back: {id}, left: {id}, right: {id}, front: {id}}` (DataFix `4996`).
fn unpack_pot_decorations(val: NbtValue) -> NbtValue {
    let NbtValue::List(items) = val else {
        return val;
    };
    let mut ids = Vec::with_capacity(items.len());
    for item in &items {
        let NbtValue::String(s) = item else {
            return NbtValue::List(items);
        };
        if s.is_empty() {
            return NbtValue::List(items);
        }
        ids.push(s.as_str());
    }
    let mut out = BTreeMap::new();
    for (idx, side) in ["back", "left", "right", "front"].iter().enumerate() {
        let raw_id = ids.get(idx).copied().unwrap_or("minecraft:brick");
        let id = rename_item_id_767_to_777(raw_id);
        let mut entry = BTreeMap::new();
        entry.insert("id".to_owned(), NbtValue::String(id));
        out.insert((*side).to_owned(), NbtValue::Compound(entry));
    }
    NbtValue::Compound(out)
}

fn normalize_items_list(map: &mut BTreeMap<String, NbtValue>, key: &str, depth: usize) {
    if depth > MAX_ITEM_DEPTH {
        return;
    }
    if let Some(NbtValue::List(items)) = map.remove(key) {
        let normalized = items
            .into_iter()
            .map(|entry| normalize_item_stack_nbt(entry, depth + 1))
            .collect();
        map.insert(key.to_owned(), NbtValue::List(normalized));
    }
}

fn normalize_item_field(map: &mut BTreeMap<String, NbtValue>, key: &str, depth: usize) {
    if depth > MAX_ITEM_DEPTH {
        return;
    }
    if let Some(item) = map.remove(key) {
        map.insert(key.to_owned(), normalize_item_stack_nbt(item, depth + 1));
    }
}

fn normalize_item_stack_nbt(val: NbtValue, depth: usize) -> NbtValue {
    if depth > MAX_ITEM_DEPTH {
        return val;
    }
    let NbtValue::Compound(mut map) = val else {
        return val;
    };
    if let Some(NbtValue::String(raw_id)) = map.remove("id") {
        map.insert(
            "id".to_owned(),
            NbtValue::String(rename_item_id_767_to_777(&raw_id)),
        );
    }
    if let Some(NbtValue::Compound(components)) = map.get_mut("components") {
        for name_key in ["minecraft:custom_name", "minecraft:item_name"] {
            if let Some(val) = components.remove(name_key) {
                components.insert(name_key.to_owned(), rewrite_text_field(val));
            }
        }
        if let Some(NbtValue::List(lore)) = components.remove("minecraft:lore") {
            let rewritten: Vec<NbtValue> = lore.into_iter().map(rewrite_text_field).collect();
            components.insert(
                "minecraft:lore".to_owned(),
                NbtValue::List(homogenize_text_list(rewritten)),
            );
        }
        if let Some(NbtValue::Compound(book)) = components.get_mut("minecraft:written_book_content")
        {
            if let Some(NbtValue::List(pages)) = book.remove("pages") {
                book.insert("pages".to_owned(), rewrite_book_pages(pages));
            }
        }
        if let Some(pots) = components.remove("minecraft:pot_decorations") {
            components.insert(
                "minecraft:pot_decorations".to_owned(),
                unpack_pot_decorations(pots),
            );
        }
        if let Some(NbtValue::List(entries)) = components.remove("minecraft:container") {
            let updated = entries
                .into_iter()
                .map(|entry| {
                    if let NbtValue::Compound(mut emap) = entry {
                        normalize_item_field(&mut emap, "item", depth + 1);
                        NbtValue::Compound(emap)
                    } else {
                        entry
                    }
                })
                .collect();
            components.insert("minecraft:container".to_owned(), NbtValue::List(updated));
        }
    }
    NbtValue::Compound(map)
}

fn rewrite_book_pages(pages: Vec<NbtValue>) -> NbtValue {
    let mut tagged = Vec::with_capacity(pages.len());
    let mut any_filterable = false;
    let mut any_compound = false;

    for page in pages {
        match page {
            NbtValue::Compound(mut pmap) if pmap.contains_key("raw") => {
                any_filterable = true;
                any_compound = true;
                let mut entry = BTreeMap::new();
                if let Some(raw) = pmap.remove("raw") {
                    entry.insert("raw".to_owned(), rewrite_text_field(raw));
                }
                if let Some(filtered) = pmap.remove("filtered") {
                    entry.insert("filtered".to_owned(), rewrite_text_field(filtered));
                }
                tagged.push((true, NbtValue::Compound(entry)));
            }
            other => {
                let rewritten = rewrite_text_field(other);
                if !matches!(rewritten, NbtValue::String(_)) {
                    any_compound = true;
                }
                tagged.push((false, rewritten));
            }
        }
    }

    if any_filterable {
        let out = tagged
            .into_iter()
            .map(|(is_filterable, val)| {
                if is_filterable {
                    val
                } else {
                    let mut entry = BTreeMap::new();
                    entry.insert("raw".to_owned(), val);
                    NbtValue::Compound(entry)
                }
            })
            .collect();
        NbtValue::List(out)
    } else if any_compound {
        let raw_vals: Vec<NbtValue> = tagged.into_iter().map(|(_, val)| val).collect();
        NbtValue::List(homogenize_text_list(raw_vals))
    } else {
        NbtValue::List(tagged.into_iter().map(|(_, val)| val).collect())
    }
}

fn rename_item_id_767_to_777(raw: &str) -> String {
    match raw {
        "minecraft:chain" | "chain" => "minecraft:iron_chain".to_owned(),
        other => other.to_owned(),
    }
}

/// Rewrite a block-entity text component field that in `1.21.1` may be either:
/// - a JSON-encoded text component string (`'"plain"'`, `'{"text":"hi","clickEvent":...}'`, `'[{...}]'`),
/// - a plain unquoted literal string (`'Hello'`), or
/// - an already-structured NBT compound/list.
///
/// Rewrites into `777` `ComponentSerialization.CODEC` form via [`text::rewrite_text_component_nbt`],
/// simplifying single-key `{"text": s}` compounds into plain `NbtValue::String(s)`.
fn rewrite_text_field(val: NbtValue) -> NbtValue {
    let rewritten = match val {
        NbtValue::String(s) => match parse_json_text_component(&s) {
            Some(parsed) => text::rewrite_text_component_nbt(parsed),
            None => NbtValue::String(s),
        },
        other => text::rewrite_text_component_nbt(other),
    };
    simplify_plain_text_compound(rewritten)
}

/// Simplify a single-key `{"text": "..."}` compound into a plain `NbtValue::String`
/// (matching `sunrise-game-data/src/block_entity_nbt.rs::component`).
fn simplify_plain_text_compound(val: NbtValue) -> NbtValue {
    match val {
        NbtValue::Compound(mut map)
            if map.len() == 1 && matches!(map.get("text"), Some(NbtValue::String(_))) =>
        {
            match map.remove("text") {
                Some(NbtValue::String(s)) => NbtValue::String(s),
                _ => unreachable!(),
            }
        }
        other => other,
    }
}

/// Ensure a list of rewritten text components has a single uniform NBT tag type so
/// [`crate::wire::write_nbt_value`] never emits mismatched list element tags.
fn homogenize_text_list(items: Vec<NbtValue>) -> Vec<NbtValue> {
    if items.is_empty() {
        return items;
    }
    let all_strings = items.iter().all(|v| matches!(v, NbtValue::String(_)));
    let all_compounds = items.iter().all(|v| matches!(v, NbtValue::Compound(_)));
    if all_strings || all_compounds {
        return items;
    }
    items.into_iter().map(into_text_compound).collect()
}

fn into_text_compound(val: NbtValue) -> NbtValue {
    match val {
        NbtValue::Compound(map) => NbtValue::Compound(map),
        NbtValue::String(s) => {
            let mut m = BTreeMap::new();
            m.insert("text".to_owned(), NbtValue::String(s));
            NbtValue::Compound(m)
        }
        NbtValue::List(mut items) => {
            if items.is_empty() {
                let mut m = BTreeMap::new();
                m.insert("text".to_owned(), NbtValue::String(String::new()));
                return NbtValue::Compound(m);
            }
            let first = items.remove(0);
            let mut head = match into_text_compound(first) {
                NbtValue::Compound(m) => m,
                _ => BTreeMap::new(),
            };
            head.entry("text".to_owned())
                .or_insert_with(|| NbtValue::String(String::new()));
            if !items.is_empty() {
                let mut combined = match head.remove("extra") {
                    Some(NbtValue::List(existing)) => existing,
                    _ => Vec::new(),
                };
                combined.extend(items);
                head.insert(
                    "extra".to_owned(),
                    NbtValue::List(homogenize_text_list(combined)),
                );
            }
            NbtValue::Compound(head)
        }
        other => {
            let mut m = BTreeMap::new();
            m.insert("text".to_owned(), NbtValue::String(other.to_plain_text()));
            NbtValue::Compound(m)
        }
    }
}

/// Parse a `1.21.1` JSON-encoded text component string into an `NbtValue`.
///
/// Only attempts JSON parsing when the trimmed string begins with `{`, `[`, or `"` so
/// unquoted plain literals (`"Hello"`, `"123"`, `"true"`, `"null"`, `""`) and malformed
/// JSON-like text (`"{oops"`) stay untouched as literal strings.
fn parse_json_text_component(raw: &str) -> Option<NbtValue> {
    let trimmed = raw.trim();
    let first = trimmed.as_bytes().first().copied()?;
    if !matches!(first, b'{' | b'[' | b'"') {
        return None;
    }
    let mut p = JsonParser::new(trimmed);
    let val = p.parse_value(0)?;
    p.skip_ws();
    if p.pos != p.bytes.len() {
        return None;
    }
    Some(val)
}

struct JsonParser<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self, depth: usize) -> Option<NbtValue> {
        if depth > MAX_JSON_DEPTH {
            return None;
        }
        self.skip_ws();
        let b = *self.bytes.get(self.pos)?;
        match b {
            b'{' => self.parse_object(depth + 1),
            b'[' => self.parse_array(depth + 1),
            b'"' => self.parse_string().map(NbtValue::String),
            b't' => self.parse_keyword(b"true").map(|()| NbtValue::Byte(1)),
            b'f' => self.parse_keyword(b"false").map(|()| NbtValue::Byte(0)),
            b'n' => self.parse_keyword(b"null").map(|()| NbtValue::End),
            b'-' | b'0'..=b'9' => self.parse_number(),
            _ => None,
        }
    }

    fn parse_keyword(&mut self, kw: &[u8]) -> Option<()> {
        if self.bytes.get(self.pos..self.pos + kw.len()) == Some(kw) {
            self.pos += kw.len();
            Some(())
        } else {
            None
        }
    }

    fn parse_object(&mut self, depth: usize) -> Option<NbtValue> {
        self.pos += 1; // '{'
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&b'}') {
            self.pos += 1;
            return Some(NbtValue::Compound(map));
        }
        loop {
            self.skip_ws();
            if self.bytes.get(self.pos) != Some(&b'"') {
                return None;
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.bytes.get(self.pos) != Some(&b':') {
                return None;
            }
            self.pos += 1;
            let val = self.parse_value(depth)?;
            // Omit JSON nulls from NBT compounds (NBT has no null tag).
            if !matches!(val, NbtValue::End) {
                map.insert(key, val);
            }
            self.skip_ws();
            match self.bytes.get(self.pos)? {
                b',' => self.pos += 1,
                b'}' => {
                    self.pos += 1;
                    return Some(NbtValue::Compound(map));
                }
                _ => return None,
            }
        }
    }

    fn parse_array(&mut self, depth: usize) -> Option<NbtValue> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&b']') {
            self.pos += 1;
            return Some(NbtValue::List(items));
        }
        loop {
            let val = self.parse_value(depth)?;
            items.push(val);
            self.skip_ws();
            match self.bytes.get(self.pos)? {
                b',' => self.pos += 1,
                b']' => {
                    self.pos += 1;
                    return Some(NbtValue::List(promote_json_numeric_list(items)));
                }
                _ => return None,
            }
        }
    }

    fn parse_string(&mut self) -> Option<String> {
        self.pos += 1; // '"'
        let mut out = String::new();
        let mut chunk_start = self.pos;

        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                out.push_str(&self.src[chunk_start..self.pos]);
                self.pos += 1;
                return Some(out);
            }
            if b == b'\\' {
                out.push_str(&self.src[chunk_start..self.pos]);
                self.pos += 1;
                let esc = *self.bytes.get(self.pos)?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let unit = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&unit) {
                            // High surrogate: must be followed by `\uXXXX` low surrogate.
                            if self.bytes.get(self.pos..self.pos + 2) != Some(b"\\u") {
                                return None;
                            }
                            self.pos += 2;
                            let low = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return None;
                            }
                            let cp = 0x10000
                                + ((u32::from(unit) - 0xD800) << 10)
                                + (u32::from(low) - 0xDC00);
                            out.push(char::from_u32(cp)?);
                        } else if (0xDC00..=0xDFFF).contains(&unit) {
                            return None;
                        } else {
                            out.push(char::from_u32(u32::from(unit))?);
                        }
                    }
                    _ => return None,
                }
                chunk_start = self.pos;
            } else if b < 0x20 {
                // Unescaped control characters are invalid in strict JSON strings.
                return None;
            } else {
                self.pos += 1;
            }
        }
        None
    }

    fn parse_hex4(&mut self) -> Option<u16> {
        let slice = self.bytes.get(self.pos..self.pos + 4)?;
        let mut val = 0u16;
        for &b in slice {
            let digit = (b as char).to_digit(16)? as u16;
            val = (val << 4) | digit;
        }
        self.pos += 4;
        Some(val)
    }

    fn parse_number(&mut self) -> Option<NbtValue> {
        let start = self.pos;
        if self.bytes.get(self.pos) == Some(&b'-') {
            self.pos += 1;
        }
        match self.bytes.get(self.pos)? {
            b'0' => self.pos += 1,
            b'1'..=b'9' => {
                while self.bytes.get(self.pos).is_some_and(u8::is_ascii_digit) {
                    self.pos += 1;
                }
            }
            _ => return None,
        }
        let mut is_float = false;
        if self.bytes.get(self.pos) == Some(&b'.') {
            is_float = true;
            self.pos += 1;
            let frac_start = self.pos;
            while self.bytes.get(self.pos).is_some_and(u8::is_ascii_digit) {
                self.pos += 1;
            }
            if self.pos == frac_start {
                return None;
            }
        }
        if matches!(self.bytes.get(self.pos), Some(b'e' | b'E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.bytes.get(self.pos), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            let exp_start = self.pos;
            while self.bytes.get(self.pos).is_some_and(u8::is_ascii_digit) {
                self.pos += 1;
            }
            if self.pos == exp_start {
                return None;
            }
        }
        let literal = &self.src[start..self.pos];
        if !is_float {
            if let Ok(v) = literal.parse::<i32>() {
                return Some(NbtValue::Int(v));
            }
            if let Ok(v) = literal.parse::<i64>() {
                return Some(NbtValue::Long(v));
            }
        }
        literal.parse::<f64>().ok().map(NbtValue::Double)
    }
}

/// Homogenize all-numeric JSON arrays (e.g. `shadow_color: [1, 0.5, 0, 1]`) so
/// `NbtValue::List` never mixes integer and floating-point tags.
fn promote_json_numeric_list(items: Vec<NbtValue>) -> Vec<NbtValue> {
    if items.len() <= 1 {
        return items;
    }
    let all_numeric = items
        .iter()
        .all(|v| matches!(v, NbtValue::Int(_) | NbtValue::Long(_) | NbtValue::Double(_)));
    if !all_numeric {
        return items;
    }
    let has_double = items.iter().any(|v| matches!(v, NbtValue::Double(_)));
    let has_long = items.iter().any(|v| matches!(v, NbtValue::Long(_)));
    if has_double {
        items
            .into_iter()
            .map(|v| match v {
                NbtValue::Int(n) => NbtValue::Double(f64::from(n)),
                NbtValue::Long(n) => NbtValue::Double(n as f64),
                NbtValue::Double(n) => NbtValue::Double(n),
                other => other,
            })
            .collect()
    } else if has_long {
        items
            .into_iter()
            .map(|v| match v {
                NbtValue::Int(n) => NbtValue::Long(i64::from(n)),
                other => other,
            })
            .collect()
    } else {
        items
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(val: &str) -> NbtValue {
        NbtValue::String(val.to_owned())
    }

    fn compound<I, K>(entries: I) -> NbtValue
    where
        I: IntoIterator<Item = (K, NbtValue)>,
        K: Into<String>,
    {
        NbtValue::Compound(entries.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }

    fn roundtrip_nbt(val: &NbtValue) -> NbtValue {
        let mut w = Writer::new();
        write_nbt_value(&mut w, val);
        let mut r = Reader::new(&w.data);
        let decoded = read_nbt_value(&mut r).expect("valid encoded NBT");
        assert_eq!(r.remaining(), 0, "trailing bytes in NBT");
        decoded
    }

    fn build_be_packet(pos: i64, be_type: i32, nbt: &NbtValue) -> Vec<u8> {
        let mut w = Writer::new();
        w.i64(pos);
        w.varint(be_type);
        write_nbt_value(&mut w, nbt);
        w.data
    }

    #[test]
    fn block_entity_type_shifts_match_767_to_777() {
        // 0..=9 (furnace..mob_spawner) unchanged.
        for id in 0..=9 {
            assert_eq!(translate_block_entity_type_767_to_777(id), Some(id));
        }
        // 10..=23 (piston..shulker_box) shift +1 for creaking_heart at 10.
        for id in 10..=23 {
            assert_eq!(translate_block_entity_type_767_to_777(id), Some(id + 1));
        }
        // 24 (minecraft:bed) removed in 777.
        assert_eq!(translate_block_entity_type_767_to_777(be_767::BED), None);
        // 25..=38 (conduit..chiseled_bookshelf) unchanged (+1 and -1 cancel).
        for id in 25..=38 {
            assert_eq!(translate_block_entity_type_767_to_777(id), Some(id));
        }
        // 39..=43 (brushable_block..vault) shift +1 for shelf at 39.
        for id in 39..=43 {
            assert_eq!(translate_block_entity_type_767_to_777(id), Some(id + 1));
        }
        // Unmapped modded IDs >= 44 dropped to avoid colliding with 777 vanilla IDs 44..=48.
        for id in [44, 45, 48, 49, 100, 512] {
            assert_eq!(translate_block_entity_type_767_to_777(id), None);
        }
        // Negative IDs rejected.
        assert_eq!(translate_block_entity_type_767_to_777(-1), None);
    }

    #[test]
    fn sign_plain_json_messages_simplify_to_homogeneous_strings() {
        let sign = compound([
            (
                "front_text",
                compound([
                    (
                        "messages",
                        NbtValue::List(vec![
                            s(r#""Hello""#),
                            s(r#"{"text":"World"}"#),
                            s(r#""""#),
                            s("Plain unquoted"),
                        ]),
                    ),
                    ("color", s("black")),
                    ("has_glowing_text", NbtValue::Byte(0)),
                ]),
            ),
            (
                "back_text",
                compound([(
                    "filtered_messages",
                    NbtValue::List(vec![
                        s(r#""Line \u2603 \uD83D\uDE00""#),
                        s("{not valid json"),
                        s("123"),
                        s("true"),
                    ]),
                )]),
            ),
        ]);

        let out = translate_block_entity_nbt(be_767::SIGN, sign);
        let round = roundtrip_nbt(&out);
        let NbtValue::Compound(root) = round else {
            panic!("expected compound root");
        };
        let NbtValue::Compound(front) = root.get("front_text").unwrap() else {
            panic!("expected front_text compound");
        };
        assert_eq!(
            front.get("messages"),
            Some(&NbtValue::List(vec![
                s("Hello"),
                s("World"),
                s(""),
                s("Plain unquoted"),
            ]))
        );
        let NbtValue::Compound(back) = root.get("back_text").unwrap() else {
            panic!("expected back_text compound");
        };
        assert_eq!(
            back.get("filtered_messages"),
            Some(&NbtValue::List(vec![
                s("Line \u{2603} \u{1F600}"),
                s("{not valid json"),
                s("123"),
                s("true"),
            ]))
        );
    }

    #[test]
    fn hanging_sign_mixed_styled_and_plain_messages_homogenize_to_compounds() {
        let sign = compound([(
            "front_text",
            compound([(
                "messages",
                NbtValue::List(vec![
                    s(r#""Plain""#),
                    s(
                        r#"{"text":"Click","bold":"true","shadow_color":[1,0.5,0,1],"clickEvent":{"action":"run_command","value":"/say hi"},"hoverEvent":{"action":"show_item","contents":{"id":"minecraft:chain","count":2}}}"#,
                    ),
                    s(r#""""#),
                    compound([("text", s("Already NBT")), ("italic", NbtValue::Byte(1))]),
                ]),
            )]),
        )]);

        let out = translate_block_entity_nbt(be_767::HANGING_SIGN, sign);
        let round = roundtrip_nbt(&out);
        let NbtValue::Compound(root) = round else {
            panic!("expected compound");
        };
        let NbtValue::Compound(front) = root.get("front_text").unwrap() else {
            panic!("expected front_text");
        };
        let NbtValue::List(msgs) = front.get("messages").unwrap() else {
            panic!("expected messages list");
        };
        assert_eq!(msgs.len(), 4);
        assert_eq!(msgs[0], compound([("text", s("Plain"))]));
        assert_eq!(msgs[2], compound([("text", s(""))]));
        assert_eq!(
            msgs[3],
            compound([("text", s("Already NBT")), ("italic", NbtValue::Byte(1))])
        );
        let NbtValue::Compound(styled) = &msgs[1] else {
            panic!("expected styled compound");
        };
        assert_eq!(styled.get("text"), Some(&s("Click")));
        assert_eq!(styled.get("bold"), Some(&NbtValue::Byte(1)));
        assert!(styled.contains_key("shadow_color"));
        assert!(!styled.contains_key("clickEvent"));
        assert_eq!(
            styled.get("click_event"),
            Some(&compound([
                ("action", s("run_command")),
                ("command", s("/say hi")),
            ]))
        );
        assert!(!styled.contains_key("hoverEvent"));
        let Some(NbtValue::Compound(hover)) = styled.get("hover_event") else {
            panic!("expected hover_event compound");
        };
        assert_eq!(hover.get("action"), Some(&s("show_item")));
        assert_eq!(hover.get("id"), Some(&s("minecraft:iron_chain")));
    }

    #[test]
    fn custom_name_skull_and_command_block_text_fields_rewrite() {
        let chest = compound([(
            "CustomName",
            s(r#"{"text":"Loot","clickEvent":{"action":"suggest_command","value":"/loot"}}"#),
        )]);
        let chest_out = translate_block_entity_nbt(be_767::CHEST, chest);
        let NbtValue::Compound(cm) = chest_out else {
            panic!("expected compound");
        };
        let NbtValue::Compound(name) = cm.get("CustomName").unwrap() else {
            panic!("expected CustomName compound");
        };
        assert_eq!(
            name.get("click_event"),
            Some(&compound([
                ("action", s("suggest_command")),
                ("command", s("/loot")),
            ]))
        );

        let skull = compound([
            ("custom_name", s(r#""Hero Head""#)),
            ("note_block_sound", s("minecraft:entity.player.burp")),
            ("profile", compound([("name", s("Steve"))])),
        ]);
        let NbtValue::Compound(sm) = translate_block_entity_nbt(be_767::SKULL, skull) else {
            panic!("expected compound");
        };
        assert_eq!(sm.get("custom_name"), Some(&s("Hero Head")));
        assert_eq!(
            sm.get("note_block_sound"),
            Some(&s("minecraft:entity.player.burp"))
        );
        assert_eq!(sm.get("profile"), Some(&compound([("name", s("Steve"))])));

        let cmd = compound([
            ("CustomName", s(r#"{"text":"Cmd"}"#)),
            ("LastOutput", s(r#"{"text":"Done","color":"green"}"#)),
        ]);
        let NbtValue::Compound(cmdm) = translate_block_entity_nbt(be_767::COMMAND_BLOCK, cmd) else {
            panic!("expected compound");
        };
        assert_eq!(cmdm.get("CustomName"), Some(&s("Cmd")));
        assert_eq!(
            cmdm.get("LastOutput"),
            Some(&compound([("text", s("Done")), ("color", s("green"))]))
        );
    }

    #[test]
    fn embedded_items_rename_chain_and_rewrite_text_components() {
        let chest = compound([(
            "Items",
            NbtValue::List(vec![compound([
                ("Slot", NbtValue::Byte(0)),
                ("id", s("minecraft:chain")),
                ("count", NbtValue::Int(4)),
                (
                    "components",
                    compound([
                        ("minecraft:custom_name", s(r#""Fancy Chain""#)),
                        (
                            "minecraft:item_name",
                            compound([
                                ("text", s("Iron Link")),
                                (
                                    "clickEvent",
                                    compound([
                                        ("action", s("open_url")),
                                        ("value", s("https://example.com")),
                                    ]),
                                ),
                            ]),
                        ),
                        (
                            "minecraft:lore",
                            NbtValue::List(vec![
                                s(r#""Line 1""#),
                                s(r#"{"text":"Line 2","color":"aqua"}"#),
                            ]),
                        ),
                        (
                            "minecraft:container",
                            NbtValue::List(vec![compound([
                                ("slot", NbtValue::Int(0)),
                                ("item", compound([("id", s("chain"))])),
                            ])]),
                        ),
                    ]),
                ),
            ])]),
        )]);

        let out = roundtrip_nbt(&translate_block_entity_nbt(be_767::CHEST, chest));
        let NbtValue::Compound(root) = out else {
            panic!("expected compound");
        };
        let NbtValue::List(items) = root.get("Items").unwrap() else {
            panic!("expected Items list");
        };
        let NbtValue::Compound(item) = &items[0] else {
            panic!("expected item compound");
        };
        assert_eq!(item.get("id"), Some(&s("minecraft:iron_chain")));
        let NbtValue::Compound(comps) = item.get("components").unwrap() else {
            panic!("expected components");
        };
        assert_eq!(comps.get("minecraft:custom_name"), Some(&s("Fancy Chain")));
        let NbtValue::Compound(item_name) = comps.get("minecraft:item_name").unwrap() else {
            panic!("expected item_name compound");
        };
        assert_eq!(
            item_name.get("click_event"),
            Some(&compound([
                ("action", s("open_url")),
                ("url", s("https://example.com")),
            ]))
        );
        let NbtValue::List(lore) = comps.get("minecraft:lore").unwrap() else {
            panic!("expected lore list");
        };
        assert_eq!(lore[0], compound([("text", s("Line 1"))]));
        assert_eq!(
            lore[1],
            compound([("text", s("Line 2")), ("color", s("aqua"))])
        );
        let NbtValue::List(nested) = comps.get("minecraft:container").unwrap() else {
            panic!("expected container list");
        };
        let NbtValue::Compound(entry) = &nested[0] else {
            panic!("expected container entry");
        };
        assert_eq!(entry.get("item"), Some(&compound([("id", s("minecraft:iron_chain"))])));

        // Lectern Book written_book_content pages (plain + filterable).
        let lectern = compound([(
            "Book",
            compound([
                ("id", s("minecraft:written_book")),
                (
                    "components",
                    compound([(
                        "minecraft:written_book_content",
                        compound([(
                            "pages",
                            NbtValue::List(vec![
                                compound([
                                    (
                                        "raw",
                                        s(
                                            r#"{"text":"P1","clickEvent":{"action":"change_page","value":"3"}}"#,
                                        ),
                                    ),
                                    ("filtered", s(r#""Clean""#)),
                                ]),
                                s(r#""P2""#),
                            ]),
                        )]),
                    )]),
                ),
            ]),
        )]);
        let NbtValue::Compound(lm) = roundtrip_nbt(&translate_block_entity_nbt(be_767::LECTERN, lectern)) else {
            panic!("expected lectern compound");
        };
        let Some(NbtValue::Compound(book)) = lm.get("Book") else {
            panic!("expected Book");
        };
        let Some(NbtValue::Compound(comps)) = book.get("components") else {
            panic!("expected components");
        };
        let Some(NbtValue::Compound(wbc)) = comps.get("minecraft:written_book_content") else {
            panic!("expected written_book_content");
        };
        let Some(NbtValue::List(pages)) = wbc.get("pages") else {
            panic!("expected pages");
        };
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[1], compound([("raw", s("P2"))]));
        let NbtValue::Compound(p0) = &pages[0] else {
            panic!("expected page 0 compound");
        };
        assert_eq!(p0.get("filtered"), Some(&s("Clean")));
        assert_eq!(
            p0.get("raw"),
            Some(&compound([
                ("text", s("P1")),
                (
                    "click_event",
                    compound([("action", s("change_page")), ("page", NbtValue::Int(3))]),
                ),
            ]))
        );

        // Jukebox RecordItem and Vault key_item / display_item.
        let jukebox = compound([("RecordItem", compound([("id", s("minecraft:chain"))]))]);
        let NbtValue::Compound(jm) = translate_block_entity_nbt(be_767::JUKEBOX, jukebox) else {
            panic!("expected jukebox");
        };
        assert_eq!(
            jm.get("RecordItem"),
            Some(&compound([("id", s("minecraft:iron_chain"))]))
        );

        let vault = compound([
            ("config", compound([("key_item", compound([("id", s("minecraft:chain"))]))])),
            (
                "shared_data",
                compound([("display_item", compound([("id", s("minecraft:chain"))]))]),
            ),
        ]);
        let NbtValue::Compound(vm) = translate_block_entity_nbt(be_767::VAULT, vault) else {
            panic!("expected vault");
        };
        assert_eq!(
            vm.get("config"),
            Some(&compound([(
                "key_item",
                compound([("id", s("minecraft:iron_chain"))]),
            )]))
        );
        assert_eq!(
            vm.get("shared_data"),
            Some(&compound([(
                "display_item",
                compound([("id", s("minecraft:iron_chain"))]),
            )]))
        );
    }

    #[test]
    fn decorated_pot_furnace_lock_and_banner_normalize() {
        let pot = compound([
            (
                "sherds",
                NbtValue::List(vec![
                    s("minecraft:angler_pottery_sherd"),
                    s("minecraft:brick"),
                ]),
            ),
            ("item", compound([("id", s("minecraft:chain"))])),
        ]);
        let NbtValue::Compound(pm) = translate_block_entity_nbt(be_767::DECORATED_POT, pot) else {
            panic!("expected pot");
        };
        assert_eq!(
            pm.get("sherds"),
            Some(&compound([
                ("back", compound([("id", s("minecraft:angler_pottery_sherd"))])),
                ("left", compound([("id", s("minecraft:brick"))])),
                ("right", compound([("id", s("minecraft:brick"))])),
                ("front", compound([("id", s("minecraft:brick"))])),
            ]))
        );
        assert_eq!(
            pm.get("item"),
            Some(&compound([("id", s("minecraft:iron_chain"))]))
        );

        let furnace = compound([
            ("Lock", s("MyKey")),
            ("CookTime", NbtValue::Short(12)),
            ("CookTimeTotal", NbtValue::Short(200)),
            ("BurnTime", NbtValue::Short(400)),
        ]);
        let NbtValue::Compound(fm) = translate_block_entity_nbt(be_767::FURNACE, furnace) else {
            panic!("expected furnace");
        };
        assert!(!fm.contains_key("Lock"));
        assert_eq!(
            fm.get("lock"),
            Some(&compound([(
                "components",
                compound([("minecraft:custom_name", s("MyKey"))]),
            )]))
        );
        assert_eq!(fm.get("cooking_time_spent"), Some(&NbtValue::Short(12)));
        assert_eq!(fm.get("cooking_total_time"), Some(&NbtValue::Short(200)));
        assert_eq!(fm.get("lit_time_remaining"), Some(&NbtValue::Short(400)));
        assert_eq!(fm.get("lit_total_time"), Some(&NbtValue::Short(400)));

        // Empty legacy lock is dropped.
        let empty_lock = compound([("Lock", s(""))]);
        let NbtValue::Compound(cm) = translate_block_entity_nbt(be_767::CHEST, empty_lock) else {
            panic!("expected chest");
        };
        assert!(!cm.contains_key("Lock"));
        assert!(!cm.contains_key("lock"));

        // Banner empty patterns omitted.
        let banner = compound([("patterns", NbtValue::List(vec![]))]);
        let NbtValue::Compound(bm) = translate_block_entity_nbt(be_767::BANNER, banner) else {
            panic!("expected banner");
        };
        assert!(!bm.contains_key("patterns"));
    }

    #[test]
    fn block_entity_data_packet_translates_drops_bed_and_replaces_end_root() {
        let remap = RemapTable::new();
        let pos: i64 = 0x0123_4567_89AB_CDEF;

        // Piston (10 -> 11) with End root upgraded to empty Compound (TrustedCompound requirement).
        let raw_piston = build_be_packet(pos, 10, &NbtValue::End);
        let out_piston = translate_block_entity_data_767_to_777(&raw_piston, &remap)
            .expect("decode")
            .expect("kept");
        let mut r = Reader::new(&out_piston);
        assert_eq!(r.i64().unwrap(), pos);
        assert_eq!(r.varint().unwrap(), 11);
        assert_eq!(read_nbt_value(&mut r).unwrap(), NbtValue::Compound(BTreeMap::new()));
        assert_eq!(r.remaining(), 0);

        // Bed (24) is dropped.
        let raw_bed = build_be_packet(pos, be_767::BED, &NbtValue::Compound(BTreeMap::new()));
        assert_eq!(
            translate_block_entity_data_767_to_777(&raw_bed, &remap).expect("decode"),
            None
        );

        // Brushable block (39 -> 40) with embedded chain item.
        let raw_brush = build_be_packet(
            pos,
            be_767::BRUSHABLE_BLOCK,
            &compound([("item", compound([("id", s("minecraft:chain"))]))]),
        );
        let out_brush = translate_block_entity_data_767_to_777(&raw_brush, &remap)
            .expect("decode")
            .expect("kept");
        let mut r = Reader::new(&out_brush);
        assert_eq!(r.i64().unwrap(), pos);
        assert_eq!(r.varint().unwrap(), 40);
        assert_eq!(
            read_nbt_value(&mut r).unwrap(),
            compound([("item", compound([("id", s("minecraft:iron_chain"))]))])
        );

        // Unmapped modded types (44, 50) are dropped to avoid colliding with 777 vanilla IDs.
        for modded_id in [44, 50] {
            let raw_mod =
                build_be_packet(pos, modded_id, &compound([("custom", NbtValue::Int(7))]));
            assert_eq!(
                translate_block_entity_data_767_to_777(&raw_mod, &remap).expect("decode"),
                None
            );
        }

        // Truncated packet returns Err.
        assert!(translate_block_entity_data_767_to_777(&[1, 2, 3], &remap).is_err());
    }

    #[test]
    fn block_entity_data_remaps_shifted_id_and_counts_drops() {
        let mut remap = RemapTable::new();
        remap.record_block_entity_type(95, "minecraft:piston".into());
        let pos: i64 = 0x1122;
        let raw_piston = build_be_packet(pos, 95, &NbtValue::Compound(BTreeMap::new()));
        let out = translate_block_entity_data_767_to_777(&raw_piston, &remap)
            .unwrap()
            .expect("shifted piston should map");
        let mut r = Reader::new(&out);
        assert_eq!(r.i64().unwrap(), pos);
        assert_eq!(r.varint().unwrap(), 11);

        crate::diag::reset_key("dropped_block_entity", "unknown:block_entity_999");
        let raw_unknown = build_be_packet(pos, 999, &NbtValue::Compound(BTreeMap::new()));
        assert_eq!(
            translate_block_entity_data_767_to_777(&raw_unknown, &remap).unwrap(),
            None
        );
        assert_eq!(
            crate::diag::count("dropped_block_entity", "unknown:block_entity_999"),
            1
        );
    }
}
