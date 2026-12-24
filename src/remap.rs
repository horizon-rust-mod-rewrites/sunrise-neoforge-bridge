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

use std::collections::HashMap;

use crate::api::BridgeRegistry;
pub use crate::vanilla_map::{
    VANILLA_1_21_1_MAX_BLOCK_STATE_ID, VANILLA_1_21_1_MAX_ENTITY_ID, VANILLA_1_21_1_MAX_ITEM_ID,
};
use crate::vanilla_map::{
    map_vanilla_block_state_767_to_777, map_vanilla_entity_767_to_777,
    map_vanilla_item_767_to_777,
};

/// Per-connection registry ID table populated from NeoForge `neoforge:frozen_registry` snapshots.
#[derive(Debug, Default, Clone)]
pub struct RemapTable {
    /// Block *registry* IDs (`minecraft:block`, e.g. `0..~1,060` vanilla, `1,061+` modded).
    /// Never queried with block *state* IDs.
    block_registry_ids: HashMap<u32, String>,
    /// Explicit block *state* ID -> `"namespace:path"` mappings for modded block states
    /// (`> VANILLA_1_21_1_MAX_BLOCK_STATE_ID`).
    block_state_ids: HashMap<u32, String>,
    item_ids: HashMap<i32, String>,
    entity_ids: HashMap<i32, String>,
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
        self.block_state_ids.insert(state_id, resource_id);
    }

    /// Record an item numeric ID -> `"namespace:path"` mapping.
    pub fn record_item(&mut self, numeric_id: i32, resource_id: String) {
        self.item_ids.insert(numeric_id, resource_id);
    }

    /// Record an entity type numeric ID -> `"namespace:path"` mapping.
    pub fn record_entity(&mut self, numeric_id: i32, resource_id: String) {
        self.entity_ids.insert(numeric_id, resource_id);
    }

    /// Resolve a NeoForge 767 block state ID to a Sunrise 777 block state ID.
    ///
    /// - Vanilla 1.21.1 block states (`<= VANILLA_1_21_1_MAX_BLOCK_STATE_ID`) always
    ///   translate through the vanilla `767 -> 777` table and never collide with
    ///   modded `minecraft:block` registry IDs.
    /// - Modded block states (`> VANILLA_1_21_1_MAX_BLOCK_STATE_ID`) check explicit
    ///   `block_state_ids` first, then fall back to `"unknown:block_state_{state_id}"`.
    pub fn remap_block_state(&self, state_id: u32, registry: &BridgeRegistry) -> u32 {
        if state_id <= VANILLA_1_21_1_MAX_BLOCK_STATE_ID {
            return map_vanilla_block_state_767_to_777(state_id).unwrap_or(state_id);
        }
        if let Some(res_id) = self.block_state_ids.get(&state_id) {
            if !is_vanilla_id(res_id) {
                if let Some(mapped) = registry.map_block(res_id) {
                    return mapped;
                }
            }
            return state_id;
        }
        let synthetic = format!("unknown:block_state_{state_id}");
        if let Some(mapped) = registry.map_block(&synthetic) {
            return mapped;
        }
        state_id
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
            return map_vanilla_item_767_to_777(item_id).unwrap_or(item_id);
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

    /// Resolve a NeoForge 767 entity type ID to a Sunrise 777 entity type ID.
    pub fn remap_entity(&self, entity_type_id: i32, registry: &BridgeRegistry) -> i32 {
        if let Some(res_id) = self.entity_ids.get(&entity_type_id) {
            if !is_vanilla_id(res_id) {
                if let Some(mapped) = registry.map_entity(res_id) {
                    return mapped;
                }
                return entity_type_id;
            }
            return map_vanilla_entity_767_to_777(entity_type_id).unwrap_or(entity_type_id);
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
