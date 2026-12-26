//! Vanilla `1.21.1 (767) -> 26.3 (777)` and modded block state, item, and entity ID
//! remapping table populated during Configuration (`neoforge:frozen_registry`) and
//! resolved through registered [`crate::api`] mappers.
//!
//! No hardcoded fallback/checkerboard placeholders live here:
//! - Vanilla 1.21.1 IDs are translated to their exact Sunrise 26.3 (`777`) IDs via
//!   [`crate::vanilla_map`].
//! - Modded IDs are resolved via namespace-specific mappers first, then registered
//!   fallback mappers, leaving the ID untouched if no mapper claims it.
//! - Block *registry* IDs (`minecraft:block` from `neoforge:frozen_registry`, roughly
//!   `0..~1,060` for vanilla and `1,061+` for modded) are kept strictly separate from
//!   block *state* IDs (`0..=26_683` for vanilla, `26_684+` for modded) so modded block
//!   registry IDs never collide with vanilla block state IDs.

use std::collections::{BTreeMap, HashMap};

use crate::api::BridgeRegistry;
pub use crate::vanilla_map::{
    VANILLA_1_21_1_MAX_BLOCK_STATE_ID, VANILLA_1_21_1_MAX_ENTITY_ID, VANILLA_1_21_1_MAX_ITEM_ID,
};
use crate::vanilla_map::{
    map_vanilla_block_state_767_to_777, map_vanilla_entity_767_to_777,
    map_vanilla_item_767_to_777,
};
use crate::vanilla_registries;

/// Highest vanilla `1.21.1` (`767`) `minecraft:block_entity_type` protocol ID (`44` entries: `0..=43`).
const VANILLA_1_21_1_MAX_BLOCK_ENTITY_TYPE_ID: i32 = 43;

/// The consecutive block states of one modded block.
#[derive(Debug, Clone)]
struct ModdedBlockStates {
    resource_id: String,
    count: u32,
}

/// Per-connection registry ID table populated from NeoForge `neoforge:frozen_registry` snapshots.
#[derive(Debug, Default, Clone)]
pub struct RemapTable {
    /// Block *registry* IDs (`minecraft:block`, e.g. `0..~1,060` vanilla, `1,061+` modded).
    /// Never queried with block *state* IDs.
    block_registry_ids: HashMap<u32, String>,
    /// First block *state* ID -> the modded block that has it and the states after it
    /// (`> VANILLA_1_21_1_MAX_BLOCK_STATE_ID`).
    block_state_ids: BTreeMap<u32, ModdedBlockStates>,
    /// Shifted vanilla `767` block state ID -> default vanilla `767` block state ID.
    shifted_vanilla_block_states: HashMap<u32, u32>,
    item_ids: HashMap<i32, String>,
    entity_ids: HashMap<i32, String>,
    fluid_ids: HashMap<i32, String>,
    mob_effect_ids: HashMap<i32, String>,
    attribute_ids: HashMap<i32, String>,
    menu_ids: HashMap<i32, String>,
    particle_ids: HashMap<i32, String>,
    sound_ids: HashMap<i32, String>,
    block_entity_type_ids: HashMap<i32, String>,
    potion_ids: HashMap<i32, String>,
}

impl RemapTable {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a `minecraft:block` registry numeric ID -> `"namespace:path"` mapping from
    /// `neoforge:frozen_registry`. Stored separately from block state IDs.
    pub fn record_block_registry(&mut self, registry_id: u32, resource_id: String) {
        self.block_registry_ids.insert(registry_id, resource_id);
    }

    /// Look up a recorded `minecraft:block` registry ID -> `"namespace:path"` entry.
    #[allow(dead_code)]
    pub fn block_registry_name(&self, registry_id: u32) -> Option<&str> {
        self.block_registry_ids.get(&registry_id).map(String::as_str)
    }

    /// Record an explicit block *state* numeric ID -> `"namespace:path"` mapping.
    #[allow(dead_code)]
    pub fn record_block_state(&mut self, state_id: u32, resource_id: String) {
        let count = 1;
        self.block_state_ids
            .insert(state_id, ModdedBlockStates { resource_id, count });
    }

    /// Record an item numeric ID -> `"namespace:path"` mapping.
    pub fn record_item(&mut self, numeric_id: i32, resource_id: String) {
        self.item_ids.insert(numeric_id, resource_id);
    }

    /// Record an entity type numeric ID -> `"namespace:path"` mapping.
    pub fn record_entity(&mut self, numeric_id: i32, resource_id: String) {
        self.entity_ids.insert(numeric_id, resource_id);
    }

    /// Record a fluid numeric ID -> `"namespace:path"` mapping.
    pub fn record_fluid(&mut self, numeric_id: i32, resource_id: String) {
        self.fluid_ids.insert(numeric_id, resource_id);
    }

    /// Record a mob effect numeric ID -> `"namespace:path"` mapping.
    pub fn record_mob_effect(&mut self, numeric_id: i32, resource_id: String) {
        self.mob_effect_ids.insert(numeric_id, resource_id);
    }

    /// Record an attribute numeric ID -> `"namespace:path"` mapping.
    pub fn record_attribute(&mut self, numeric_id: i32, resource_id: String) {
        self.attribute_ids.insert(numeric_id, resource_id);
    }

    /// Record a menu type numeric ID -> `"namespace:path"` mapping.
    pub fn record_menu(&mut self, numeric_id: i32, resource_id: String) {
        self.menu_ids.insert(numeric_id, resource_id);
    }

    /// Record a particle type numeric ID -> `"namespace:path"` mapping.
    pub fn record_particle(&mut self, numeric_id: i32, resource_id: String) {
        self.particle_ids.insert(numeric_id, resource_id);
    }

    /// Record a sound event numeric ID -> `"namespace:path"` mapping.
    pub fn record_sound(&mut self, numeric_id: i32, resource_id: String) {
        self.sound_ids.insert(numeric_id, resource_id);
    }

    /// Record a block entity type numeric ID -> `"namespace:path"` mapping.
    pub fn record_block_entity_type(&mut self, numeric_id: i32, resource_id: String) {
        self.block_entity_type_ids.insert(numeric_id, resource_id);
    }

    /// Record a potion numeric ID -> `"namespace:path"` mapping.
    pub fn record_potion(&mut self, numeric_id: i32, resource_id: String) {
        self.potion_ids.insert(numeric_id, resource_id);
    }

    /// Rebuild `shifted_vanilla_block_states` and modded `block_state_ids` from the recorded
    /// `minecraft:block` registry snapshot (`block_registry_ids`), sorted by numeric ID.
    ///
    /// - Preserves any manually recorded `block_state_ids` when `block_registry_ids` is empty.
    /// - Tracks shifted vanilla block state ranges in `shifted_vanilla_block_states` without
    ///   colliding modded blocks into vanilla `0..=VANILLA_1_21_1_MAX_BLOCK_STATE_ID`.
    /// - Places modded blocks strictly above `VANILLA_1_21_1_MAX_BLOCK_STATE_ID` (advancing by
    ///   the count from [`crate::api::register_block_state_counter`], or by `1` without one, since
    ///   exact modded state counts are not carried in `neoforge:frozen_registry`).
    pub fn rebuild_block_states_from_registry(&mut self, registry: &BridgeRegistry) {
        if self.block_registry_ids.is_empty() {
            return;
        }
        self.block_state_ids.clear();
        self.shifted_vanilla_block_states.clear();

        let mut entries: Vec<(u32, String)> = self
            .block_registry_ids
            .iter()
            .map(|(&id, name)| (id, name.clone()))
            .collect();
        entries.sort_unstable_by_key(|(id, _)| *id);

        let mut cursor = 0u32;
        let mut next_modded = VANILLA_1_21_1_MAX_BLOCK_STATE_ID + 1;
        for (_, name) in entries {
            if is_vanilla_id(&name) {
                if let Some((default_start, state_count)) =
                    vanilla_registries::vanilla_block_state_info_767(&name)
                {
                    if cursor != default_start {
                        for offset in 0..state_count {
                            self.shifted_vanilla_block_states
                                .insert(cursor.saturating_add(offset), default_start + offset);
                        }
                    }
                    cursor = cursor.saturating_add(state_count);
                } else {
                    cursor = cursor.saturating_add(1);
                }
            } else {
                let count = registry.count_block_states(&name).unwrap_or(1).max(1);
                let modded_state = cursor.max(next_modded);
                next_modded = modded_state.saturating_add(count);
                cursor = cursor.saturating_add(count);
                self.block_state_ids.insert(
                    modded_state,
                    ModdedBlockStates {
                        resource_id: name,
                        count,
                    },
                );
            }
        }
    }

    /// The modded block that a block state belongs to.
    fn modded_block_of_state(&self, state_id: u32) -> Option<&str> {
        let (first, block) = self.block_state_ids.range(..=state_id).next_back()?;
        (state_id - first < block.count).then_some(block.resource_id.as_str())
    }

    /// Resolve a NeoForge 767 block state ID to a Sunrise 777 block state ID.
    ///
    /// - Shifted vanilla states recorded by [`Self::rebuild_block_states_from_registry`] map
    ///   through their canonical `767` state ID first.
    /// - Vanilla 1.21.1 block states (`<= VANILLA_1_21_1_MAX_BLOCK_STATE_ID`) always
    ///   translate through the vanilla `767 -> 777` table and never collide with
    ///   modded `minecraft:block` registry IDs.
    /// - Modded block states (`> VANILLA_1_21_1_MAX_BLOCK_STATE_ID`) check explicit
    ///   `block_state_ids` first, then route to `"{ns}:block_state_{state_id}"` when
    ///   `block_registry_ids` contains a single modded namespace, and finally fall back
    ///   to `"unknown:block_state_{state_id}"`.
    pub fn remap_block_state(&self, state_id: u32, registry: &BridgeRegistry) -> u32 {
        if let Some(&default_767) = self.shifted_vanilla_block_states.get(&state_id) {
            return map_vanilla_block_state_767_to_777(default_767).unwrap_or(default_767);
        }
        if state_id <= VANILLA_1_21_1_MAX_BLOCK_STATE_ID {
            return map_vanilla_block_state_767_to_777(state_id).unwrap_or(state_id);
        }
        if let Some(res_id) = self.modded_block_of_state(state_id) {
            if !is_vanilla_id(res_id) {
                if let Some(mapped) = registry.map_block(res_id) {
                    return mapped;
                }
            }
            return state_id;
        }
        if let Some(ns) = self.single_modded_block_namespace() {
            let namespaced = format!("{ns}:block_state_{state_id}");
            if let Some(mapped) = registry.map_block(&namespaced) {
                return mapped;
            }
        }
        let synthetic = format!("unknown:block_state_{state_id}");
        if let Some(mapped) = registry.map_block(&synthetic) {
            return mapped;
        }
        state_id
    }

    /// Resolve a NeoForge 767 `minecraft:block` registry ID to a Sunrise 777 block registry ID.
    pub fn remap_block_registry(&self, block_id: u32, registry: &BridgeRegistry) -> u32 {
        if let Some(res_id) = self.block_registry_ids.get(&block_id) {
            if !is_vanilla_id(res_id) {
                return registry.map_block(res_id).unwrap_or(block_id);
            }
            return vanilla_registries::vanilla_block_name_to_777(res_id).unwrap_or_else(|| {
                vanilla_registries::map_vanilla_block_767_to_777(block_id).unwrap_or(block_id)
            });
        }
        vanilla_registries::map_vanilla_block_767_to_777(block_id).unwrap_or(block_id)
    }

    /// Resolve a NeoForge 767 item ID to a Sunrise 777 item ID.
    pub fn remap_item(&self, item_id: i32, registry: &BridgeRegistry) -> i32 {
        if let Some(res_id) = self.item_ids.get(&item_id) {
            if !is_vanilla_id(res_id) {
                if let Some(mapped) = registry.map_item(res_id) {
                    return mapped;
                }
                return item_id;
            }
            return vanilla_registries::vanilla_item_name_to_777(res_id)
                .or_else(|| map_vanilla_item_767_to_777(item_id))
                .unwrap_or(item_id);
        }
        if (0..=VANILLA_1_21_1_MAX_ITEM_ID).contains(&item_id) {
            return map_vanilla_item_767_to_777(item_id).unwrap_or(item_id);
        }
        if item_id > VANILLA_1_21_1_MAX_ITEM_ID {
            let synthetic = format!("unknown:item_{item_id}");
            if let Some(mapped) = registry.map_item(&synthetic) {
                return mapped;
            }
        }
        item_id
    }

    /// Resolve the resource name of a NeoForge 767 item ID, preferring the frozen registry.
    pub fn item_resource_name(&self, item_id: i32) -> Option<String> {
        if let Some(name) = self.item_ids.get(&item_id) {
            return Some(name.clone());
        }
        vanilla_registries::vanilla_item_767_name(item_id).map(str::to_owned)
    }

    /// Resolve a Sunrise 777 item ID back to its NeoForge 767 item ID, accounting for shifted
    /// vanilla IDs when `item_ids` is populated.
    #[allow(dead_code)]
    pub fn remap_item_777_to_767(&self, item_777: i32) -> i32 {
        let Some(default_767) = vanilla_registries::map_vanilla_item_777_to_767(item_777) else {
            return item_777;
        };
        if !self.item_ids.is_empty() {
            if let Some(expected_name) = vanilla_registries::vanilla_item_767_name(default_767) {
                if self
                    .item_ids
                    .get(&default_767)
                    .is_some_and(|res_id| same_vanilla_name(res_id, expected_name))
                {
                    return default_767;
                }
                for (&id_767, res_id) in &self.item_ids {
                    if same_vanilla_name(res_id, expected_name) {
                        return id_767;
                    }
                }
            }
        }
        default_767
    }

    /// Resolve a NeoForge 767 entity type ID to a Sunrise 777 entity type ID.
    pub fn remap_entity(&self, entity_type_id: i32, registry: &BridgeRegistry) -> i32 {
        if let Some(res_id) = self.entity_ids.get(&entity_type_id) {
            if !is_vanilla_id(res_id) {
                if let Some(mapped) = registry.map_entity(res_id) {
                    return mapped;
                }
                return entity_type_id;
            }
            return vanilla_registries::vanilla_entity_name_to_777(res_id)
                .or_else(|| map_vanilla_entity_767_to_777(entity_type_id))
                .unwrap_or(entity_type_id);
        }
        if (0..=VANILLA_1_21_1_MAX_ENTITY_ID).contains(&entity_type_id) {
            return map_vanilla_entity_767_to_777(entity_type_id).unwrap_or(entity_type_id);
        }
        if entity_type_id > VANILLA_1_21_1_MAX_ENTITY_ID {
            let synthetic = format!("unknown:entity_{entity_type_id}");
            if let Some(mapped) = registry.map_entity(&synthetic) {
                return mapped;
            }
        }
        entity_type_id
    }

    /// Resolve a NeoForge 767 fluid ID to a Sunrise 777 fluid ID.
    pub fn remap_fluid(&self, fluid_id: i32) -> i32 {
        remap_vanilla_registry_entry(
            &self.fluid_ids,
            fluid_id,
            vanilla_registries::vanilla_fluid_name_to_777,
            vanilla_registries::map_vanilla_fluid_767_to_777,
        )
    }

    /// Resolve a NeoForge 767 mob effect ID to a Sunrise 777 mob effect ID.
    pub fn remap_mob_effect(&self, effect_id: i32) -> i32 {
        remap_vanilla_registry_entry(
            &self.mob_effect_ids,
            effect_id,
            vanilla_registries::vanilla_mob_effect_name_to_777,
            vanilla_registries::map_vanilla_mob_effect_767_to_777,
        )
    }

    /// Resolve a Sunrise 777 mob effect ID back to its NeoForge 767 mob effect ID, accounting
    /// for shifted vanilla IDs when `mob_effect_ids` is populated.
    pub fn remap_mob_effect_777_to_767(&self, effect_777: i32) -> i32 {
        let Some(default_767) = vanilla_registries::map_vanilla_mob_effect_777_to_767(effect_777)
        else {
            return effect_777;
        };
        if !self.mob_effect_ids.is_empty() {
            if let Some(res_id) = self.mob_effect_ids.get(&default_767) {
                if is_vanilla_id(res_id)
                    && vanilla_registries::vanilla_mob_effect_name_to_777(res_id)
                        == Some(effect_777)
                {
                    return default_767;
                }
            }
            for (&id_767, res_id) in &self.mob_effect_ids {
                if is_vanilla_id(res_id)
                    && vanilla_registries::vanilla_mob_effect_name_to_777(res_id)
                        == Some(effect_777)
                {
                    return id_767;
                }
            }
        }
        default_767
    }

    /// Resolve a NeoForge 767 attribute ID to a Sunrise 777 attribute ID.
    pub fn remap_attribute(&self, attr_id: i32) -> i32 {
        remap_vanilla_registry_entry(
            &self.attribute_ids,
            attr_id,
            vanilla_registries::vanilla_attribute_name_to_777,
            vanilla_registries::map_vanilla_attribute_767_to_777,
        )
    }

    /// Resolve a NeoForge 767 menu type ID to a Sunrise 777 menu type ID.
    pub fn remap_menu(&self, menu_id: i32) -> i32 {
        remap_vanilla_registry_entry(
            &self.menu_ids,
            menu_id,
            vanilla_registries::vanilla_menu_name_to_777,
            vanilla_registries::map_vanilla_menu_767_to_777,
        )
    }

    /// Resolve a NeoForge 767 particle type ID to a Sunrise 777 particle type ID.
    #[allow(dead_code)]
    pub fn remap_particle(&self, particle_id: i32) -> i32 {
        remap_vanilla_registry_entry(
            &self.particle_ids,
            particle_id,
            vanilla_registries::vanilla_particle_name_to_777,
            vanilla_registries::map_vanilla_particle_767_to_777,
        )
    }

    /// Resolve a NeoForge 767 sound event ID to a Sunrise 777 sound event ID.
    ///
    /// Returns `None` for modded sounds or vanilla sounds removed in `26.3` so callers can emit
    /// an inline `SoundHolder(0, name, None)` using [`Self::sound_resource_name`].
    pub fn remap_sound(&self, sound_id: i32) -> Option<i32> {
        if let Some(res_id) = self.sound_ids.get(&sound_id) {
            if !is_vanilla_id(res_id) {
                return None;
            }
            return vanilla_registries::vanilla_sound_name_to_777(res_id);
        }
        vanilla_registries::map_vanilla_sound_767_to_777(sound_id)
    }

    /// Resolve the resource name of a NeoForge 767 sound event ID, preferring the frozen registry.
    pub fn sound_resource_name(&self, sound_id: i32) -> Option<String> {
        if let Some(name) = self.sound_ids.get(&sound_id) {
            return Some(name.clone());
        }
        vanilla_registries::vanilla_sound_name_767(sound_id).map(str::to_owned)
    }

    /// Resolve a NeoForge 767 block entity type ID to a Sunrise 777 block entity type ID.
    ///
    /// Returns `None` for removed `minecraft:bed` and for unmapped modded block entity types
    /// (passing raw modded IDs through would collide with `777` vanilla IDs `44..=48` or
    /// reference unregistered entries).
    pub fn remap_block_entity_type(&self, be_type_id: i32) -> Option<i32> {
        if let Some(res_id) = self.block_entity_type_ids.get(&be_type_id) {
            if !is_vanilla_id(res_id) {
                return None;
            }
            return vanilla_registries::vanilla_block_entity_type_name_to_777(res_id);
        }
        if (0..=VANILLA_1_21_1_MAX_BLOCK_ENTITY_TYPE_ID).contains(&be_type_id) {
            return vanilla_registries::map_vanilla_block_entity_type_767_to_777(be_type_id);
        }
        None
    }

    /// Resolve a NeoForge 767 potion ID to a Sunrise 777 potion ID.
    #[allow(dead_code)]
    pub fn remap_potion(&self, potion_id: i32) -> i32 {
        remap_vanilla_registry_entry(
            &self.potion_ids,
            potion_id,
            vanilla_registries::vanilla_potion_name_to_777,
            vanilla_registries::map_vanilla_potion_767_to_777,
        )
    }

    fn single_modded_block_namespace(&self) -> Option<&str> {
        let mut sole: Option<&str> = None;
        for res_id in self.block_registry_ids.values() {
            if is_vanilla_id(res_id) {
                continue;
            }
            let ns = res_id.split(':').next()?;
            match sole {
                None => sole = Some(ns),
                Some(existing) if existing == ns => {}
                Some(_) => return None,
            }
        }
        sole
    }
}

fn remap_vanilla_registry_entry(
    table: &HashMap<i32, String>,
    id: i32,
    by_name: fn(&str) -> Option<i32>,
    by_id: fn(i32) -> Option<i32>,
) -> i32 {
    if let Some(res_id) = table.get(&id) {
        if !is_vanilla_id(res_id) {
            return id;
        }
        return by_name(res_id).or_else(|| by_id(id)).unwrap_or(id);
    }
    by_id(id).unwrap_or(id)
}

#[allow(dead_code)]
fn same_vanilla_name(candidate: &str, expected_with_prefix: &str) -> bool {
    if !is_vanilla_id(candidate) {
        return false;
    }
    let cand_path = candidate.strip_prefix("minecraft:").unwrap_or(candidate);
    let exp_path = expected_with_prefix
        .strip_prefix("minecraft:")
        .unwrap_or(expected_with_prefix);
    cand_path == exp_path
}

fn is_vanilla_id(res_id: &str) -> bool {
    res_id.starts_with("minecraft:") || !res_id.contains(':')
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn remaps_vanilla_767_to_777_and_modded_ids_with_namespace_precedence() {
        let mut table = RemapTable::new();
        table.record_block_registry(1, "minecraft:stone".into());
        table.record_block_state(30_000, "create:cogwheel".into());
        table.record_block_state(30_001, "mekanism:steel_casing".into());
        table.record_item(557, "minecraft:magenta_concrete".into());
        table.record_item(2_000, "create:wrench".into());
        table.record_entity(3, "minecraft:armor_stand".into());
        table.record_entity(200, "create:super_glue".into());

        let mut reg = BridgeRegistry::new();
        reg.register_block_mapper("create".into(), Arc::new(|_| Some(500)));
        reg.register_fallback_block_mapper(Arc::new(|_| Some(17_013)));
        reg.register_item_mapper("create".into(), Arc::new(|_| Some(321)));
        reg.register_fallback_entity_mapper(Arc::new(|_| Some(5)));

        // Vanilla 767 -> 777 block states
        assert_eq!(table.remap_block_state(1, &reg), 1); // minecraft:stone
        assert_eq!(table.remap_block_state(131, &reg), 140); // minecraft:oak_log
        assert_eq!(table.remap_block_state(2_075, &reg), 3_813); // minecraft:dandelion
        assert_eq!(table.remap_block_state(7_514, &reg), 11_318); // minecraft:ender_chest
        assert_eq!(table.remap_block_state(12_730, &reg), 17_013); // minecraft:magenta_concrete

        // Modded block states (> VANILLA_1_21_1_MAX_BLOCK_STATE_ID)
        assert_eq!(table.remap_block_state(30_000, &reg), 500);
        assert_eq!(table.remap_block_state(30_001, &reg), 17_013);
        assert_eq!(table.remap_block_state(40_000, &reg), 17_013);

        // Vanilla + modded items
        assert_eq!(table.remap_item(557, &reg), 691); // minecraft:magenta_concrete
        assert_eq!(table.remap_item(805, &reg), 1_012); // minecraft:diamond (unrecorded vanilla)
        assert_eq!(table.remap_item(2_000, &reg), 321);

        // Vanilla + modded entities
        assert_eq!(table.remap_entity(3, &reg), 5); // minecraft:armor_stand
        assert_eq!(table.remap_entity(124, &reg), 154); // minecraft:zombie (unrecorded vanilla)
        assert_eq!(table.remap_entity(200, &reg), 5);
    }

    #[test]
    fn remaps_shifted_vanilla_items_and_entities_by_name_first() {
        let mut table = RemapTable::new();
        // Put minecraft:diamond (normally 805) at shifted ID 557 (normally magenta_concrete).
        table.record_item(557, "minecraft:diamond".into());
        // Put minecraft:chain (renamed to iron_chain in 777) at shifted ID 900.
        table.record_item(900, "minecraft:chain".into());
        // Put minecraft:zombie (normally 124) at shifted ID 3 (normally armor_stand).
        table.record_entity(3, "minecraft:zombie".into());
        // Put minecraft:boat (renamed to oak_boat in 777) at shifted ID 50.
        table.record_entity(50, "minecraft:boat".into());

        let reg = BridgeRegistry::new();
        assert_eq!(table.remap_item(557, &reg), 1_012);
        assert_eq!(table.remap_item(900, &reg), 473);
        assert_eq!(table.remap_entity(3, &reg), 154);
        assert_eq!(table.remap_entity(50, &reg), 90);

        // Reverse lookup finds shifted vanilla IDs and preserves resource names.
        assert_eq!(
            table.item_resource_name(557).as_deref(),
            Some("minecraft:diamond")
        );
        assert_eq!(
            table.item_resource_name(805).as_deref(),
            Some("minecraft:diamond")
        );
        assert_eq!(table.remap_item_777_to_767(1_012), 557);
        assert_eq!(table.remap_item_777_to_767(473), 900);
        // Unrecorded vanilla item falls back to canonical 777 -> 767 ID.
        assert_eq!(table.remap_item_777_to_767(691), 557);
    }

    #[test]
    fn rebuild_block_states_handles_shifted_vanilla_modded_and_single_namespace_routing() {
        let mut table = RemapTable::new();
        // Order swaps dandelion into cursor 0 and stone into cursor 1, then adds two modded blocks.
        table.record_block_registry(0, "minecraft:dandelion".into()); // default state 2075 (count 1)
        table.record_block_registry(1, "minecraft:stone".into()); // default state 1 (count 1)
        table.record_block_registry(1_060, "create:cogwheel".into());
        table.record_block_registry(1_061, "create:shaft".into());
        table.rebuild_block_states_from_registry(&BridgeRegistry::new());

        let mut reg = BridgeRegistry::new();
        reg.register_block_mapper(
            "create".into(),
            Arc::new(|id| match id {
                "create:cogwheel" => Some(500),
                "create:shaft" => Some(501),
                other if other.starts_with("create:block_state_") => Some(777),
                _ => None,
            }),
        );
        reg.register_fallback_block_mapper(Arc::new(|_| Some(17_013)));

        // Shifted vanilla dandelion at cursor 0 maps to 777 dandelion state 3813.
        assert_eq!(table.remap_block_state(0, &reg), 3_813);
        // Stone at cursor 1 remains mapped to 777 stone state 1.
        assert_eq!(table.remap_block_state(1, &reg), 1);
        // Vanilla state 2075 is untouched by modded entries (no collision in 0..=26683).
        assert_eq!(table.remap_block_state(2_075, &reg), 3_813);
        // Modded blocks start strictly above VANILLA_1_21_1_MAX_BLOCK_STATE_ID.
        assert_eq!(
            table.remap_block_state(VANILLA_1_21_1_MAX_BLOCK_STATE_ID + 1, &reg),
            500
        );
        assert_eq!(
            table.remap_block_state(VANILLA_1_21_1_MAX_BLOCK_STATE_ID + 2, &reg),
            501
        );
        // Unmapped overflow state routes to the sole modded namespace ("create").
        assert_eq!(table.remap_block_state(30_000, &reg), 777);

        // Adding a second modded namespace disables single-namespace routing.
        table.record_block_registry(1_062, "mekanism:steel_casing".into());
        assert_eq!(table.remap_block_state(30_000, &reg), 17_013);
    }

    #[test]
    fn counted_block_states_keep_the_names_of_later_blocks_right() {
        let mut reg = BridgeRegistry::new();
        reg.register_block_state_counter(
            "create".into(),
            Arc::new(|id| match id {
                "create:shaft" => Some(6),
                "create:cogwheel" => Some(0), // no block has none, so it is taken as 1
                _ => None,
            }),
        );
        reg.register_block_mapper(
            "create".into(),
            Arc::new(|id| match id {
                "create:shaft" => Some(500),
                "create:cogwheel" => Some(501),
                "create:andesite_casing" => Some(502),
                _ => None,
            }),
        );
        reg.register_fallback_block_mapper(Arc::new(|_| Some(17_013)));

        let mut table = RemapTable::new();
        table.record_block_registry(1_060, "create:shaft".into());
        table.record_block_registry(1_061, "create:cogwheel".into());
        table.record_block_registry(1_062, "create:andesite_casing".into()); // not counted
        table.record_block_registry(1_063, "mekanism:steel_casing".into());
        table.rebuild_block_states_from_registry(&reg);

        let first = VANILLA_1_21_1_MAX_BLOCK_STATE_ID + 1;
        let mapped: Vec<u32> = (first..first + 10)
            .map(|state| table.remap_block_state(state, &reg))
            .collect();
        assert_eq!(
            mapped,
            [500, 500, 500, 500, 500, 500, 501, 502, 17_013, 17_013]
        );
    }

    #[test]
    fn counted_modded_states_shift_the_vanilla_blocks_after_them() {
        let mut reg = BridgeRegistry::new();
        reg.register_block_state_counter("create".into(), Arc::new(|_| Some(6)));

        let mut table = RemapTable::new();
        table.record_block_registry(0, "create:shaft".into());
        table.record_block_registry(1, "minecraft:dandelion".into()); // 767 state 2075 (count 1)
        table.rebuild_block_states_from_registry(&reg);

        assert_eq!(table.remap_block_state(6, &reg), 3_813);
    }

    #[test]
    fn remaps_secondary_registries_and_removed_entries() {
        let mut table = RemapTable::new();
        table.record_fluid(10, "minecraft:water".into());
        table.record_fluid(11, "create:chocolate".into());
        table.record_mob_effect(40, "minecraft:poison".into());
        table.record_attribute(50, "minecraft:generic.max_health".into());
        table.record_menu(60, "minecraft:furnace".into());
        table.record_particle(70, "minecraft:flame".into());
        table.record_sound(80, "minecraft:ambient.cave".into());
        table.record_sound(81, "minecraft:entity.wolf.howl".into());
        table.record_sound(82, "create:steam".into());
        table.record_block_entity_type(90, "minecraft:chest".into());
        table.record_block_entity_type(91, "minecraft:bed".into());
        table.record_block_entity_type(92, "create:gearbox".into());
        table.record_potion(100, "minecraft:healing".into());

        assert_eq!(table.remap_fluid(10), 2);
        assert_eq!(table.remap_fluid(11), 11);
        assert_eq!(table.remap_fluid(4), 4);

        assert_eq!(table.remap_mob_effect(40), 18);
        assert_eq!(table.remap_mob_effect_777_to_767(18), 40);
        assert_eq!(table.remap_mob_effect_777_to_767(0), 0);

        assert_eq!(table.remap_attribute(50), 23);
        assert_eq!(table.remap_attribute(0), 1); // generic.armor
        assert_eq!(table.remap_attribute(6), 8); // player.block_interaction_range

        assert_eq!(table.remap_menu(60), 14);
        assert_eq!(table.remap_particle(70), 39); // flame

        assert_eq!(table.remap_sound(80), Some(7)); // ambient.cave
        assert_eq!(table.remap_sound(81), None); // removed wolf.howl
        assert_eq!(table.remap_sound(82), None); // modded sound -> inline
        assert_eq!(table.remap_sound(1_555), None); // unrecorded removed wolf.howl
        assert_eq!(
            table.sound_resource_name(82).as_deref(),
            Some("create:steam")
        );
        assert_eq!(
            table.sound_resource_name(7).as_deref(),
            Some("minecraft:ambient.cave")
        );

        assert_eq!(table.remap_block_entity_type(90), Some(1));
        assert_eq!(table.remap_block_entity_type(91), None); // shifted bed
        assert_eq!(table.remap_block_entity_type(92), None); // unmapped modded dropped
        assert_eq!(table.remap_block_entity_type(44), None); // unrecorded modded must not collide with 777 vault=44
        assert_eq!(table.remap_block_entity_type(24), None); // unrecorded bed
        assert_eq!(table.remap_block_entity_type(39), Some(40)); // brushable_block

        assert_eq!(table.remap_potion(100), 24);
    }

    #[test]
    fn modded_block_registry_ids_do_not_collide_with_vanilla_block_state_ids() {
        let mut table = RemapTable::new();
        // Simulate `neoforge:frozen_registry` for `minecraft:block` where modded blocks
        // occupy numeric registry IDs right in the middle of vanilla block state IDs.
        table.record_block_registry(1_061, "farmersdelight:stove".into());
        table.record_block_registry(2_075, "farmersdelight:cooking_pot".into());
        table.record_block_registry(4_000, "create:mechanical_press".into());

        let mut reg = BridgeRegistry::new();
        reg.register_fallback_block_mapper(Arc::new(|_| Some(17_013)));

        // Block registry metadata is still accessible separately.
        assert_eq!(table.block_registry_name(2_075), Some("farmersdelight:cooking_pot"));

        // Vanilla block state IDs 1_061, 2_075 (dandelion), and 4_000 must translate as
        // vanilla 767 -> 777 block states, NEVER overwritten by the fallback placeholder.
        assert_ne!(table.remap_block_state(1_061, &reg), 17_013);
        assert_eq!(table.remap_block_state(2_075, &reg), 3_813);
        assert_ne!(table.remap_block_state(4_000, &reg), 17_013);

        // An actual modded block state ID (> 26_683) still hits the fallback placeholder.
        assert_eq!(
            table.remap_block_state(VANILLA_1_21_1_MAX_BLOCK_STATE_ID + 1, &reg),
            17_013
        );
    }

    #[test]
    fn leaves_unclaimed_modded_ids_untouched_without_fallback() {
        let mut table = RemapTable::new();
        table.record_block_state(30_000, "create:cogwheel".into());
        let reg = BridgeRegistry::new();
        assert_eq!(table.remap_block_state(30_000, &reg), 30_000);
    }
}
