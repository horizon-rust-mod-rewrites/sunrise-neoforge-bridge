//! Modded block state, item, and entity ID lookup table populated during Configuration
//! (`neoforge:registry`) and resolved through registered [`crate::api`] mappers.
//!
//! No hardcoded fallback/checkerboard placeholders live here: when a modded ID is
//! encountered, the table looks up its `"namespace:path"` resource location and queries
//! namespace-specific mappers first, then registered fallback mappers, leaving the ID
//! untouched if no mapper claims it.

use std::collections::HashMap;

use crate::api::BridgeRegistry;

/// Approximate upper bound of vanilla 1.21.1 block state IDs (`0..=26_684`).
pub const VANILLA_1_21_1_MAX_BLOCK_STATE_ID: u32 = 26_684;
/// Approximate upper bound of vanilla 1.21.1 item IDs (`0..=1_375`).
pub const VANILLA_1_21_1_MAX_ITEM_ID: i32 = 1_375;
/// Approximate upper bound of vanilla 1.21.1 entity type IDs (`0..=147`).
pub const VANILLA_1_21_1_MAX_ENTITY_ID: i32 = 147;

/// Per-connection registry ID table populated from NeoForge `neoforge:registry` snapshots.
#[derive(Debug, Default, Clone)]
pub struct RemapTable {
    block_ids: HashMap<u32, String>,
    item_ids: HashMap<i32, String>,
    entity_ids: HashMap<i32, String>,
}

impl RemapTable {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a block or block-state numeric ID -> `"namespace:path"` mapping.
    pub fn record_block(&mut self, numeric_id: u32, resource_id: String) {
        self.block_ids.insert(numeric_id, resource_id);
    }

    /// Record an item numeric ID -> `"namespace:path"` mapping.
    pub fn record_item(&mut self, numeric_id: i32, resource_id: String) {
        self.item_ids.insert(numeric_id, resource_id);
    }

    /// Record an entity type numeric ID -> `"namespace:path"` mapping.
    pub fn record_entity(&mut self, numeric_id: i32, resource_id: String) {
        self.entity_ids.insert(numeric_id, resource_id);
    }

    /// Resolve a NeoForge 767 block state ID through registered namespace and fallback mappers.
    pub fn remap_block_state(&self, state_id: u32, registry: &BridgeRegistry) -> u32 {
        if let Some(res_id) = self.block_ids.get(&state_id) {
            if !is_vanilla_id(res_id) {
                if let Some(mapped) = registry.map_block(res_id) {
                    return mapped;
                }
            }
            return state_id;
        }
        if state_id > VANILLA_1_21_1_MAX_BLOCK_STATE_ID {
            let synthetic = format!("unknown:block_state_{state_id}");
            if let Some(mapped) = registry.map_block(&synthetic) {
                return mapped;
            }
        }
        state_id
    }

    /// Resolve a NeoForge 767 item ID through registered namespace and fallback mappers.
    pub fn remap_item(&self, item_id: i32, registry: &BridgeRegistry) -> i32 {
        if let Some(res_id) = self.item_ids.get(&item_id) {
            if !is_vanilla_id(res_id) {
                if let Some(mapped) = registry.map_item(res_id) {
                    return mapped;
                }
            }
            return item_id;
        }
        if item_id > VANILLA_1_21_1_MAX_ITEM_ID {
            let synthetic = format!("unknown:item_{item_id}");
            if let Some(mapped) = registry.map_item(&synthetic) {
                return mapped;
            }
        }
        item_id
    }

    /// Resolve a NeoForge 767 entity type ID through registered namespace and fallback mappers.
    pub fn remap_entity(&self, entity_type_id: i32, registry: &BridgeRegistry) -> i32 {
        if let Some(res_id) = self.entity_ids.get(&entity_type_id) {
            if !is_vanilla_id(res_id) {
                if let Some(mapped) = registry.map_entity(res_id) {
                    return mapped;
                }
            }
            return entity_type_id;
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
    fn remaps_recorded_modded_ids_with_namespace_precedence_and_preserves_vanilla() {
        let mut table = RemapTable::new();
        table.record_block(1, "minecraft:stone".into());
        table.record_block(30_000, "create:cogwheel".into());
        table.record_block(30_001, "mekanism:steel_casing".into());
        table.record_item(2_000, "create:wrench".into());
        table.record_entity(200, "create:super_glue".into());

        let mut reg = BridgeRegistry::new();
        reg.register_block_mapper("create".into(), Arc::new(|_| Some(500)));
        reg.register_fallback_block_mapper(Arc::new(|_| Some(900)));
        reg.register_item_mapper("create".into(), Arc::new(|_| Some(321)));
        reg.register_fallback_entity_mapper(Arc::new(|_| Some(12)));

        assert_eq!(table.remap_block_state(1, &reg), 1);
        assert_eq!(table.remap_block_state(30_000, &reg), 500);
        assert_eq!(table.remap_block_state(30_001, &reg), 900);
        assert_eq!(table.remap_item(2_000, &reg), 321);
        assert_eq!(table.remap_entity(200, &reg), 12);
    }

    #[test]
    fn leaves_unclaimed_modded_ids_untouched_without_fallback() {
        let mut table = RemapTable::new();
        table.record_block(30_000, "create:cogwheel".into());
        let reg = BridgeRegistry::new();
        assert_eq!(table.remap_block_state(30_000, &reg), 30_000);
    }
}
