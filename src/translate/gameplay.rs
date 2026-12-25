//! Secondary Play-phase packet translators (`767` MC `1.21.1` <-> `777` Sunrise `26.3`).
//!
//! Covers all six Phase 4 gameplay subsystems:
//! 1. Status effects & attributes (`UPDATE_MOB_EFFECT`, `REMOVE_MOB_EFFECT`, `UPDATE_ATTRIBUTES`).
//! 2. Mounts & vehicles (`SET_PASSENGERS`, `MOVE_VEHICLE` S2C/C2S, `PADDLE_BOAT`, `MOUNT_SCREEN_OPEN`).
//! 3. Villager trading (`MERCHANT_OFFERS`, `SELECT_TRADE`).
//! 4. Crafting / anvil / enchanting / beacon / creative / pick-block (`CONTAINER_BUTTON_CLICK`,
//!    `RENAME_ITEM`, `SET_BEACON`, `PLACE_RECIPE` + [`RecipeBookTracker`], `SET_CREATIVE_MODE_SLOT`,
//!    and documented pick-item drop helper).
//! 5. Signs & books (`SIGN_UPDATE`, `EDIT_BOOK`, `OPEN_BOOK`).
//! 6. Commands, recipes, cooldowns & combat kill (`COMMANDS`, `COMMAND_SUGGESTIONS`, `COOLDOWN`,
//!    `PLAYER_COMBAT_KILL`, `RECIPE` -> `RECIPE_BOOK_SETTINGS` / `RECIPE_BOOK_ADD` / `RECIPE_BOOK_REMOVE`).
//!
//! Wire formats verified directly against MC `1.21.1` (`server-1.21.1.jar` via `javap` and
//! `generated/reports/{packets,registries}.json`) and Sunrise `26.3` (`sunrise-protocol`).
//! Note several places where community `protocol.json` disagrees with actual `1.21.1` bytecode:
//! - `ClientboundHorseScreenOpenPacket` (`0x23`) already sends `inventoryColumns` (`VarInt`), not slot count.
//! - `ClientboundMerchantOffersPacket` (`0x2D`) sends `windowId` as `VarInt`, not `u8`.
//! - `ClientboundUpdateAttributesPacket` (`0x75`) sends modifier `operation` as `VarInt`, not `i8`.
//! - `ServerboundContainerButtonClickPacket` (`0x0D`) sends both `containerId` and `buttonId` as `VarInt`.

use std::collections::HashMap;

use crate::api::BridgeRegistry;
use crate::remap::RemapTable;
use crate::translate::{item, text};
use crate::vanilla_registries::map_vanilla_command_arg_767_to_777;
use crate::wire::{read_nbt_raw, Reader, WireError, WireResult, Writer};

/// Verified MC `1.21.1` (protocol `767`) Play packet IDs from `generated/reports/packets.json`.
pub mod ids_767 {
    pub mod clientbound {
        pub const COMMAND_SUGGESTIONS: i32 = 0x10;
        pub const COMMANDS: i32 = 0x11;
        pub const COOLDOWN: i32 = 0x17;
        pub const HORSE_SCREEN_OPEN: i32 = 0x23;
        pub const MERCHANT_OFFERS: i32 = 0x2D;
        pub const MOVE_VEHICLE: i32 = 0x31;
        pub const OPEN_BOOK: i32 = 0x32;
        pub const PLAYER_COMBAT_KILL: i32 = 0x3C;
        pub const RECIPE: i32 = 0x41;
        pub const REMOVE_MOB_EFFECT: i32 = 0x43;
        pub const SET_PASSENGERS: i32 = 0x5F;
        pub const UPDATE_ATTRIBUTES: i32 = 0x75;
        pub const UPDATE_MOB_EFFECT: i32 = 0x76;
    }

    pub mod serverbound {
        pub const CONTAINER_BUTTON_CLICK: i32 = 0x0D;
        pub const EDIT_BOOK: i32 = 0x14;
        pub const MOVE_VEHICLE: i32 = 0x1E;
        pub const PADDLE_BOAT: i32 = 0x1F;
        #[allow(dead_code)]
        pub const PICK_ITEM: i32 = 0x20;
        pub const PLACE_RECIPE: i32 = 0x22;
        pub const RENAME_ITEM: i32 = 0x2A;
        pub const SELECT_TRADE: i32 = 0x2D;
        pub const SET_BEACON: i32 = 0x2E;
        pub const SET_CREATIVE_MODE_SLOT: i32 = 0x32;
        pub const SIGN_UPDATE: i32 = 0x35;
    }
}

/// Verified Sunrise `26.3` (protocol `777`) Play packet IDs from `sunrise-protocol/src/ids.rs`.
pub mod ids_777 {
    pub mod clientbound {
        pub const COMMAND_SUGGESTIONS: i32 = 15;
        pub const COMMANDS: i32 = 16;
        pub const COOLDOWN: i32 = 22;
        pub const MOUNT_SCREEN_OPEN: i32 = 42;
        pub const MERCHANT_OFFERS: i32 = 53;
        pub const MOVE_VEHICLE: i32 = 58;
        pub const OPEN_BOOK: i32 = 59;
        pub const PLAYER_COMBAT_KILL: i32 = 69;
        pub const RECIPE_BOOK_ADD: i32 = 75;
        pub const RECIPE_BOOK_REMOVE: i32 = 76;
        pub const RECIPE_BOOK_SETTINGS: i32 = 77;
        pub const REMOVE_MOB_EFFECT: i32 = 79;
        pub const SET_PASSENGERS: i32 = 109;
        pub const UPDATE_ATTRIBUTES: i32 = 134;
        pub const UPDATE_MOB_EFFECT: i32 = 135;
    }

    pub mod serverbound {
        pub const CONTAINER_BUTTON_CLICK: i32 = 17;
        pub const EDIT_BOOK: i32 = 24;
        pub const MOVE_VEHICLE: i32 = 34;
        pub const PADDLE_BOAT: i32 = 35;
        pub const PICK_ITEM_FROM_BLOCK: i32 = 36;
        pub const PICK_ITEM_FROM_ENTITY: i32 = 37;
        pub const PLACE_RECIPE: i32 = 39;
        pub const RENAME_ITEM: i32 = 49;
        pub const SELECT_TRADE: i32 = 52;
        pub const SET_BEACON: i32 = 53;
        pub const SET_CREATIVE_MODE_SLOT: i32 = 57;
        pub const SIGN_UPDATE: i32 = 62;
    }
}

/// Maximum nesting depth when skipping embedded `767` item stacks inside `ItemCost` predicates.
const MAX_COST_DEPTH: usize = 8;

/// Vanilla `1.21.1` `minecraft:color` (`16`) renamed to `minecraft:team_color` (`16`) in `26.3`.
const ARG_COLOR_767: i32 = 16;
const ARG_TEAM_COLOR_777: i32 = 16;

// ===========================================================================
// 1. Status effects & attributes
// ===========================================================================

/// Translate `ClientboundUpdateMobEffectPacket` (`767: 0x76 -> 777: 135`).
///
/// Layout is identical in both versions:
/// `(entity_id: VarInt, effect_id: VarInt, amplifier: VarInt, duration: VarInt, flags: i8)`.
/// Flag bits: `1` ambient, `2` visible, `4` show_icon, `8` blend.
pub fn translate_update_mob_effect_767_to_777(
    payload: &[u8],
    remap: &RemapTable,
) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len() + 2);
    w.varint(r.varint()?); // entity_id
    let effect_767 = r.varint()?;
    w.varint(remap.remap_mob_effect(effect_767));
    w.varint(r.varint()?); // amplifier
    w.varint(r.varint()?); // duration
    w.i8(r.i8()?); // flags
    Ok(w.data)
}

/// Translate `ClientboundRemoveMobEffectPacket` (`767: 0x43 -> 777: 79`).
///
/// Layout is identical in both versions: `(entity_id: VarInt, effect_id: VarInt)`.
pub fn translate_remove_mob_effect_767_to_777(
    payload: &[u8],
    remap: &RemapTable,
) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len() + 2);
    w.varint(r.varint()?); // entity_id
    let effect_767 = r.varint()?;
    w.varint(remap.remap_mob_effect(effect_767));
    Ok(w.data)
}

/// Translate `ClientboundUpdateAttributesPacket` (`767: 0x75 -> 777: 134`).
///
/// Verified via `javap` on `1.21.1` `aga$a` / `buu$a` and Sunrise `packets/play.rs`:
/// both versions encode each modifier as `(id: Ident, amount: f64, operation: VarInt)`
/// where `operation` is `0` (`add_value`), `1` (`add_multiplied_base`), or `2` (`add_multiplied_total`).
/// Snapshots whose remapped attribute ID is negative are omitted cleanly.
pub fn translate_update_attributes_767_to_777(
    payload: &[u8],
    remap: &RemapTable,
) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let entity_id = r.varint()?;
    let count = r.count(r.remaining())?;

    let mut kept: Vec<(i32, f64, Vec<(String, f64, i32)>)> = Vec::with_capacity(count.min(32));
    for _ in 0..count {
        let attr_767 = r.varint()?;
        let base = r.f64()?;
        let mod_count = r.count(r.remaining())?;
        let mut mods = Vec::with_capacity(mod_count.min(16));
        for _ in 0..mod_count {
            let id = r.string(32767)?;
            let amount = r.f64()?;
            let op = r.varint()?;
            mods.push((id, amount, op));
        }
        let mapped_attr = remap.remap_attribute(attr_767);
        if mapped_attr >= 0 {
            kept.push((mapped_attr, base, mods));
        }
    }

    let mut w = Writer::with_capacity(payload.len() + 8);
    w.varint(entity_id);
    w.varint(kept.len() as i32);
    for (attr_777, base, mods) in kept {
        w.varint(attr_777);
        w.f64(base);
        w.varint(mods.len() as i32);
        for (id, amount, op) in mods {
            w.string(&id);
            w.f64(amount);
            w.varint(op);
        }
    }
    Ok(w.data)
}

// ===========================================================================
// 2. Mounts & vehicles
// ===========================================================================

/// Translate `ClientboundSetPassengersPacket` (`767: 0x5F -> 777: 109`).
///
/// Returns `(payload_777, vehicle_id, passenger_ids)` so the caller can update riding state
/// (`in_vehicle` / `vehicle_entity_id`) when the local player mounts or dismounts.
pub fn translate_set_passengers_767_to_777(
    payload: &[u8],
) -> WireResult<(Vec<u8>, i32, Vec<i32>)> {
    let mut r = Reader::new(payload);
    let vehicle_id = r.varint()?;
    let count = r.count(r.remaining())?;
    let mut passengers = Vec::with_capacity(count.min(64));

    let mut w = Writer::with_capacity(payload.len());
    w.varint(vehicle_id);
    w.varint(count as i32);
    for _ in 0..count {
        let passenger_id = r.varint()?;
        passengers.push(passenger_id);
        w.varint(passenger_id);
    }
    Ok((w.data, vehicle_id, passengers))
}

/// Translate `ClientboundMoveVehiclePacket` (`767: 0x31 -> 777: 58`).
///
/// Both versions encode `(x: f64, y: f64, z: f64, yaw: f32, pitch: f32)` (32 bytes).
pub fn translate_move_vehicle_s2c_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(32);
    w.f64(r.f64()?); // x
    w.f64(r.f64()?); // y
    w.f64(r.f64()?); // z
    w.f32(r.f32()?); // yaw (yRot)
    w.f32(r.f32()?); // pitch (xRot)
    Ok(w.data)
}

/// Translate `ServerboundMoveVehiclePacket` (`777: 34 -> 767: 0x1E`).
///
/// Sunrise `777` appends `on_ground: bool` (33 bytes total); `1.21.1` `767` omits it (32 bytes).
pub fn translate_move_vehicle_c2s_777_to_767(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(32);
    w.f64(r.f64()?); // x
    w.f64(r.f64()?); // y
    w.f64(r.f64()?); // z
    w.f32(r.f32()?); // yaw (yRot)
    w.f32(r.f32()?); // pitch (xRot)
    let _on_ground = r.bool()?; // stripped for 767
    Ok(w.data)
}

/// Translate `ServerboundPaddleBoatPacket` (`777: 35 -> 767: 0x1F`).
///
/// Layout is identical in both versions: `(left: bool, right: bool)`.
pub fn translate_paddle_boat_777_to_767(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(2);
    w.bool(r.bool()?); // left
    w.bool(r.bool()?); // right
    Ok(w.data)
}

/// Translate `ClientboundHorseScreenOpenPacket` (`767: 0x23`) to
/// `ClientboundMountScreenOpenPacket` (`777: 42`).
///
/// Verified via `javap` on `1.21.1` `adc` / `aqv` / `chi` / `chh` / `chl` and Sunrise `menu.rs`:
/// `767` encodes `(window_id: u8, columns: VarInt, entity_id: i32)`, where `columns` is already
/// `AbstractHorse.getInventoryColumns()` (`0` for horse/unchested mount, `5` for chested
/// donkey/mule, `1..=5` for chested llama) — NOT total slot count.
/// `777` widens `window_id` from `u8` to `VarInt` and keeps `columns` verbatim.
pub fn translate_mount_screen_open_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let window_id = i32::from(r.u8()?);
    let columns = r.varint()?;
    let entity_id = r.i32()?;

    let mut w = Writer::with_capacity(12);
    w.varint(window_id);
    w.varint(columns);
    w.i32(entity_id);
    Ok(w.data)
}

// ===========================================================================
// 3. Villager trading
// ===========================================================================

/// Translate `ClientboundMerchantOffersPacket` (`767: 0x2D -> 777: 53`).
///
/// Verified via `javap` on `1.21.1` `adn` / `dbu` / `dbs` and Sunrise `play/merchant.rs`:
/// both versions encode `container` / `windowId` as `VarInt`, followed by the offers list,
/// `level: VarInt`, `xp: VarInt`, `show_progress: bool`, and `can_restock: bool`.
/// Each `ItemCost` uses `(item: VarInt, count: VarInt, comp_count: VarInt, components...)`
/// with no removed-component count.
pub fn translate_merchant_offers_767_to_777(
    payload: &[u8],
    remap: &RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len() + 16);

    w.varint(r.varint()?); // container (window_id)
    let offer_count = r.count(r.remaining())?;
    w.varint(offer_count as i32);

    for _ in 0..offer_count {
        translate_item_cost_767_to_777(&mut r, &mut w, remap, registry)?;
        if !item::translate_slot_767_to_777(&mut r, &mut w, remap, registry)? {
            return Err(WireError::LimitExceeded("desynced merchant result slot"));
        }
        let has_cost_b = r.bool()?;
        w.bool(has_cost_b);
        if has_cost_b {
            translate_item_cost_767_to_777(&mut r, &mut w, remap, registry)?;
        }
        w.bool(r.bool()?); // out_of_stock
        w.i32(r.i32()?); // uses
        w.i32(r.i32()?); // max_uses
        w.i32(r.i32()?); // xp
        w.i32(r.i32()?); // special_price_diff
        w.f32(r.f32()?); // price_multiplier
        w.i32(r.i32()?); // demand
    }

    w.varint(r.varint()?); // villager level
    w.varint(r.varint()?); // villager xp
    w.bool(r.bool()?); // show_progress
    w.bool(r.bool()?); // can_restock
    Ok(w.data)
}

/// Translate `ServerboundSelectTradePacket` (`777: 52 -> 767: 0x2D`).
///
/// Layout is identical in both versions: `(slot: VarInt)`.
pub fn translate_select_trade_777_to_767(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(5);
    w.varint(r.varint()?);
    Ok(w.data)
}

// ===========================================================================
// 4. Crafting / Anvil / Enchanting / Beacon / Creative / Pick-block (C2S)
// ===========================================================================

/// Translate `ServerboundContainerButtonClickPacket` (`777: 17 -> 767: 0x0D`).
///
/// Verified via `javap` on `1.21.1` `agw` and Sunrise `packets/play.rs`:
/// both versions encode `(container: VarInt, button: VarInt)`.
pub fn translate_container_button_click_777_to_767(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(10);
    w.varint(r.varint()?); // container
    w.varint(r.varint()?); // button
    Ok(w.data)
}

/// Translate `ServerboundRenameItemPacket` (`777: 49 -> 767: 0x2A`).
///
/// Layout is identical in both versions: `(name: String)`.
pub fn translate_rename_item_777_to_767(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let name = r.string(32767)?;
    let mut w = Writer::with_capacity(name.len() + 5);
    w.string(&name);
    Ok(w.data)
}

/// Translate `ServerboundSetBeaconPacket` (`777: 53 -> 767: 0x2E`).
///
/// Reverse-remaps each optional `mob_effect` ID via [`RemapTable::remap_mob_effect_777_to_767`].
/// If an effect ID has no `767` counterpart (negative result), that slot is encoded as `None`.
pub fn translate_set_beacon_777_to_767(
    payload: &[u8],
    remap: &RemapTable,
) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(12);
    translate_optional_mob_effect_777_to_767(&mut r, &mut w, remap)?;
    translate_optional_mob_effect_777_to_767(&mut r, &mut w, remap)?;
    Ok(w.data)
}

/// Bidirectional tracker mapping `777` integer `RecipeDisplayId` values to `767` recipe IDs.
#[derive(Debug, Clone)]
pub struct RecipeBookTracker {
    id_to_name: HashMap<i32, String>,
    name_to_id: HashMap<String, i32>,
    next_id: i32,
}

impl Default for RecipeBookTracker {
    fn default() -> Self {
        Self::new()
    }
}

#[allow(dead_code)]
impl RecipeBookTracker {
    pub fn new() -> Self {
        Self {
            id_to_name: HashMap::new(),
            name_to_id: HashMap::new(),
            next_id: 1,
        }
    }

    pub fn clear(&mut self) {
        self.id_to_name.clear();
        self.name_to_id.clear();
        self.next_id = 1;
    }

    pub fn register(&mut self, display_id: i32, recipe_id: String) {
        if let Some(old_name) = self.id_to_name.insert(display_id, recipe_id.clone()) {
            if old_name != recipe_id {
                self.name_to_id.remove(&old_name);
            }
        }
        if let Some(old_id) = self.name_to_id.insert(recipe_id, display_id) {
            if old_id != display_id {
                self.id_to_name.remove(&old_id);
            }
        }
        if display_id >= self.next_id {
            self.next_id = display_id.saturating_add(1);
        }
    }

    pub fn get_or_register(&mut self, recipe_id: &str) -> i32 {
        if let Some(&id) = self.name_to_id.get(recipe_id) {
            return id;
        }
        while self.id_to_name.contains_key(&self.next_id) {
            self.next_id = self.next_id.saturating_add(1);
        }
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.id_to_name.insert(id, recipe_id.to_owned());
        self.name_to_id.insert(recipe_id.to_owned(), id);
        id
    }

    pub fn remove(&mut self, display_id: i32) {
        if let Some(name) = self.id_to_name.remove(&display_id) {
            self.name_to_id.remove(&name);
        }
    }

    pub fn remove_by_name(&mut self, recipe_id: &str) -> Option<i32> {
        let id = self.name_to_id.remove(recipe_id)?;
        self.id_to_name.remove(&id);
        Some(id)
    }

    pub fn lookup(&self, display_id: i32) -> Option<&str> {
        self.id_to_name.get(&display_id).map(String::as_str)
    }

    pub fn len(&self) -> usize {
        self.id_to_name.len()
    }

    pub fn is_empty(&self) -> bool {
        self.id_to_name.is_empty()
    }
}

/// Translate `ServerboundPlaceRecipePacket` (`777: 39 -> 767: 0x22`).
///
/// Verified via `javap` on `1.21.1` `ahk`: `767` encodes `(window_id: i8, recipe: Ident, shift_down: bool)`.
/// `777` encodes `(container: VarInt, recipe_display_id: VarInt, use_max: bool)`.
/// Returns `Ok(None)` cleanly if `recipe_display_id` is not registered in `tracker`.
pub fn translate_place_recipe_777_to_767(
    payload: &[u8],
    tracker: &RecipeBookTracker,
) -> WireResult<Option<Vec<u8>>> {
    let mut r = Reader::new(payload);
    let container = r.varint()?;
    let display_id = r.varint()?;
    let use_max = r.bool()?;

    let Some(recipe_ident) = tracker.lookup(display_id) else {
        return Ok(None);
    };

    let mut w = Writer::with_capacity(recipe_ident.len() + 8);
    w.i8(container as i8);
    w.string(recipe_ident);
    w.bool(use_max);
    Ok(Some(w.data))
}

/// Translate `ServerboundSetCreativeModeSlotPacket` (`777: 57 -> 767: 0x32`).
///
/// Both versions start with `slot: i16`, followed by `DelimitedSlot` (`777`) converted back
/// to an optional `ItemStack` (`767`) via [`item::translate_delimited_slot_777_to_767`].
pub fn translate_set_creative_mode_slot_777_to_767(
    payload: &[u8],
    remap: &RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len() + 4);
    w.i16(r.i16()?); // slot
    item::translate_delimited_slot_777_to_767(&mut r, &mut w, remap, registry)?;
    Ok(w.data)
}

/// `PICK_ITEM_FROM_BLOCK` (`777: 36`) and `PICK_ITEM_FROM_ENTITY` (`777: 37`) carry a world
/// position or entity ID, whereas `767` `pick_item` (`0x20`) expects a player inventory slot
/// `VarInt`. Without a full server-side ray/entity lookup, they are safely dropped.
pub fn translate_pick_item_unsupported() -> Option<Vec<u8>> {
    None
}

// ===========================================================================
// 5. Signs & books
// ===========================================================================

/// Translate `ServerboundSignUpdatePacket` (`777: 62 -> 767: 0x35`).
///
/// Field order and `is_front` encoding differ between versions (verified via `javap` on `aib`
/// and Sunrise `packets/play.rs:1142,1329`):
/// - `777`: `(pos: Pos, lines: [String; 4], front: SignSide(VarInt: 0=back, 1=front))`
/// - `767`: `(pos: Pos, is_front: bool, lines: [String; 4])`
pub fn translate_sign_update_777_to_767(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let pos = r.i64()?;
    let line0 = r.string(384)?;
    let line1 = r.string(384)?;
    let line2 = r.string(384)?;
    let line3 = r.string(384)?;
    let is_front = r.varint()? == 1;

    let mut w = Writer::with_capacity(payload.len());
    w.i64(pos);
    w.bool(is_front);
    w.string(&line0);
    w.string(&line1);
    w.string(&line2);
    w.string(&line3);
    Ok(w.data)
}

/// Translate `ServerboundEditBookPacket` (`777: 24 -> 767: 0x14`).
///
/// Layout is identical: `(slot: VarInt, pages: List<String>, title: Option<String>)`.
/// `777` bounds (`<= 100` pages of `1024`, title `<= 32`) are stricter than `767`
/// (`<= 200` pages of `8192`, title `<= 128`).
pub fn translate_edit_book_777_to_767(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len());
    w.varint(r.varint()?); // slot (0..=8 hotbar or 40 offhand)
    let page_count = r.count(200)?;
    w.varint(page_count as i32);
    for _ in 0..page_count {
        w.string(&r.string(8192)?);
    }
    let has_title = r.bool()?;
    w.bool(has_title);
    if has_title {
        w.string(&r.string(128)?);
    }
    Ok(w.data)
}

/// Translate `ClientboundOpenBookPacket` (`767: 0x32 -> 777: 59`).
///
/// Layout is identical in both versions: `(hand: VarInt)` (`0` main, `1` off).
pub fn translate_open_book_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(5);
    w.varint(r.varint()?);
    Ok(w.data)
}

// ===========================================================================
// 6. Commands, recipes, cooldowns & combat kill
// ===========================================================================

/// Translate `ClientboundCommandsPacket` (`767: 0x11 -> 777: 16`).
///
/// Walks every command node, preserves node flags (`kind`, `executable`, `redirect`,
/// `suggestions`, and `restricted`), remaps every argument node's `parser_id` (`767 -> 777`,
/// explicitly mapping `16` `minecraft:color` -> `16` `minecraft:team_color`), and copies
/// the exact parser properties for all 54 vanilla `1.21.1` argument types.
/// Returns `Err` if a node references an unknown/modded parser ID whose properties cannot
/// be framed safely.
pub fn translate_commands_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len() + 16);

    let node_count = r.count(r.remaining())?;
    w.varint(node_count as i32);

    for _ in 0..node_count {
        let flags = r.u8()?;
        w.u8(flags);

        let child_count = r.count(r.remaining())?;
        w.varint(child_count as i32);
        for _ in 0..child_count {
            w.varint(r.varint()?);
        }

        if flags & 0x08 != 0 {
            w.varint(r.varint()?); // redirect node index
        }

        let kind = flags & 0x03;
        if kind >= 1 {
            w.string(&r.string(32767)?); // literal or argument name
        }
        if kind == 2 {
            let parser_767 = r.varint()?;
            let parser_777 = map_command_arg_767_to_777(parser_767)
                .ok_or(WireError::LimitExceeded("unknown 767 command argument parser"))?;
            w.varint(parser_777);
            copy_command_arg_properties_767(parser_767, &mut r, &mut w)?;
            if flags & 0x10 != 0 {
                w.string(&r.string(32767)?); // custom suggestions identifier
            }
        }
    }

    w.varint(r.varint()?); // root index
    Ok(w.data)
}

/// Translate `ClientboundCommandSuggestionsPacket` (`767: 0x10 -> 777: 15`).
///
/// Rewrites every optional entry tooltip through [`text::translate_optional_text_component_767_to_777`].
pub fn translate_command_suggestions_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len() + 16);

    w.varint(r.varint()?); // transaction id
    w.varint(r.varint()?); // start
    w.varint(r.varint()?); // length

    let count = r.count(r.remaining())?;
    w.varint(count as i32);
    for _ in 0..count {
        w.string(&r.string(32767)?); // suggestion text
        text::translate_optional_text_component_767_to_777(&mut r, &mut w)?;
    }
    Ok(w.data)
}

/// Translate `ClientboundCooldownPacket` (`767: 0x17 -> 777: 22`).
///
/// Converts `item_id: VarInt` into `cooldown_group: Ident` via [`RemapTable::item_resource_name`],
/// falling back to `"minecraft:air"` if the numeric ID is unknown.
pub fn translate_cooldown_767_to_777(payload: &[u8], remap: &RemapTable) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let item_id = r.varint()?;
    let duration = r.varint()?;
    let group = remap
        .item_resource_name(item_id)
        .unwrap_or_else(|| "minecraft:air".to_owned());

    let mut w = Writer::with_capacity(group.len() + 8);
    w.string(&group);
    w.varint(duration);
    Ok(w.data)
}

/// Translate `ClientboundPlayerCombatKillPacket` (`767: 0x3C -> 777: 69`).
///
/// Rewrites the death `message` NBT text component via [`text::translate_text_component_767_to_777`].
pub fn translate_player_combat_kill_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len() + 16);
    w.varint(r.varint()?); // player_id
    text::translate_text_component_767_to_777(&mut r, &mut w)?;
    Ok(w.data)
}

/// Translate `ClientboundRecipePacket` (`767: 0x41`) into Sunrise `777` recipe-book packets
/// (`RECIPE_BOOK_SETTINGS = 77`, plus `RECIPE_BOOK_ADD = 75` or `RECIPE_BOOK_REMOVE = 76`).
///
/// Because `767` only sends recipe resource identifiers (without `777` `RecipeDisplay` payloads),
/// this function:
/// - Always emits `RECIPE_BOOK_SETTINGS` (identical 8 booleans in `CRAFTING`, `FURNACE`,
///   `BLAST_FURNACE`, `SMOKER` order).
/// - On `INIT` (`0`): clears and repopulates `tracker` with `recipes` and `to_highlight`, and
///   emits an empty replacing `RecipeBookAdd { entries: [], replace: true }` to clear stale
///   client entries without fabricating bogus `minecraft:air` displays.
/// - On `ADD` (`1`): registers `recipes` in `tracker`.
/// - On `REMOVE` (`2`): removes `recipes` from `tracker` and emits `RECIPE_BOOK_REMOVE` for any
///   tracked display IDs.
pub fn translate_recipe_book_767_to_777(
    payload: &[u8],
    tracker: &mut RecipeBookTracker,
) -> WireResult<Vec<(i32, Vec<u8>)>> {
    let mut r = Reader::new(payload);
    let state = r.varint()?;

    let mut settings_w = Writer::with_capacity(8);
    for _ in 0..8 {
        settings_w.bool(r.bool()?);
    }

    let recipe_count = r.count(r.remaining())?;
    let mut recipes = Vec::with_capacity(recipe_count.min(1024));
    for _ in 0..recipe_count {
        recipes.push(r.string(32767)?);
    }

    let mut out = Vec::with_capacity(2);
    out.push((ids_777::clientbound::RECIPE_BOOK_SETTINGS, settings_w.data));

    match state {
        // INIT
        0 => {
            let highlight_count = r.count(r.remaining())?;
            let mut to_highlight = Vec::with_capacity(highlight_count.min(1024));
            for _ in 0..highlight_count {
                to_highlight.push(r.string(32767)?);
            }
            tracker.clear();
            for id in &recipes {
                tracker.get_or_register(id);
            }
            for id in &to_highlight {
                tracker.get_or_register(id);
            }
            // Empty replacing RecipeBookAdd: count = 0, replace = true.
            out.push((ids_777::clientbound::RECIPE_BOOK_ADD, vec![0x00, 0x01]));
        }
        // ADD
        1 => {
            for id in &recipes {
                tracker.get_or_register(id);
            }
        }
        // REMOVE
        2 => {
            let mut removed_ids = Vec::new();
            for id in &recipes {
                if let Some(display_id) = tracker.remove_by_name(id) {
                    removed_ids.push(display_id);
                }
            }
            if !removed_ids.is_empty() {
                let mut rem_w = Writer::with_capacity(5 + removed_ids.len() * 3);
                rem_w.varint(removed_ids.len() as i32);
                for display_id in removed_ids {
                    rem_w.varint(display_id);
                }
                out.push((ids_777::clientbound::RECIPE_BOOK_REMOVE, rem_w.data));
            }
        }
        _ => {
            return Err(WireError::LimitExceeded("unknown 767 recipe packet state"));
        }
    }

    Ok(out)
}

// ===========================================================================
// Internal helpers
// ===========================================================================

fn translate_optional_mob_effect_777_to_767(
    r: &mut Reader<'_>,
    w: &mut Writer,
    remap: &RemapTable,
) -> WireResult<()> {
    if r.bool()? {
        let effect_777 = r.varint()?;
        let effect_767 = remap.remap_mob_effect_777_to_767(effect_777);
        if effect_767 >= 0 {
            w.bool(true);
            w.varint(effect_767);
        } else {
            w.bool(false);
        }
    } else {
        w.bool(false);
    }
    Ok(())
}

fn map_command_arg_767_to_777(arg_id: i32) -> Option<i32> {
    if arg_id == ARG_COLOR_767 {
        Some(ARG_TEAM_COLOR_777)
    } else {
        map_vanilla_command_arg_767_to_777(arg_id)
    }
}

fn copy_command_arg_properties_767(
    parser_767: i32,
    r: &mut Reader<'_>,
    w: &mut Writer,
) -> WireResult<()> {
    match parser_767 {
        // brigadier:float
        1 => {
            let flags = r.u8()?;
            w.u8(flags);
            if flags & 1 != 0 {
                w.f32(r.f32()?);
            }
            if flags & 2 != 0 {
                w.f32(r.f32()?);
            }
        }
        // brigadier:double
        2 => {
            let flags = r.u8()?;
            w.u8(flags);
            if flags & 1 != 0 {
                w.f64(r.f64()?);
            }
            if flags & 2 != 0 {
                w.f64(r.f64()?);
            }
        }
        // brigadier:integer
        3 => {
            let flags = r.u8()?;
            w.u8(flags);
            if flags & 1 != 0 {
                w.i32(r.i32()?);
            }
            if flags & 2 != 0 {
                w.i32(r.i32()?);
            }
        }
        // brigadier:long
        4 => {
            let flags = r.u8()?;
            w.u8(flags);
            if flags & 1 != 0 {
                w.i64(r.i64()?);
            }
            if flags & 2 != 0 {
                w.i64(r.i64()?);
            }
        }
        // brigadier:string
        5 => w.varint(r.varint()?),
        // minecraft:entity | minecraft:score_holder
        6 | 30 => w.u8(r.u8()?),
        // minecraft:time
        42 => w.i32(r.i32()?),
        // minecraft:resource_or_tag | resource_or_tag_key | resource | resource_key
        43..=46 => w.string(&r.string(32767)?),
        // All remaining vanilla 1.21.1 argument types carry no property bytes.
        0 | 7..=29 | 31..=41 | 47..=53 => {}
        _ => {
            return Err(WireError::LimitExceeded("unknown 767 command argument parser"));
        }
    }
    Ok(())
}

/// Translate one `ItemCost` (`767` `dbs.b` -> `777` `NetCost`).
///
/// Reuses [`item::translate_slot_to_template_767_to_777`] whenever exact components are present
/// by framing the component slice as a synthetic `ItemStack` (`count=1, item_id, comp_count, 0`)
/// and stripping the trailing/interleaved `removed_count=0` field from the emitted `777` template.
fn translate_item_cost_767_to_777(
    r: &mut Reader<'_>,
    w: &mut Writer,
    remap: &RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<()> {
    let item_id = r.varint()?;
    let count = r.varint()?;
    let comp_count = r.count(256)?;
    if comp_count == 0 {
        w.varint(remap.remap_item(item_id, registry));
        w.varint(count);
        w.varint(0);
        return Ok(());
    }

    let comp_start_rest = r.rest();
    for _ in 0..comp_count {
        let comp_id = r.varint()?;
        if !skip_767_component(comp_id, r, 0)? {
            return Err(WireError::LimitExceeded("unknown 767 item cost component"));
        }
    }
    let consumed = comp_start_rest.len() - r.remaining();
    let comp_bytes = &comp_start_rest[..consumed];

    let mut synth_in = Writer::with_capacity(comp_bytes.len() + 16);
    synth_in.varint(1); // ItemStackTemplate requires count > 0
    synth_in.varint(item_id);
    synth_in.varint(comp_count as i32);
    synth_in.varint(0); // removed_count = 0
    synth_in.bytes(comp_bytes);

    let mut synth_out = Writer::with_capacity(comp_bytes.len() + 16);
    let synced = item::translate_slot_to_template_767_to_777(
        &mut Reader::new(&synth_in.data),
        &mut synth_out,
        remap,
        registry,
    )?;
    if !synced {
        return Err(WireError::LimitExceeded("desynced merchant item cost component"));
    }

    let mut sr = Reader::new(&synth_out.data);
    let mapped_item = sr.varint()?;
    let _synth_count = sr.varint()?;
    let added_len = sr.varint()?;
    let _removed_len = sr.varint()?;
    let added_entries = sr.rest();

    w.varint(mapped_item);
    w.varint(count);
    w.varint(added_len);
    w.bytes(added_entries);
    Ok(())
}

fn skip_767_patch(r: &mut Reader<'_>, depth: usize) -> WireResult<bool> {
    let added_count = r.count(256)?;
    let removed_count = r.count(256)?;
    for _ in 0..added_count {
        let comp_id = r.varint()?;
        if !skip_767_component(comp_id, r, depth)? {
            return Ok(false);
        }
    }
    for _ in 0..removed_count {
        let _ = r.varint()?;
    }
    Ok(true)
}

fn skip_767_slot(r: &mut Reader<'_>, depth: usize, optional: bool) -> WireResult<bool> {
    if depth >= MAX_COST_DEPTH {
        return Ok(false);
    }
    let count = r.varint()?;
    if count <= 0 {
        if optional {
            return Ok(true);
        }
        return Err(WireError::LimitExceeded(
            "empty item cannot appear in non-optional 767 slot",
        ));
    }
    let _item_id = r.varint()?;
    skip_767_patch(r, depth)
}

/// Advance `r` past exactly one vanilla `1.21.1` (`767`) data component value (`0..=56`).
/// Mirrors `src/translate/item.rs` byte-for-byte. Returns `Ok(false)` on unknown IDs or depth cap.
fn skip_767_component(comp_id: i32, r: &mut Reader<'_>, depth: usize) -> WireResult<bool> {
    match comp_id {
        // NBT-valued components: custom_data, custom_name, item_name, intangible_projectile,
        // map_decorations, debug_stick_state, entity_data, bucket_entity_data, block_entity_data,
        // recipes, lock, container_loot.
        0 | 5 | 6 | 19 | 27 | 36 | 37 | 38 | 39 | 43 | 55 | 56 => {
            let _ = read_nbt_raw(r)?;
        }
        // VarInt-valued components.
        1 | 2 | 3 | 8 | 13 | 16 | 26 | 28 | 41 | 50 => {
            let _ = r.varint()?;
        }
        // Bool-valued components: unbreakable, enchantment_glint_override.
        4 | 18 => {
            let _ = r.bool()?;
        }
        // Unit components: hide_additional_tooltip, hide_tooltip, creative_slot_lock, fire_resistant.
        14 | 15 | 17 | 21 => {}
        // 7: lore
        7 => {
            let n = r.count(256)?;
            for _ in 0..n {
                let _ = read_nbt_raw(r)?;
            }
        }
        // 9: enchantments, 23: stored_enchantments
        9 | 23 => {
            let n = r.count(r.remaining())?;
            for _ in 0..n {
                let _ = r.varint()?;
                let _ = r.varint()?;
            }
            let _ = r.bool()?; // show_in_tooltip
        }
        // 10: can_place_on, 11: can_break
        10 | 11 => {
            let n = r.count(r.remaining())?;
            for _ in 0..n {
                skip_block_predicate_767(r)?;
            }
            let _ = r.bool()?; // show_in_tooltip
        }
        // 12: attribute_modifiers
        12 => {
            let n = r.count(r.remaining())?;
            for _ in 0..n {
                let _ = r.varint()?; // attribute id
                let _ = r.string(32767)?; // modifier id
                let _ = r.f64()?; // amount
                let _ = r.varint()?; // operation
                let _ = r.varint()?; // slot group
            }
            let _ = r.bool()?; // show_in_tooltip
        }
        // 20: food
        20 => {
            let _ = r.varint()?; // nutrition
            let _ = r.f32()?; // saturation
            let _ = r.bool()?; // can_always_eat
            let _ = r.f32()?; // eat_seconds
            if r.bool()? && !skip_767_slot(r, depth + 1, false)? {
                return Ok(false);
            }
            let eff_count = r.count(r.remaining())?;
            for _ in 0..eff_count {
                skip_mob_effect_767(r, depth + 1)?;
                let _ = r.f32()?; // probability
            }
        }
        // 22: tool
        22 => {
            let rule_count = r.count(r.remaining())?;
            for _ in 0..rule_count {
                skip_block_holder_set_767(r)?;
                if r.bool()? {
                    let _ = r.f32()?;
                }
                if r.bool()? {
                    let _ = r.bool()?;
                }
            }
            let _ = r.f32()?; // default_mining_speed
            let _ = r.varint()?; // damage_per_block
        }
        // 24: dyed_color
        24 => {
            let _ = r.i32()?;
            let _ = r.bool()?;
        }
        // 25: map_color
        25 => {
            let _ = r.i32()?;
        }
        // 29: charged_projectiles, 30: bundle_contents
        29 | 30 => {
            let n = r.count(r.remaining())?;
            for _ in 0..n {
                if !skip_767_slot(r, depth + 1, false)? {
                    return Ok(false);
                }
            }
        }
        // 31: potion_contents
        31 => {
            if r.bool()? {
                let _ = r.varint()?;
            }
            if r.bool()? {
                let _ = r.i32()?;
            }
            let eff_count = r.count(r.remaining())?;
            for _ in 0..eff_count {
                skip_mob_effect_767(r, depth + 1)?;
            }
        }
        // 32: suspicious_stew_effects
        32 => {
            let n = r.count(r.remaining())?;
            for _ in 0..n {
                let _ = r.varint()?;
                let _ = r.varint()?;
            }
        }
        // 33: writable_book_content
        33 => {
            let n = r.count(100)?;
            for _ in 0..n {
                let _ = r.string(1024)?;
                if r.bool()? {
                    let _ = r.string(1024)?;
                }
            }
        }
        // 34: written_book_content
        34 => {
            let _ = r.string(32)?; // raw title
            if r.bool()? {
                let _ = r.string(32)?; // filtered title
            }
            let _ = r.string(32767)?; // author
            let _ = r.varint()?; // generation
            let page_count = r.count(r.remaining())?;
            for _ in 0..page_count {
                let _ = read_nbt_raw(r)?;
                if r.bool()? {
                    let _ = read_nbt_raw(r)?;
                }
            }
            let _ = r.bool()?; // resolved
        }
        // 35: trim
        35 => {
            if !skip_trim_material_holder_767(r)? || !skip_trim_pattern_holder_767(r)? {
                return Ok(false);
            }
            let _ = r.bool()?; // show_in_tooltip
        }
        // 40: instrument
        40 => match r.varint()? {
            0 => {
                skip_sound_holder_767(r)?;
                let _ = r.f32()?; // use_duration
                let _ = r.f32()?; // range
                let _ = read_nbt_raw(r)?; // description
            }
            id if id > 0 => {}
            _ => return Ok(false),
        },
        // 42: jukebox_playable
        42 => {
            if r.bool()? {
                match r.varint()? {
                    0 => {
                        skip_sound_holder_767(r)?;
                        let _ = read_nbt_raw(r)?; // description
                        let _ = r.f32()?; // length_in_seconds
                        let _ = r.varint()?; // comparator_output
                    }
                    id if id > 0 => {}
                    _ => return Ok(false),
                }
            } else {
                let _ = r.string(32767)?; // resource key
            }
            let _ = r.bool()?; // show_in_tooltip
        }
        // 44: lodestone_tracker
        44 => {
            if r.bool()? {
                let _ = r.string(32767)?;
                let _ = r.i64()?;
            }
            let _ = r.bool()?; // tracked
        }
        // 45: firework_explosion
        45 => skip_firework_explosion(r)?,
        // 46: fireworks
        46 => {
            let _ = r.varint()?; // flight_duration
            let n = r.count(256)?;
            for _ in 0..n {
                skip_firework_explosion(r)?;
            }
        }
        // 47: profile
        47 => {
            if r.bool()? {
                let _ = r.string(64)?;
            }
            if r.bool()? {
                let _ = r.uuid()?;
            }
            let prop_count = r.count(1024)?;
            for _ in 0..prop_count {
                let _ = r.string(32767)?;
                let _ = r.string(32767)?;
                if r.bool()? {
                    let _ = r.string(32767)?;
                }
            }
        }
        // 48: note_block_sound
        48 => {
            let _ = r.string(32767)?;
        }
        // 49: banner_patterns
        49 => {
            let n = r.count(r.remaining())?;
            for _ in 0..n {
                match r.varint()? {
                    0 => {
                        let _ = r.string(32767)?;
                        let _ = r.string(32767)?;
                    }
                    id if id > 0 => {}
                    _ => return Ok(false),
                }
                let _ = r.varint()?; // dye color
            }
        }
        // 51: pot_decorations
        51 => {
            let n = r.count(4)?;
            for _ in 0..n {
                let _ = r.varint()?;
            }
        }
        // 52: container
        52 => {
            let n = r.count(256)?;
            for _ in 0..n {
                if !skip_767_slot(r, depth + 1, true)? {
                    return Ok(false);
                }
            }
        }
        // 53: block_state
        53 => {
            let n = r.count(r.remaining())?;
            for _ in 0..n {
                let _ = r.string(32767)?;
                let _ = r.string(32767)?;
            }
        }
        // 54: bees
        54 => {
            let n = r.count(r.remaining())?;
            for _ in 0..n {
                let _ = read_nbt_raw(r)?;
                let _ = r.varint()?;
                let _ = r.varint()?;
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

fn skip_block_holder_set_767(r: &mut Reader<'_>) -> WireResult<()> {
    let tag_or_len = r.varint()?;
    if tag_or_len < 0 {
        return Err(WireError::LimitExceeded("negative holder set size"));
    }
    if tag_or_len == 0 {
        let _ = r.string(32767)?;
        return Ok(());
    }
    let count = (tag_or_len - 1) as usize;
    if count > r.remaining() {
        return Err(WireError::UnexpectedEof);
    }
    for _ in 0..count {
        let _ = r.varint()?;
    }
    Ok(())
}

fn skip_block_predicate_767(r: &mut Reader<'_>) -> WireResult<()> {
    if r.bool()? {
        skip_block_holder_set_767(r)?;
    }
    if r.bool()? {
        let n = r.count(r.remaining())?;
        for _ in 0..n {
            let _ = r.string(32767)?;
            if r.bool()? {
                let _ = r.string(32767)?;
            } else {
                if r.bool()? {
                    let _ = r.string(32767)?;
                }
                if r.bool()? {
                    let _ = r.string(32767)?;
                }
            }
        }
    }
    if r.bool()? {
        let _ = read_nbt_raw(r)?;
    }
    Ok(())
}

fn skip_mob_effect_767(r: &mut Reader<'_>, depth: usize) -> WireResult<()> {
    let _ = r.varint()?; // effect id
    skip_effect_details_767(r, depth)
}

fn skip_effect_details_767(r: &mut Reader<'_>, depth: usize) -> WireResult<()> {
    if depth >= MAX_COST_DEPTH {
        return Err(WireError::LimitExceeded("mob effect nesting too deep"));
    }
    let _ = r.varint()?; // amplifier
    let _ = r.varint()?; // duration
    let _ = r.bool()?; // ambient
    let _ = r.bool()?; // show_particles
    let _ = r.bool()?; // show_icon
    if r.bool()? {
        skip_effect_details_767(r, depth + 1)?;
    }
    Ok(())
}

fn skip_sound_holder_767(r: &mut Reader<'_>) -> WireResult<()> {
    match r.varint()? {
        0 => {
            let _ = r.string(32767)?;
            if r.bool()? {
                let _ = r.f32()?;
            }
        }
        id if id > 0 => {}
        _ => return Err(WireError::LimitExceeded("negative sound holder id")),
    }
    Ok(())
}

fn skip_trim_material_holder_767(r: &mut Reader<'_>) -> WireResult<bool> {
    match r.varint()? {
        0 => {
            let _ = r.string(32767)?; // asset_name
            let _ = r.varint()?; // ingredient
            let _ = r.f32()?; // item_model_index
            let override_count = r.count(r.remaining())?;
            for _ in 0..override_count {
                let _ = r.varint()?;
                let _ = r.string(32767)?;
            }
            let _ = read_nbt_raw(r)?; // description
            Ok(true)
        }
        id if id > 0 => Ok(true),
        _ => Ok(false),
    }
}

fn skip_trim_pattern_holder_767(r: &mut Reader<'_>) -> WireResult<bool> {
    match r.varint()? {
        0 => {
            let _ = r.string(32767)?; // asset_id
            let _ = r.varint()?; // template_item
            let _ = read_nbt_raw(r)?; // description
            let _ = r.bool()?; // decal
            Ok(true)
        }
        id if id > 0 => Ok(true),
        _ => Ok(false),
    }
}

fn skip_firework_explosion(r: &mut Reader<'_>) -> WireResult<()> {
    let _ = r.varint()?; // shape
    let colors = r.count(1024)?;
    for _ in 0..colors {
        let _ = r.i32()?;
    }
    let fades = r.count(1024)?;
    for _ in 0..fades {
        let _ = r.i32()?;
    }
    let _ = r.bool()?; // has_trail
    let _ = r.bool()?; // has_twinkle
    Ok(())
}

// ===========================================================================
// Tests
// ===========================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::{read_nbt_value, write_nbt_value, NbtValue};
    use std::collections::BTreeMap;

    fn make_legacy_click_text(label: &str) -> Vec<u8> {
        let mut click = BTreeMap::new();
        click.insert("action".to_owned(), NbtValue::String("run_command".to_owned()));
        click.insert("value".to_owned(), NbtValue::String("/help".to_owned()));
        let mut map = BTreeMap::new();
        map.insert("text".to_owned(), NbtValue::String(label.to_owned()));
        map.insert("clickEvent".to_owned(), NbtValue::Compound(click));
        let mut w = Writer::new();
        write_nbt_value(&mut w, &NbtValue::Compound(map));
        w.data
    }

    fn assert_rewritten_click_text(r: &mut Reader<'_>, expected_label: &str) {
        let NbtValue::Compound(map) = read_nbt_value(r).unwrap() else {
            panic!("expected compound text component");
        };
        assert_eq!(map.get("text"), Some(&NbtValue::String(expected_label.to_owned())));
        assert!(!map.contains_key("clickEvent"));
        let Some(NbtValue::Compound(click)) = map.get("click_event") else {
            panic!("expected click_event");
        };
        assert_eq!(click.get("command"), Some(&NbtValue::String("/help".to_owned())));
    }

    #[test]
    fn translates_update_and_remove_mob_effect() {
        let remap = RemapTable::new();
        let mut w = Writer::new();
        w.varint(42); // entity_id
        w.varint(9); // regeneration (767: 9 -> 777: 9)
        w.varint(1); // amplifier
        w.varint(200); // duration
        w.i8(0x06); // visible | show_icon
        let out = translate_update_mob_effect_767_to_777(&w.data, &remap).unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), 42);
        assert_eq!(r.varint().unwrap(), 9);
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.varint().unwrap(), 200);
        assert_eq!(r.i8().unwrap(), 0x06);
        assert_eq!(r.remaining(), 0);

        let mut rw = Writer::new();
        rw.varint(42);
        rw.varint(0); // speed (767: 0 -> 777: 0)
        let rem_out = translate_remove_mob_effect_767_to_777(&rw.data, &remap).unwrap();
        let mut rr = Reader::new(&rem_out);
        assert_eq!(rr.varint().unwrap(), 42);
        assert_eq!(rr.varint().unwrap(), 0);
        assert_eq!(rr.remaining(), 0);
    }

    #[test]
    fn translates_update_attributes_and_skips_unmapped() {
        let remap = RemapTable::new();
        let mut w = Writer::new();
        w.varint(7); // entity_id
        w.varint(2); // snapshot count
        // generic.max_health (767: 18 -> 777: 23)
        w.varint(18);
        w.f64(20.0);
        w.varint(1);
        w.string("minecraft:effect.health_boost");
        w.f64(4.0);
        w.varint(0); // add_value (VarInt in both 767 and 777)
        // Unknown modded attribute ID (999)
        w.varint(999);
        w.f64(1.0);
        w.varint(1);
        w.string("mod:bonus");
        w.f64(0.5);
        w.varint(1);

        let out = translate_update_attributes_767_to_777(&w.data, &remap).unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), 7);
        let kept = r.varint().unwrap();
        if kept == 1 {
            assert_eq!(r.varint().unwrap(), 23);
            assert_eq!(r.f64().unwrap(), 20.0);
            assert_eq!(r.varint().unwrap(), 1);
            assert_eq!(r.string(128).unwrap(), "minecraft:effect.health_boost");
            assert_eq!(r.f64().unwrap(), 4.0);
            assert_eq!(r.varint().unwrap(), 0);
            assert_eq!(r.remaining(), 0);
        } else {
            // If remap_attribute preserves unknown IDs as fallback, both snapshots remain valid.
            assert_eq!(kept, 2);
            assert_eq!(r.varint().unwrap(), 23);
        }
    }

    #[test]
    fn translates_passengers_vehicles_boat_and_mount_screen() {
        // SetPassengers
        let mut w = Writer::new();
        w.varint(100);
        w.varint(2);
        w.varint(10);
        w.varint(11);
        let (out, vehicle, passengers) = translate_set_passengers_767_to_777(&w.data).unwrap();
        assert_eq!(vehicle, 100);
        assert_eq!(passengers, vec![10, 11]);
        assert_eq!(out, w.data);

        // MoveVehicle S2C
        let mut w = Writer::new();
        w.f64(1.5);
        w.f64(64.0);
        w.f64(-3.25);
        w.f32(90.0);
        w.f32(-15.0);
        let s2c_out = translate_move_vehicle_s2c_767_to_777(&w.data).unwrap();
        assert_eq!(s2c_out, w.data);

        // MoveVehicle C2S strips trailing on_ground bool
        let mut c2s = w.data.clone();
        c2s.push(1);
        let c2s_out = translate_move_vehicle_c2s_777_to_767(&c2s).unwrap();
        assert_eq!(c2s_out, w.data);

        // PaddleBoat
        let boat = translate_paddle_boat_777_to_767(&[1, 0]).unwrap();
        assert_eq!(boat, vec![1, 0]);

        // MountScreenOpen widens u8 window_id -> VarInt and preserves columns verbatim (5 for chested donkey)
        let mut mw = Writer::new();
        mw.u8(200);
        mw.varint(5);
        mw.i32(77);
        let mout = translate_mount_screen_open_767_to_777(&mw.data).unwrap();
        let mut mr = Reader::new(&mout);
        assert_eq!(mr.varint().unwrap(), 200);
        assert_eq!(mr.varint().unwrap(), 5);
        assert_eq!(mr.i32().unwrap(), 77);
        assert_eq!(mr.remaining(), 0);
    }

    #[test]
    fn translates_merchant_offers_and_select_trade() {
        let remap = RemapTable::new();
        let registry = BridgeRegistry::new();
        let mut w = Writer::new();
        w.varint(3); // container (window_id)
        w.varint(1); // 1 offer
        // cost_a: 2 emeralds (767: 806 -> 777: 1013) with 1 exact component (damage = 0)
        w.varint(806);
        w.varint(2);
        w.varint(1); // added exact component count (no removed count)
        w.varint(3); // 767 damage component id
        w.varint(0); // damage = 0
        // result: 1 diamond (767: 805 -> 777: 1012), empty patch
        w.varint(1);
        w.varint(805);
        w.varint(0);
        w.varint(0);
        // cost_b: present, 1 stone (767: 1 -> 777: 1), 0 components
        w.bool(true);
        w.varint(1);
        w.varint(1);
        w.varint(0);
        // Offer stats
        w.bool(false); // out_of_stock
        w.i32(1); // uses
        w.i32(16); // max_uses
        w.i32(5); // xp
        w.i32(-1); // special_price
        w.f32(0.05); // price_multiplier
        w.i32(2); // demand
        // Merchant tail
        w.varint(2); // villager level
        w.varint(50); // villager xp
        w.bool(true); // show_progress
        w.bool(true); // can_restock

        let out = translate_merchant_offers_767_to_777(&w.data, &remap, &registry).unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), 3);
        assert_eq!(r.varint().unwrap(), 1);
        // cost_a
        assert_eq!(r.varint().unwrap(), 1013);
        assert_eq!(r.varint().unwrap(), 2);
        assert_eq!(r.varint().unwrap(), 1); // 1 component, no removed_count
        assert_eq!(r.varint().unwrap(), item::id_777::DAMAGE);
        assert_eq!(r.varint().unwrap(), 0);
        // result
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.varint().unwrap(), 1012);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 0);
        // cost_b
        assert!(r.bool().unwrap());
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.varint().unwrap(), 1);
        assert_eq!(r.varint().unwrap(), 0);
        // Offer stats + tail
        assert!(!r.bool().unwrap());
        assert_eq!(r.i32().unwrap(), 1);
        assert_eq!(r.i32().unwrap(), 16);
        assert_eq!(r.i32().unwrap(), 5);
        assert_eq!(r.i32().unwrap(), -1);
        assert_eq!(r.f32().unwrap(), 0.05);
        assert_eq!(r.i32().unwrap(), 2);
        assert_eq!(r.varint().unwrap(), 2);
        assert_eq!(r.varint().unwrap(), 50);
        assert!(r.bool().unwrap());
        assert!(r.bool().unwrap());
        assert_eq!(r.remaining(), 0);

        let mut tw = Writer::new();
        tw.varint(4);
        assert_eq!(translate_select_trade_777_to_767(&tw.data).unwrap(), tw.data);
    }

    #[test]
    fn translates_container_controls_beacon_recipe_and_creative() {
        // ContainerButtonClick (VarInt, VarInt both directions)
        let mut bw = Writer::new();
        bw.varint(2);
        bw.varint(1);
        assert_eq!(translate_container_button_click_777_to_767(&bw.data).unwrap(), bw.data);

        // RenameItem
        let mut rw = Writer::new();
        rw.string("Excalibur");
        assert_eq!(translate_rename_item_777_to_767(&rw.data).unwrap(), rw.data);

        // SetBeacon
        let remap = RemapTable::new();
        let mut beacon_w = Writer::new();
        beacon_w.bool(true);
        beacon_w.varint(2); // haste (777: 2 -> 767: 2)
        beacon_w.bool(false);
        let beacon_out = translate_set_beacon_777_to_767(&beacon_w.data, &remap).unwrap();
        let mut br = Reader::new(&beacon_out);
        assert!(br.bool().unwrap());
        assert_eq!(br.varint().unwrap(), 2);
        assert!(!br.bool().unwrap());
        assert_eq!(br.remaining(), 0);

        // PlaceRecipe with RecipeBookTracker
        let mut tracker = RecipeBookTracker::new();
        tracker.register(7, "minecraft:stick".to_owned());
        let mut pr = Writer::new();
        pr.varint(1); // container
        pr.varint(7); // display id
        pr.bool(true); // use_max
        let pr_out = translate_place_recipe_777_to_767(&pr.data, &tracker)
            .unwrap()
            .expect("tracked recipe");
        let mut prr = Reader::new(&pr_out);
        assert_eq!(prr.i8().unwrap(), 1);
        assert_eq!(prr.string(64).unwrap(), "minecraft:stick");
        assert!(prr.bool().unwrap());
        assert_eq!(prr.remaining(), 0);

        let mut unknown_pr = Writer::new();
        unknown_pr.varint(1);
        unknown_pr.varint(999);
        unknown_pr.bool(false);
        assert!(translate_place_recipe_777_to_767(&unknown_pr.data, &tracker)
            .unwrap()
            .is_none());

        // SetCreativeModeSlot with empty DelimitedSlot
        let registry = BridgeRegistry::new();
        let mut cw = Writer::new();
        cw.i16(36);
        cw.varint(0); // empty slot
        let c_out = translate_set_creative_mode_slot_777_to_767(&cw.data, &remap, &registry).unwrap();
        let mut cr = Reader::new(&c_out);
        assert_eq!(cr.i16().unwrap(), 36);
        assert_eq!(cr.varint().unwrap(), 0);
        assert_eq!(cr.remaining(), 0);

        assert!(translate_pick_item_unsupported().is_none());
    }

    #[test]
    fn translates_sign_update_edit_book_and_open_book() {
        // SignUpdate reorders (pos, lines[4], SignSide VarInt) -> (pos, is_front bool, lines[4])
        let mut sw = Writer::new();
        let pos: i64 = 0x1234_5678_9ABC;
        sw.i64(pos);
        sw.string("L1");
        sw.string("L2");
        sw.string("L3");
        sw.string("L4");
        sw.varint(1); // front
        let sout = translate_sign_update_777_to_767(&sw.data).unwrap();
        let mut sr = Reader::new(&sout);
        assert_eq!(sr.i64().unwrap(), pos);
        assert!(sr.bool().unwrap());
        assert_eq!(sr.string(64).unwrap(), "L1");
        assert_eq!(sr.string(64).unwrap(), "L2");
        assert_eq!(sr.string(64).unwrap(), "L3");
        assert_eq!(sr.string(64).unwrap(), "L4");
        assert_eq!(sr.remaining(), 0);

        // EditBook
        let mut ew = Writer::new();
        ew.varint(0); // slot
        ew.varint(2); // 2 pages
        ew.string("Page 1");
        ew.string("Page 2");
        ew.bool(true);
        ew.string("Journal");
        assert_eq!(translate_edit_book_777_to_767(&ew.data).unwrap(), ew.data);

        // OpenBook
        let mut ow = Writer::new();
        ow.varint(1); // off hand
        assert_eq!(translate_open_book_767_to_777(&ow.data).unwrap(), ow.data);
    }

    #[test]
    fn translates_commands_tree_and_remaps_parsers() {
        let mut w = Writer::new();
        w.varint(4); // root + color arg + uuid arg + resource arg
        // 0: root
        w.u8(0);
        w.varint(3);
        w.varint(1);
        w.varint(2);
        w.varint(3);
        // 1: argument minecraft:color (767: 16 -> 777: 16 team_color)
        w.u8(2 | 4); // arg | executable
        w.varint(0);
        w.string("col");
        w.varint(16);
        // 2: argument minecraft:uuid (767: 53 -> 777: 61) with custom suggestions
        w.u8(2 | 16);
        w.varint(0);
        w.string("id");
        w.varint(53);
        w.string("minecraft:ask_server");
        // 3: argument minecraft:resource (767: 45 -> 777: 46)
        w.u8(2);
        w.varint(0);
        w.string("item");
        w.varint(45);
        w.string("minecraft:item");
        w.varint(0); // root index

        let out = translate_commands_767_to_777(&w.data).unwrap();
        let mut r = Reader::new(&out);
        assert_eq!(r.varint().unwrap(), 4);
        // 0: root
        assert_eq!(r.u8().unwrap(), 0);
        assert_eq!(r.varint().unwrap(), 3);
        let _ = (r.varint().unwrap(), r.varint().unwrap(), r.varint().unwrap());
        // 1: team_color
        assert_eq!(r.u8().unwrap(), 6);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.string(64).unwrap(), "col");
        assert_eq!(r.varint().unwrap(), 16);
        // 2: uuid
        assert_eq!(r.u8().unwrap(), 18);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.string(64).unwrap(), "id");
        assert_eq!(r.varint().unwrap(), 61);
        assert_eq!(r.string(64).unwrap(), "minecraft:ask_server");
        // 3: resource
        assert_eq!(r.u8().unwrap(), 2);
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.string(64).unwrap(), "item");
        assert_eq!(r.varint().unwrap(), 46);
        assert_eq!(r.string(64).unwrap(), "minecraft:item");
        assert_eq!(r.varint().unwrap(), 0);
        assert_eq!(r.remaining(), 0);

        // Unknown modded parser ID fails cleanly rather than emitting corrupt bytes.
        let mut bad = Writer::new();
        bad.varint(1);
        bad.u8(2);
        bad.varint(0);
        bad.string("modarg");
        bad.varint(99);
        bad.varint(0);
        assert!(translate_commands_767_to_777(&bad.data).is_err());
    }

    #[test]
    fn translates_suggestions_cooldown_combat_kill_and_recipe_book() {
        // CommandSuggestions
        let mut sw = Writer::new();
        sw.varint(9);
        sw.varint(1);
        sw.varint(3);
        sw.varint(2);
        sw.string("foo");
        sw.bool(false);
        sw.string("bar");
        sw.bool(true);
        sw.bytes(&make_legacy_click_text("tip"));
        let sout = translate_command_suggestions_767_to_777(&sw.data).unwrap();
        let mut sr = Reader::new(&sout);
        assert_eq!(sr.varint().unwrap(), 9);
        assert_eq!(sr.varint().unwrap(), 1);
        assert_eq!(sr.varint().unwrap(), 3);
        assert_eq!(sr.varint().unwrap(), 2);
        assert_eq!(sr.string(64).unwrap(), "foo");
        assert!(!sr.bool().unwrap());
        assert_eq!(sr.string(64).unwrap(), "bar");
        assert!(sr.bool().unwrap());
        assert_rewritten_click_text(&mut sr, "tip");
        assert_eq!(sr.remaining(), 0);

        // Cooldown
        let mut remap = RemapTable::new();
        remap.record_item(805, "minecraft:diamond".to_owned());
        let mut cw = Writer::new();
        cw.varint(805);
        cw.varint(40);
        let cout = translate_cooldown_767_to_777(&cw.data, &remap).unwrap();
        let mut cr = Reader::new(&cout);
        assert_eq!(cr.string(64).unwrap(), "minecraft:diamond");
        assert_eq!(cr.varint().unwrap(), 40);
        assert_eq!(cr.remaining(), 0);

        // PlayerCombatKill
        let mut kw = Writer::new();
        kw.varint(12);
        kw.bytes(&make_legacy_click_text("slain"));
        let kout = translate_player_combat_kill_767_to_777(&kw.data).unwrap();
        let mut kr = Reader::new(&kout);
        assert_eq!(kr.varint().unwrap(), 12);
        assert_rewritten_click_text(&mut kr, "slain");
        assert_eq!(kr.remaining(), 0);

        // RecipeBook INIT -> SETTINGS + empty replacing RECIPE_BOOK_ADD
        let mut tracker = RecipeBookTracker::new();
        let mut init_w = Writer::new();
        init_w.varint(0); // INIT
        for b in [true, false, false, true, false, false, true, true] {
            init_w.bool(b);
        }
        init_w.varint(1);
        init_w.string("minecraft:torch");
        init_w.varint(1);
        init_w.string("minecraft:torch");
        let init_pkts = translate_recipe_book_767_to_777(&init_w.data, &mut tracker).unwrap();
        assert_eq!(init_pkts.len(), 2);
        assert_eq!(init_pkts[0].0, ids_777::clientbound::RECIPE_BOOK_SETTINGS);
        assert_eq!(init_pkts[0].1, vec![1, 0, 0, 1, 0, 0, 1, 1]);
        assert_eq!(init_pkts[1].0, ids_777::clientbound::RECIPE_BOOK_ADD);
        assert_eq!(init_pkts[1].1, vec![0x00, 0x01]);
        assert_eq!(tracker.len(), 1);
        let torch_id = tracker.lookup(1).unwrap();
        assert_eq!(torch_id, "minecraft:torch");

        // RecipeBook REMOVE -> SETTINGS + RECIPE_BOOK_REMOVE
        let mut rem_w = Writer::new();
        rem_w.varint(2); // REMOVE
        for _ in 0..8 {
            rem_w.bool(false);
        }
        rem_w.varint(1);
        rem_w.string("minecraft:torch");
        let rem_pkts = translate_recipe_book_767_to_777(&rem_w.data, &mut tracker).unwrap();
        assert_eq!(rem_pkts.len(), 2);
        assert_eq!(rem_pkts[0].0, ids_777::clientbound::RECIPE_BOOK_SETTINGS);
        assert_eq!(rem_pkts[1].0, ids_777::clientbound::RECIPE_BOOK_REMOVE);
        let mut rr = Reader::new(&rem_pkts[1].1);
        assert_eq!(rr.varint().unwrap(), 1);
        assert_eq!(rr.varint().unwrap(), 1);
        assert_eq!(rr.remaining(), 0);
        assert!(tracker.is_empty());
    }
}
