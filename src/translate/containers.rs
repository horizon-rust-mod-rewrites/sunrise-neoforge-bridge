//! Container and inventory packet translation (`767 <-> 777`) plus a per-connection
//! shadow cache of authoritative `767` item slots for resolving `777` `HashedSlot`s.
//!
//! Wire formats verified directly against MC `1.21.1` (`server-1.21.1.jar` `javap` and
//! `packets.json`) and Sunrise `26.3` (`sunrise-protocol/src/packets/play.rs`):
//! - `CONTAINER_SET_CONTENT` (`0x13` / `acp` -> `18`): `window_id` is `u8` in `767`,
//!   widened to `VarInt` in `777`.
//! - `CONTAINER_SET_SLOT` (`0x15` / `acr` -> `20`): `window_id` is signed `i8` in `767`
//!   (`-1` = carried cursor item, `-2` = player inventory), widened to `VarInt` in `777`.
//!   (Note: `protocol.json` erroneously lists `ContainerID`/`u8` here.)
//! - `CONTAINER_CLICK` (`18` -> `0x0E` / `agx`): `container` narrowed `VarInt -> u8`;
//!   `ClickType` (`cqe`) ordinals `0..=6` match Sunrise `ContainerInput` 1:1; `changed_slots`
//!   is capped at `128` entries in both versions.
//! - `OPEN_SCREEN` (`0x33` / `adr` -> `60`): `menu` remapped via `vanilla_registries` and
//!   `title` rewritten via [`crate::translate::text`].

use std::collections::HashMap;

use crate::api::BridgeRegistry;
use crate::diag;
use crate::remap::RemapTable;
use crate::translate::{item, item_hash, text};
use crate::wire::{Reader, WireResult, Writer};

/// Sunrise `26.3` (`777`) Play packet IDs emitted by `translate_container_set_slot_767_to_777`.
pub const S2C_777_CONTAINER_SET_SLOT: i32 = 20;
pub const S2C_777_SET_CURSOR_ITEM: i32 = 98;
pub const S2C_777_SET_PLAYER_INVENTORY: i32 = 110;

/// Maximum slot index stored per container in the shadow cache.
const MAX_CACHED_SLOT_INDEX: usize = 1024;

/// Maximum `changed_slots` entries allowed in `CONTAINER_CLICK` (MC 1.21.1 `agx` and Sunrise `ChangedSlots`).
const MAX_CHANGED_SLOTS: usize = 128;

/// Outcome of translating `OPEN_SCREEN` (`767` `0x33` -> `777` `60`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenScreenOutcome {
    Forward(Vec<u8>),
    Unsupported { container_id: i32 },
}

/// Convert a MC `1.21.1` `Inventory` slot index (`window_id == -2`) into the corresponding
/// `InventoryMenu` (container `0`) slot index.
///
/// Mapping:
/// - `0..=8` (hotbar) -> `36..=44`
/// - `9..=35` (main inventory) -> `9..=35`
/// - `36..=39` (armor feet..head) -> `8..=5`
/// - `40` (offhand) -> `45`
pub fn player_inv_slot_to_menu_slot(slot: i16) -> Option<usize> {
    match slot {
        0..=8 => Some(36 + slot as usize),
        9..=35 => Some(slot as usize),
        36..=39 => Some((44 - slot) as usize),
        40 => Some(45),
        _ => None,
    }
}

/// Cached authoritative `767` wire bytes paired with the translated `777` identity and patch hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedSlot {
    /// Exact bytes representing the optional slot in MC `1.21.1` (`767`) wire format.
    pub raw_767: Vec<u8>,
    /// `(item_id_777, count)` for non-empty items, or `None` for empty/desynced slots.
    pub item_777: Option<(i32, i32)>,
    /// Persistent `777` component patch fingerprint for `HashedSlot` disambiguation.
    pub fingerprint: item_hash::ComponentFingerprint,
}

impl Default for CachedSlot {
    fn default() -> Self {
        Self::empty()
    }
}

impl CachedSlot {
    pub fn empty() -> Self {
        Self {
            raw_767: vec![0],
            item_777: None,
            fingerprint: item_hash::ComponentFingerprint::empty(),
        }
    }

    fn from_translated(meta: item::TranslatedSlot) -> Self {
        if meta.synced {
            Self {
                raw_767: meta.raw_767,
                item_777: meta.item_777,
                fingerprint: meta.fingerprint,
            }
        } else {
            Self::empty()
        }
    }
}

/// Per-connection shadow cache of authoritative `767` item slots sent by the server.
#[derive(Debug, Default, Clone)]
pub struct ContainerShadowCache {
    containers: HashMap<i32, Vec<CachedSlot>>,
    carried_item: CachedSlot,
}

impl ContainerShadowCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Clear all cached container contents and the carried cursor item (e.g. on `Respawn`).
    pub fn clear(&mut self) {
        self.containers.clear();
        self.carried_item = CachedSlot::empty();
    }

    /// Drop cached state for a closed non-player container and clear the carried cursor item.
    pub fn close_container(&mut self, container_id: i32) {
        if container_id != 0 {
            self.containers.remove(&container_id);
        }
        self.carried_item = CachedSlot::empty();
    }

    /// Replace all cached slots and the carried cursor item for `container_id`.
    pub fn set_content(
        &mut self,
        container_id: i32,
        slots: Vec<CachedSlot>,
        carried: CachedSlot,
    ) {
        self.containers.insert(container_id, slots);
        self.carried_item = carried;
    }

    /// Update a single cached slot (`-1` = carried cursor, `-2` = player inventory mapped into container `0`).
    pub fn set_slot(&mut self, container_id: i32, slot: i16, entry: CachedSlot) {
        if container_id == -1 {
            self.carried_item = entry;
            return;
        }
        let (target_container, idx) = if container_id == -2 {
            let Some(mapped) = player_inv_slot_to_menu_slot(slot) else {
                return;
            };
            (0, mapped)
        } else {
            if slot < 0 || (slot as usize) >= MAX_CACHED_SLOT_INDEX {
                return;
            }
            (container_id, slot as usize)
        };
        if idx >= MAX_CACHED_SLOT_INDEX {
            return;
        }
        let slots = self.containers.entry(target_container).or_default();
        if idx >= slots.len() {
            slots.resize_with(idx + 1, CachedSlot::empty);
        }
        slots[idx] = entry;
    }

    /// Search player inventory (`container 0`) for a slot holding `item_767`, returning the
    /// MC `1.21.1` `Inventory` slot index (`0..=8` hotbar checked first, then `9..=35`).
    pub fn find_player_inv_slot_for_item_767(&self, item_767: i32) -> Option<i32> {
        let slots = self.containers.get(&0)?;
        for menu_idx in 36..=44 {
            if slot_has_item_767(slots.get(menu_idx), item_767) {
                return Some((menu_idx - 36) as i32);
            }
        }
        for menu_idx in 9..=35 {
            if slot_has_item_767(slots.get(menu_idx), item_767) {
                return Some(menu_idx as i32);
            }
        }
        None
    }

    /// Reconstruct a `767` optional `Slot` wire payload from a `777` `HashedSlot`.
    ///
    /// Lookup priority:
    /// 1. Exact `(item_id_777, count)` AND `fingerprint.matches_hashed(h)`.
    /// 2. Same `item_id_777` AND `fingerprint.matches_hashed(h)` with count rewritten.
    /// 3. Exact `(item_id_777, count)` fallback.
    /// 4. Same `item_id_777` fallback with count rewritten.
    /// 5. `remap.remap_item_777_to_767(item_id_777)` with empty patch, or `[0]` (air).
    pub fn resolve_hashed_slot(
        &self,
        container_id: i32,
        slot_idx: Option<i16>,
        hashed: &Option<item::HashedSlot777>,
        remap: &RemapTable,
    ) -> Vec<u8> {
        let Some(h) = hashed else {
            return vec![0];
        };
        if h.count <= 0 {
            return vec![0];
        }

        let target = (h.item_id_777, h.count);
        if let Some(slot) = self.find_slot(container_id, slot_idx, |entry| {
            entry.item_777 == Some(target) && entry.fingerprint.matches_hashed(h)
        }) {
            return slot.raw_767.clone();
        }

        if let Some(slot) = self.find_slot(container_id, slot_idx, |entry| {
            entry.item_777.is_some_and(|(id, _)| id == h.item_id_777)
                && entry.raw_767.len() > 1
                && entry.fingerprint.matches_hashed(h)
        }) {
            if let Some(rewritten) = rewrite_slot_count(&slot.raw_767, h.count) {
                return rewritten;
            }
        }

        if let Some(slot) =
            self.find_slot(container_id, slot_idx, |entry| entry.item_777 == Some(target))
        {
            return slot.raw_767.clone();
        }

        if let Some(slot) = self.find_slot(container_id, slot_idx, |entry| {
            entry.item_777.is_some_and(|(id, _)| id == h.item_id_777) && entry.raw_767.len() > 1
        }) {
            if let Some(rewritten) = rewrite_slot_count(&slot.raw_767, h.count) {
                return rewritten;
            }
        }

        let Some(item_767) = remap.remap_item_777_to_767(h.item_id_777) else {
            return vec![0];
        };
        if item_767 <= 0 {
            return vec![0];
        }
        let mut w = Writer::with_capacity(12);
        w.varint(h.count);
        w.varint(item_767);
        w.varint(0); // added components
        w.varint(0); // removed components
        w.data
    }

    fn find_slot<F>(&self, container_id: i32, slot_idx: Option<i16>, predicate: F) -> Option<&CachedSlot>
    where
        F: Fn(&CachedSlot) -> bool,
    {
        if let Some(idx) = slot_idx {
            if idx >= 0 {
                if let Some(entry) = self
                    .containers
                    .get(&container_id)
                    .and_then(|slots| slots.get(idx as usize))
                {
                    if predicate(entry) {
                        return Some(entry);
                    }
                }
            }
        }
        if predicate(&self.carried_item) {
            return Some(&self.carried_item);
        }
        if let Some(slots) = self.containers.get(&container_id) {
            if let Some(entry) = slots.iter().find(|entry| predicate(entry)) {
                return Some(entry);
            }
        }
        if container_id != 0 {
            if let Some(slots) = self.containers.get(&0) {
                if let Some(entry) = slots.iter().find(|entry| predicate(entry)) {
                    return Some(entry);
                }
            }
        }
        for (&cid, slots) in &self.containers {
            if cid == container_id || cid == 0 {
                continue;
            }
            if let Some(entry) = slots.iter().find(|entry| predicate(entry)) {
                return Some(entry);
            }
        }
        None
    }
}

fn slot_has_item_767(slot: Option<&CachedSlot>, item_767: i32) -> bool {
    let Some(slot) = slot else {
        return false;
    };
    let mut r = Reader::new(&slot.raw_767);
    let Ok(count) = r.varint() else {
        return false;
    };
    if count <= 0 {
        return false;
    }
    r.varint().ok() == Some(item_767)
}

fn rewrite_slot_count(raw_767: &[u8], new_count: i32) -> Option<Vec<u8>> {
    let mut r = Reader::new(raw_767);
    let _old_count = r.varint().ok()?;
    let mut w = Writer::with_capacity(raw_767.len() + 2);
    w.varint(new_count);
    w.bytes(r.rest());
    Some(w.data)
}

/// Translate `ContainerSetContent` (`767` `0x13` -> `777` `18`), updating `cache` with
/// synced `767` raw slot bytes.
///
/// If an unknown/modded component forces draining the remaining buffer, trailing slots
/// (plus the carried slot) are padded with empty `0` slots so multi-slot packets never
/// trigger a fatal `UnexpectedEof`, and a deduplicated warning is logged.
pub fn translate_container_set_content_767_to_777(
    payload: &[u8],
    cache: &mut ContainerShadowCache,
    remap: &RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let window_id = i32::from(r.u8()?); // readUnsignedByte in MC 1.21.1 `acp`
    let state_id = r.varint()?;
    let slot_count = r.count(1024)?;

    let mut w = Writer::with_capacity(payload.len());
    w.varint(window_id); // 777 uses VarInt container_id
    w.varint(state_id);
    w.varint(slot_count as i32);

    let mut cached_slots = Vec::with_capacity(slot_count.min(128));
    let mut synced = true;
    for slot_idx in 0..slot_count {
        if synced {
            let meta = item::translate_slot_767_to_777_with_meta(&mut r, &mut w, remap, registry)?;
            if !meta.synced {
                diag::warn_once(
                    "container_set_content_truncated",
                    &format!("window_{window_id}"),
                    &format!(
                        "CONTAINER_SET_CONTENT for window {window_id} truncated at slot {slot_idx}/{slot_count} due to unknown component; padding remaining slots as empty"
                    ),
                );
            }
            synced = meta.synced;
            cached_slots.push(CachedSlot::from_translated(meta));
        } else {
            w.varint(0);
            cached_slots.push(CachedSlot::empty());
        }
    }

    let cached_carried = if synced {
        let meta = item::translate_slot_767_to_777_with_meta(&mut r, &mut w, remap, registry)?;
        CachedSlot::from_translated(meta)
    } else {
        w.varint(0);
        CachedSlot::empty()
    };

    cache.set_content(window_id, cached_slots, cached_carried);
    Ok(w.data)
}

/// Translate `ContainerSetSlot` (`767` `0x15`) into Sunrise `777`:
/// - `window_id == -1` -> `SET_CURSOR_ITEM` (`98`, just the `Slot`)
/// - `window_id == -2` -> `SET_PLAYER_INVENTORY` (`110`, `VarInt(slot) + Slot`)
/// - `window_id >= 0` -> `CONTAINER_SET_SLOT` (`20`, `VarInt(window_id) + VarInt(state_id) + i16(slot) + Slot`)
pub fn translate_container_set_slot_767_to_777(
    payload: &[u8],
    cache: &mut ContainerShadowCache,
    remap: &RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<(i32, Vec<u8>)> {
    let mut r = Reader::new(payload);
    let window_id = i32::from(r.i8()?); // readByte in MC 1.21.1 `acr` (-1 cursor, -2 inventory)
    let state_id = r.varint()?;
    let slot = r.i16()?;

    let mut slot_w = Writer::with_capacity(payload.len() + 4);
    let meta = item::translate_slot_767_to_777_with_meta(&mut r, &mut slot_w, remap, registry)?;
    cache.set_slot(window_id, slot, CachedSlot::from_translated(meta));

    if window_id == -1 {
        Ok((S2C_777_SET_CURSOR_ITEM, slot_w.data))
    } else if window_id == -2 {
        let mut w = Writer::with_capacity(slot_w.data.len() + 5);
        w.varint(i32::from(slot));
        w.bytes(&slot_w.data);
        Ok((S2C_777_SET_PLAYER_INVENTORY, w.data))
    } else {
        let mut w = Writer::with_capacity(slot_w.data.len() + 12);
        w.varint(window_id);
        w.varint(state_id);
        w.i16(slot);
        w.bytes(&slot_w.data);
        Ok((S2C_777_CONTAINER_SET_SLOT, w.data))
    }
}

/// Translate `ContainerClick` (`777` `18` -> `767` `0x0E`), narrowing `container` to `u8`
/// and reconstructing full `767` `Slot` payloads from `777` `HashedSlot`s via `cache`.
pub fn translate_container_click_777_to_767(
    payload: &[u8],
    cache: &ContainerShadowCache,
    remap: &RemapTable,
) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let container_id = r.varint()?;
    let state_id = r.varint()?;
    let slot = r.i16()?;
    let button = r.i8()?;
    let click_type = r.varint()?;
    let changed_len = r.count(MAX_CHANGED_SLOTS)?;

    let mut w = Writer::with_capacity(payload.len() + 32);
    w.u8(container_id as u8);
    w.varint(state_id);
    w.i16(slot);
    w.i8(button);
    // OutOfBoundsStrategy.ZERO matches Sunrise's ContainerInput codec and avoids MC 1.21.1 readEnum errors.
    w.varint(if (0..=6).contains(&click_type) {
        click_type
    } else {
        0
    });
    w.varint(changed_len as i32);

    for _ in 0..changed_len {
        let changed_slot = r.i16()?;
        let hashed = item::read_hashed_slot_777(&mut r)?;
        let resolved = cache.resolve_hashed_slot(container_id, Some(changed_slot), &hashed, remap);
        w.i16(changed_slot);
        w.bytes(&resolved);
    }

    let carried_hashed = item::read_hashed_slot_777(&mut r)?;
    let resolved_carried = cache.resolve_hashed_slot(container_id, None, &carried_hashed, remap);
    w.bytes(&resolved_carried);

    Ok(w.data)
}

/// Translate `OpenScreen` (`767` `0x33` -> `777` `60`), remapping `menu` via [`RemapTable`]
/// and rewriting `title`. Returns [`OpenScreenOutcome::Unsupported`] for non-vanilla/unknown menus.
pub fn translate_open_screen_767_to_777(
    payload: &[u8],
    remap: &RemapTable,
) -> WireResult<OpenScreenOutcome> {
    let mut r = Reader::new(payload);
    let container_id = r.varint()?;
    let menu_767 = r.varint()?;
    let Some(menu_777) = remap.remap_menu(menu_767).filter(|&m| m >= 0) else {
        diag::warn_once(
            "unsupported_menu",
            &format!("menu_{menu_767}"),
            &format!(
                "dropping OPEN_SCREEN for unsupported/modded menu id {menu_767} (container {container_id})"
            ),
        );
        return Ok(OpenScreenOutcome::Unsupported { container_id });
    };

    let mut w = Writer::with_capacity(payload.len() + 8);
    w.varint(container_id);
    w.varint(menu_777);
    text::translate_text_component_767_to_777(&mut r, &mut w)?;
    Ok(OpenScreenOutcome::Forward(w.data))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vanilla_registries::{map_vanilla_item_777_to_767, vanilla_item_name_to_777};
    use crate::wire::{read_nbt_value, write_nbt_value, NbtValue};
    use std::collections::BTreeMap;
    use std::sync::Arc;

    fn write_hashed_slot(
        w: &mut Writer,
        item_777: Option<(i32, i32)>,
        added_hashes: &[(i32, i32)],
        removed: &[i32],
    ) {
        match item_777 {
            None => w.bool(false),
            Some((id, count)) => {
                w.bool(true);
                w.varint(id);
                w.varint(count);
                w.varint(added_hashes.len() as i32);
                for &(k, v) in added_hashes {
                    w.varint(k);
                    w.i32(v);
                }
                w.varint(removed.len() as i32);
                for &k in removed {
                    w.varint(k);
                }
            }
        }
    }

    fn build_rich_767_slot(item_767: i32, count: i32, custom_name: &str, damage: i32) -> Vec<u8> {
        let mut w = Writer::new();
        w.varint(count);
        w.varint(item_767);
        w.varint(4); // added: damage, enchantments, custom_name, potion_contents
        w.varint(1); // removed: repair_cost

        // 3: damage
        w.varint(3);
        w.varint(damage);
        // 9: enchantments (sharpness=10 lvl 5, show_in_tooltip=true)
        w.varint(9);
        w.varint(1);
        w.varint(10);
        w.varint(5);
        w.bool(true);
        // 5: custom_name
        w.varint(5);
        let mut name_tag = BTreeMap::new();
        name_tag.insert("text".to_owned(), NbtValue::String(custom_name.to_owned()));
        let mut click = BTreeMap::new();
        click.insert("action".to_owned(), NbtValue::String("run_command".to_owned()));
        click.insert("value".to_owned(), NbtValue::String("/say hi".to_owned()));
        name_tag.insert("clickEvent".to_owned(), NbtValue::Compound(click));
        write_nbt_value(&mut w, &NbtValue::Compound(name_tag));
        // 31: potion_contents (potion id 1, no custom_color, 0 custom_effects)
        w.varint(31);
        w.bool(true);
        w.varint(1);
        w.bool(false);
        w.varint(0);
        // removed: repair_cost (16)
        w.varint(16);
        w.data
    }

    #[test]
    fn caches_set_content_and_set_slot_and_resolves_exact_and_count_adjusted_clicks() {
        let mut reg = BridgeRegistry::new();
        reg.register_item_mapper("modx".into(), Arc::new(|_| Some(900)));
        let mut remap = RemapTable::new();
        remap.record_item(2_500, "modx:relic".into());
        let mut cache = ContainerShadowCache::new();

        // Populate container 5 with 2 slots + carried cursor item.
        // Slot 0: vanilla item 42 (-> 69 in 777) with enchantments, custom_name, damage, potion_contents.
        let rich_slot_767 = build_rich_767_slot(42, 4, "Blade", 7);
        // Slot 1: modded item 2_500 (-> 900 in 777).
        let mut modded_slot_767 = Writer::new();
        modded_slot_767.varint(2);
        modded_slot_767.varint(2_500);
        modded_slot_767.varint(0);
        modded_slot_767.varint(0);
        // Carried: vanilla item 10 (maps identically to 10 in 777).
        let mut carried_767 = Writer::new();
        carried_767.varint(8);
        carried_767.varint(10);
        carried_767.varint(0);
        carried_767.varint(0);

        let mut content_in = Writer::new();
        content_in.u8(5); // window_id
        content_in.varint(11); // state_id
        content_in.varint(2); // slot_count
        content_in.bytes(&rich_slot_767);
        content_in.bytes(&modded_slot_767.data);
        content_in.bytes(&carried_767.data);

        let content_out =
            translate_container_set_content_767_to_777(&content_in.data, &mut cache, &remap, &reg)
                .unwrap();
        let mut cr = Reader::new(&content_out);
        assert_eq!(cr.varint().unwrap(), 5);
        assert_eq!(cr.varint().unwrap(), 11);
        assert_eq!(cr.varint().unwrap(), 2);
        assert_eq!(cr.varint().unwrap(), 4); // count
        assert_eq!(cr.varint().unwrap(), 69); // vanilla 42 -> 69
        assert_eq!(cr.varint().unwrap(), 4); // 4 added components preserved
        assert_eq!(cr.varint().unwrap(), 1); // 1 removed component preserved

        // Set slot with window_id = -1 (carried cursor) and window_id = -2 (player inventory 0).
        let mut cursor_pkt = Writer::new();
        cursor_pkt.i8(-1);
        cursor_pkt.varint(12);
        cursor_pkt.i16(-1);
        let new_cursor_767 = build_rich_767_slot(10, 3, "CursorGem", 2);
        cursor_pkt.bytes(&new_cursor_767);
        let (cursor_id, cursor_out) =
            translate_container_set_slot_767_to_777(&cursor_pkt.data, &mut cache, &remap, &reg)
                .unwrap();
        assert_eq!(cursor_id, S2C_777_SET_CURSOR_ITEM);
        let mut sr = Reader::new(&cursor_out);
        assert_eq!(sr.varint().unwrap(), 3); // count
        assert_eq!(sr.varint().unwrap(), 10); // item_id

        let mut inv_pkt = Writer::new();
        inv_pkt.i8(-2);
        inv_pkt.varint(13);
        inv_pkt.i16(9);
        inv_pkt.varint(64);
        inv_pkt.varint(10);
        inv_pkt.varint(0);
        inv_pkt.varint(0);
        let (inv_id, inv_out) =
            translate_container_set_slot_767_to_777(&inv_pkt.data, &mut cache, &remap, &reg)
                .unwrap();
        assert_eq!(inv_id, S2C_777_SET_PLAYER_INVENTORY);
        let mut ir = Reader::new(&inv_out);
        assert_eq!(ir.varint().unwrap(), 9); // slot
        assert_eq!(ir.varint().unwrap(), 64); // count
        assert_eq!(ir.varint().unwrap(), 10); // item_id

        // ContainerClick on container 200? Here test container 5 with:
        // - changed slot 0: exact match for rich_slot_767 (69, count 4) -> byte-identical 767 slot!
        // - changed slot 1: count-adjusted match for rich_slot_767 (69, count 2) -> count rewritten to 2, components preserved!
        // - changed slot 2: empty (None) -> [0]
        // - changed slot 3: uncached vanilla item (777 id -> reverse-remapped 767 id, empty patch)
        // - changed slot 4: unknown 26.3-only item (id 999_999) -> [0]
        // - carried: exact match for carried cursor (10, count 3) -> byte-identical new_cursor_767!
        let uncached_777 = vanilla_item_name_to_777("diamond").expect("diamond exists in 777 map");
        let uncached_767 = map_vanilla_item_777_to_767(uncached_777).expect("diamond exists in 767 map");

        let mut click = Writer::new();
        click.varint(5); // container_id
        click.varint(14); // state_id
        click.i16(0); // slot
        click.i8(1); // right button
        click.varint(5); // QUICK_CRAFT
        click.varint(5); // changed_slots len
        click.i16(0);
        write_hashed_slot(&mut click, Some((69, 4)), &[(3, 123)], &[19]);
        click.i16(1);
        write_hashed_slot(&mut click, Some((69, 2)), &[], &[]);
        click.i16(2);
        write_hashed_slot(&mut click, None, &[], &[]);
        click.i16(3);
        write_hashed_slot(&mut click, Some((uncached_777, 16)), &[], &[]);
        click.i16(4);
        write_hashed_slot(&mut click, Some((999_999, 1)), &[], &[]);
        let carried_added: Vec<(i32, i32)> = cache
            .carried_item
            .fingerprint
            .added
            .iter()
            .filter_map(|&(id, h)| h.map(|hash| (id, hash)))
            .collect();
        write_hashed_slot(
            &mut click,
            Some((10, 3)),
            &carried_added,
            &cache.carried_item.fingerprint.removed,
        );

        let out = translate_container_click_777_to_767(&click.data, &cache, &remap).unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.u8().unwrap(), 5);
        assert_eq!(r.varint().unwrap(), 14);
        assert_eq!(r.i16().unwrap(), 0);
        assert_eq!(r.i8().unwrap(), 1);
        assert_eq!(r.varint().unwrap(), 5);
        assert_eq!(r.varint().unwrap(), 5);

        // slot 0: exact rich bytes
        assert_eq!(r.i16().unwrap(), 0);
        let start = r.position();
        assert_eq!(&out[start..start + rich_slot_767.len()], rich_slot_767.as_slice());
        r.bytes(rich_slot_767.len()).unwrap();

        // slot 1: count rewritten to 2, rest of rich bytes preserved identically
        assert_eq!(r.i16().unwrap(), 1);
        assert_eq!(r.varint().unwrap(), 2);
        let rest_start = r.position();
        let expected_tail = &rich_slot_767[1..]; // old count 4 was 1 byte
        assert_eq!(&out[rest_start..rest_start + expected_tail.len()], expected_tail);
        r.bytes(expected_tail.len()).unwrap();

        // slot 2: empty
        assert_eq!(r.i16().unwrap(), 2);
        assert_eq!(r.varint().unwrap(), 0);

        // slot 3: uncached vanilla diamond reverse-mapped with empty patch
        assert_eq!(r.i16().unwrap(), 3);
        assert_eq!(r.varint().unwrap(), 16);
        assert_eq!(r.varint().unwrap(), uncached_767);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);

        // slot 4: unknown 26.3-only item emitted as empty
        assert_eq!(r.i16().unwrap(), 4);
        assert_eq!(r.varint().unwrap(), 0);

        // carried item: exact new_cursor_767 bytes
        assert_eq!(&out[r.position()..], new_cursor_767.as_slice());

        // Closing non-zero container removes container 5 and clears carried cursor, while keeping container 0.
        cache.close_container(5);
        assert!(cache.containers.get(&5).is_none());
        assert!(cache.containers.get(&0).is_some());
        assert_eq!(cache.carried_item, CachedSlot::empty());
    }

    #[test]
    fn container_click_narrows_high_window_id_and_clamps_invalid_click_type() {
        let cache = ContainerShadowCache::new();
        let mut click = Writer::new();
        click.varint(200);
        click.varint(3);
        click.i16(-999);
        click.i8(0);
        click.varint(99); // invalid click_type -> 0 (PICKUP)
        click.varint(0);
        write_hashed_slot(&mut click, None, &[], &[]);

        let out = translate_container_click_777_to_767(&click.data, &cache, &RemapTable::new()).unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.u8().unwrap(), 200);
        assert_eq!(r.varint().unwrap(), 3);
        assert_eq!(r.i16().unwrap(), -999);
        assert_eq!(r.i8().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn open_screen_remaps_menu_and_rewrites_text_component() {
        let mut w = Writer::new();
        w.varint(7); // container_id
        w.varint(2); // generic_9x3
        let mut click = BTreeMap::new();
        click.insert("action".to_owned(), NbtValue::String("open_url".to_owned()));
        click.insert("value".to_owned(), NbtValue::String("https://example.com".to_owned()));
        let mut title = BTreeMap::new();
        title.insert("text".to_owned(), NbtValue::String("Chest".to_owned()));
        title.insert("clickEvent".to_owned(), NbtValue::Compound(click));
        write_nbt_value(&mut w, &NbtValue::Compound(title));

        let OpenScreenOutcome::Forward(out) = translate_open_screen_767_to_777(&w.data, &RemapTable::new()).unwrap() else { panic!("expected forward") };
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), 7);
        assert_eq!(r.varint().unwrap(), 2);
        let NbtValue::Compound(m) = read_nbt_value(&mut r).unwrap() else {
            panic!("expected compound title");
        };
        assert_eq!(m.get("text"), Some(&NbtValue::String("Chest".to_owned())));
        assert!(!m.contains_key("clickEvent"));
        let Some(NbtValue::Compound(ev)) = m.get("click_event") else {
            panic!("expected rewritten click_event");
        };
        assert_eq!(ev.get("url"), Some(&NbtValue::String("https://example.com".to_owned())));
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn desynced_slot_is_not_cached_as_valid_match() {
        let reg = BridgeRegistry::new();
        let remap = RemapTable::new();
        let mut cache = ContainerShadowCache::new();

        let mut pkt = Writer::new();
        pkt.i8(0);
        pkt.varint(1);
        pkt.i16(3);
        pkt.varint(1);
        pkt.varint(10);
        pkt.varint(1);
        pkt.varint(0);
        pkt.bytes(&[99, 0xDE, 0xAD]); // unknown component 99 -> synced = false

        let _ = translate_container_set_slot_767_to_777(&pkt.data, &mut cache, &remap, &reg).unwrap();
        assert_eq!(cache.containers[&0][3], CachedSlot::empty());
    }

    #[test]
    fn maps_player_inventory_slots_into_menu_zero_and_matches_click() {
        assert_eq!(player_inv_slot_to_menu_slot(0), Some(36));
        assert_eq!(player_inv_slot_to_menu_slot(8), Some(44));
        assert_eq!(player_inv_slot_to_menu_slot(9), Some(9));
        assert_eq!(player_inv_slot_to_menu_slot(35), Some(35));
        assert_eq!(player_inv_slot_to_menu_slot(36), Some(8)); // boots
        assert_eq!(player_inv_slot_to_menu_slot(39), Some(5)); // helmet
        assert_eq!(player_inv_slot_to_menu_slot(40), Some(45)); // offhand
        assert_eq!(player_inv_slot_to_menu_slot(41), None);
        assert_eq!(player_inv_slot_to_menu_slot(-1), None);

        let reg = BridgeRegistry::new();
        let remap = RemapTable::new();
        let mut cache = ContainerShadowCache::new();
        let mut pkt = Writer::new();
        pkt.i8(-2);
        pkt.varint(1);
        pkt.i16(0); // hotbar 0 -> menu slot 36
        let rich = build_rich_767_slot(42, 1, "HotbarBlade", 3);
        pkt.bytes(&rich);
        let (pkt_id, out) =
            translate_container_set_slot_767_to_777(&pkt.data, &mut cache, &remap, &reg).unwrap();
        assert_eq!(pkt_id, S2C_777_SET_PLAYER_INVENTORY);
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.varint().unwrap(), 69);
        assert_eq!(cache.containers[&0][36].raw_767, rich);

        // Normal window_id >= 0 stays on CONTAINER_SET_SLOT (20).
        let mut win = Writer::new();
        win.i8(2);
        win.varint(9);
        win.i16(1);
        win.varint(0);
        let (wid, _) =
            translate_container_set_slot_767_to_777(&win.data, &mut cache, &remap, &reg).unwrap();
        assert_eq!(wid, S2C_777_CONTAINER_SET_SLOT);
    }

    #[test]
    fn container_set_content_accepts_300_slots() {
        let reg = BridgeRegistry::new();
        let remap = RemapTable::new();
        let mut cache = ContainerShadowCache::new();
        let mut content = Writer::new();
        content.u8(4);
        content.varint(2);
        content.varint(300);
        for _ in 0..300 {
            content.varint(0); // empty
        }
        content.varint(0); // empty carried
        let out = translate_container_set_content_767_to_777(&content.data, &mut cache, &remap, &reg)
            .unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), 4);
        assert_eq!(r.varint().unwrap(), 2);
        assert_eq!(r.varint().unwrap(), 300);
        assert_eq!(cache.containers[&4].len(), 300);
    }

    #[test]
    fn resolve_hashed_slot_disambiguates_same_777_id_by_component_hashes() {
        let reg = BridgeRegistry::new();
        let remap = RemapTable::new();
        let mut cache = ContainerShadowCache::new();

        // Two distinct items in container 0 sharing vanilla 777 ID 69 (item 42):
        // slot 0: plain stack
        // slot 1: damaged & named stack
        let mut plain = Writer::new();
        plain.varint(1);
        plain.varint(42);
        plain.varint(0);
        plain.varint(0);
        let rich_a = build_rich_767_slot(42, 1, "RelicA", 5);
        let rich_b = build_rich_767_slot(42, 1, "RelicB", 9);

        let mut content = Writer::new();
        content.u8(0);
        content.varint(1);
        content.varint(3);
        content.bytes(&plain.data);
        content.bytes(&rich_a);
        content.bytes(&rich_b);
        content.varint(0);
        let _ = translate_container_set_content_767_to_777(&content.data, &mut cache, &remap, &reg)
            .unwrap();

        let hashes_for = |slot: &CachedSlot| {
            let added: Vec<(i32, i32)> = slot
                .fingerprint
                .added
                .iter()
                .map(|&(id, h)| (id, h.unwrap_or(0)))
                .collect();
            (added, slot.fingerprint.removed.clone())
        };
        let (a_added, a_removed) = hashes_for(&cache.containers[&0][1]);
        let (b_added, b_removed) = hashes_for(&cache.containers[&0][2]);
        assert_ne!(a_added, b_added);

        // Asking for RelicB at mismatched slot index 0 still picks RelicB via hash match.
        let hashed_b = item::HashedSlot777 {
            item_id_777: 69,
            count: 1,
            added_hashes: b_added.into_iter().collect(),
            removed: b_removed,
        };
        assert_eq!(
            cache.resolve_hashed_slot(0, Some(0), &Some(hashed_b), &remap),
            rich_b
        );
        // Asking for RelicA picks RelicA.
        let hashed_a = item::HashedSlot777 {
            item_id_777: 69,
            count: 1,
            added_hashes: a_added.into_iter().collect(),
            removed: a_removed,
        };
        assert_eq!(
            cache.resolve_hashed_slot(0, Some(2), &Some(hashed_a), &remap),
            rich_a
        );
        // Asking for empty hashes picks plain stack.
        let hashed_plain = item::HashedSlot777 {
            item_id_777: 69,
            count: 1,
            added_hashes: Vec::new(),
            removed: Vec::new(),
        };
        assert_eq!(
            cache.resolve_hashed_slot(0, Some(1), &Some(hashed_plain), &remap),
            plain.data
        );
    }

    #[test]
    fn open_screen_accepts_runtime_overridden_menu_id_above_24() {
        let _guard = crate::vanilla_registries::RuntimeRegistriesTestGuard::new();
        let json = r#"{
            "minecraft:menu": {
                "entries": {
                    "minecraft:furnace": { "protocol_id": 9104 }
                }
            }
        }"#;
        crate::api::load_sunrise_registries_json_str(json).expect("valid registries json");

        let mut remap = RemapTable::new();
        remap.record_menu(30, "minecraft:furnace".into());
        remap.record_menu(31, "mymod:custom_gui".into());

        let mut p = Writer::new();
        p.varint(7); // container_id
        p.varint(30); // shifted furnace
        p.u8(8); // NBT TAG_String ""
        p.u16(0);
        match translate_open_screen_767_to_777(&p.data, &remap).unwrap() {
            OpenScreenOutcome::Forward(out) => {
                let mut r = Reader::new(&out);
                assert_eq!(r.varint().unwrap(), 7);
                assert_eq!(r.varint().unwrap(), 9104);
            }
            OpenScreenOutcome::Unsupported { .. } => {
                panic!("expected runtime-overridden vanilla menu 9104 to forward")
            }
        }

        let mut unknown = Writer::new();
        unknown.varint(8);
        unknown.varint(31);
        unknown.u8(8);
        unknown.u16(0);
        assert_eq!(
            translate_open_screen_767_to_777(&unknown.data, &remap).unwrap(),
            OpenScreenOutcome::Unsupported { container_id: 8 }
        );
    }
}
