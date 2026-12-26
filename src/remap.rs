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

use crate::api::{BlockMapContext, BridgeRegistry, EntityMapContext, MappedItem, SessionInfo};
use crate::diag;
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

/// Default vanilla `1.21.1` `minecraft:painting_variant` entry count (used when `RegistryData`
/// has not yet populated `synced_painting_variants`).
const DEFAULT_VANILLA_PAINTING_VARIANT_COUNT: usize = 46;

/// Default vanilla `1.21.1` `minecraft:wolf_variant` entry count (used when `RegistryData`
/// has not yet populated `synced_wolf_variants`).
const DEFAULT_VANILLA_WOLF_VARIANT_COUNT: usize = 9;

/// The consecutive block states of one modded block.
#[derive(Debug, Clone)]
struct ModdedBlockStates {
    resource_id: String,
    count: u32,
}

/// Detailed result of remapping a `767` item ID to `777`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemRemapOutcome {
    pub item_id_777: i32,
    pub resource_id: Option<String>,
    pub mapped_item: Option<MappedItem>,
    pub via_fallback: bool,
    pub is_mapped: bool,
}

/// Detailed result of remapping a `767` entity type ID to `777`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntityRemapOutcome {
    pub id_777: i32,
    pub is_placeholder: bool,
    pub is_mapped: bool,
}

/// Per-connection registry ID table populated from NeoForge `neoforge:frozen_registry` snapshots
/// and Configuration `RegistryData` packets.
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
    /// Lowest block state cursor where vanilla IDs shifted or reconstruction halted.
    first_shift_or_halt_cursor: Option<u32>,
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
    data_component_type_ids: HashMap<i32, String>,
    command_argument_type_ids: HashMap<i32, String>,
    villager_type_ids: HashMap<i32, String>,
    villager_profession_ids: HashMap<i32, String>,
    wolf_variant_ids: HashMap<i32, String>,
    painting_variant_ids: HashMap<i32, String>,
    cat_variant_ids: HashMap<i32, String>,
    frog_variant_ids: HashMap<i32, String>,
    enchantment_ids: HashMap<i32, String>,
    entity_data_serializer_ids: HashMap<i32, String>,
    consume_effect_type_ids: HashMap<i32, String>,
    stat_type_ids: HashMap<i32, String>,
    recipe_serializer_ids: HashMap<i32, String>,
    recipe_type_ids: HashMap<i32, String>,
    game_event_ids: HashMap<i32, String>,
    world_event_ids: HashMap<i32, String>,
    /// Ordered entries observed from Configuration `RegistryData` (index == 0-based holder ID).
    synced_painting_variants: Vec<String>,
    synced_wolf_variants: Vec<String>,
    synced_cat_variants: Vec<String>,
    synced_frog_variants: Vec<String>,
    synced_enchantments: Vec<String>,
}

impl RemapTable {
    pub fn new() -> Self {
        Self::default()
    }

    /// Clear every recorded frozen-registry and synced-registry entry (e.g. on `START_CONFIGURATION`).
    pub fn clear(&mut self) {
        *self = Self::default();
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

    pub fn record_data_component_type(&mut self, numeric_id: i32, resource_id: String) {
        self.data_component_type_ids.insert(numeric_id, resource_id);
    }

    pub fn record_command_argument_type(&mut self, numeric_id: i32, resource_id: String) {
        self.command_argument_type_ids.insert(numeric_id, resource_id);
    }

    pub fn record_villager_type(&mut self, numeric_id: i32, resource_id: String) {
        self.villager_type_ids.insert(numeric_id, resource_id);
    }

    pub fn record_villager_profession(&mut self, numeric_id: i32, resource_id: String) {
        self.villager_profession_ids.insert(numeric_id, resource_id);
    }

    pub fn record_wolf_variant(&mut self, numeric_id: i32, resource_id: String) {
        self.wolf_variant_ids.insert(numeric_id, resource_id);
    }

    pub fn record_painting_variant(&mut self, numeric_id: i32, resource_id: String) {
        self.painting_variant_ids.insert(numeric_id, resource_id);
    }

    pub fn record_cat_variant(&mut self, numeric_id: i32, resource_id: String) {
        self.cat_variant_ids.insert(numeric_id, resource_id);
    }

    pub fn record_frog_variant(&mut self, numeric_id: i32, resource_id: String) {
        self.frog_variant_ids.insert(numeric_id, resource_id);
    }

    pub fn record_enchantment(&mut self, numeric_id: i32, resource_id: String) {
        self.enchantment_ids.insert(numeric_id, resource_id);
    }

    pub fn record_entity_data_serializer(&mut self, numeric_id: i32, resource_id: String) {
        self.entity_data_serializer_ids
            .insert(numeric_id, resource_id);
    }

    pub fn record_consume_effect_type(&mut self, numeric_id: i32, resource_id: String) {
        self.consume_effect_type_ids.insert(numeric_id, resource_id);
    }

    pub fn record_stat_type(&mut self, numeric_id: i32, resource_id: String) {
        self.stat_type_ids.insert(numeric_id, resource_id);
    }

    pub fn record_recipe_serializer(&mut self, numeric_id: i32, resource_id: String) {
        self.recipe_serializer_ids.insert(numeric_id, resource_id);
    }

    pub fn record_recipe_type(&mut self, numeric_id: i32, resource_id: String) {
        self.recipe_type_ids.insert(numeric_id, resource_id);
    }

    pub fn record_game_event(&mut self, numeric_id: i32, resource_id: String) {
        self.game_event_ids.insert(numeric_id, resource_id);
    }

    pub fn record_world_event(&mut self, numeric_id: i32, resource_id: String) {
        self.world_event_ids.insert(numeric_id, resource_id);
    }

    /// Record ordered entry identifiers received from Configuration `RegistryData`.
    pub fn record_synced_registry(&mut self, registry_id: &str, entries: Vec<String>) {
        let normalized = registry_id
            .strip_prefix("minecraft:")
            .unwrap_or(registry_id);
        match normalized {
            "painting_variant" => self.synced_painting_variants = entries,
            "wolf_variant" => self.synced_wolf_variants = entries,
            "cat_variant" => self.synced_cat_variants = entries,
            "frog_variant" => self.synced_frog_variants = entries,
            "enchantment" => self.synced_enchantments = entries,
            _ => {}
        }
    }

    /// Rebuild `shifted_vanilla_block_states` and modded `block_state_ids` from the recorded
    /// `minecraft:block` registry snapshot (`block_registry_ids`), sorted by numeric ID.
    ///
    /// Stops populating `shifted_vanilla_block_states` and trailing `block_state_ids` as soon
    /// as a block with an unknown state count (unknown `minecraft:` block or uncounted modded
    /// block) is encountered so subsequent block states are never poisoned or mis-attributed.
    pub fn rebuild_block_states_from_registry(&mut self, registry: &BridgeRegistry) {
        if self.block_registry_ids.is_empty() {
            return;
        }
        self.block_state_ids.clear();
        self.shifted_vanilla_block_states.clear();
        self.first_shift_or_halt_cursor = None;

        let mut entries: Vec<(u32, String)> = self
            .block_registry_ids
            .iter()
            .map(|(&id, name)| (id, name.clone()))
            .collect();
        entries.sort_unstable_by_key(|(id, _)| *id);

        let mut cursor = 0u32;
        let mut next_modded = VANILLA_1_21_1_MAX_BLOCK_STATE_ID + 1;
        for (idx, (_, name)) in entries.iter().enumerate() {
            if is_vanilla_id(name) {
                if let Some((default_start, state_count)) =
                    vanilla_registries::vanilla_block_state_info_767(name)
                {
                    if cursor != default_start || self.first_shift_or_halt_cursor.is_some() {
                        self.first_shift_or_halt_cursor.get_or_insert(cursor);
                        for offset in 0..state_count {
                            self.shifted_vanilla_block_states
                                .insert(cursor.saturating_add(offset), default_start + offset);
                        }
                    }
                    cursor = cursor.saturating_add(state_count);
                } else {
                    self.first_shift_or_halt_cursor.get_or_insert(cursor);
                    diag::warn_once(
                        "block_state_cursor",
                        name,
                        &format!(
                            "unknown vanilla block '{name}' has no known 1.21.1 state count; halting block-state cursor reconstruction"
                        ),
                    );
                    break;
                }
            } else if let Some(raw_count) = registry.count_block_states(name) {
                let count = raw_count.max(1);
                if cursor <= VANILLA_1_21_1_MAX_BLOCK_STATE_ID {
                    self.first_shift_or_halt_cursor.get_or_insert(cursor);
                }
                let modded_state = cursor.max(next_modded);
                next_modded = modded_state.saturating_add(count);
                cursor = cursor.saturating_add(count);
                self.block_state_ids.insert(
                    modded_state,
                    ModdedBlockStates {
                        resource_id: name.clone(),
                        count,
                    },
                );
            } else {
                self.first_shift_or_halt_cursor.get_or_insert(cursor);
                let vanilla_follows = entries[idx + 1..].iter().any(|(_, n)| is_vanilla_id(n));
                if !vanilla_follows {
                    // Preserve the exact first state ID of the first uncounted trailing modded block
                    // while refusing to assign mis-aligned IDs to any subsequent modded block.
                    let modded_state = cursor.max(next_modded);
                    self.block_state_ids.insert(
                        modded_state,
                        ModdedBlockStates {
                            resource_id: name.clone(),
                            count: 1,
                        },
                    );
                }
                diag::warn_once(
                    "block_state_cursor",
                    name,
                    &format!(
                        "uncounted modded block '{name}' encountered during block-state rebuild; halting cursor advance to avoid shifting later blocks"
                    ),
                );
                break;
            }
        }
    }

    /// Resolve a raw server `767` block state ID to its block resource name, accounting
    /// for shifted vanilla states and reconstructed modded block state ranges.
    pub fn block_resource_name_from_state(&self, state_id: u32) -> Option<String> {
        if let Some(&default_767) = self.shifted_vanilla_block_states.get(&state_id) {
            return vanilla_registries::vanilla_block_name_from_state_767(default_767)
                .map(str::to_owned);
        }
        if let Some((res_id, _, _)) = self.modded_block_of_state(state_id) {
            return Some(res_id.to_owned());
        }
        if self
            .first_shift_or_halt_cursor
            .is_some_and(|limit| state_id >= limit)
        {
            return None;
        }
        vanilla_registries::vanilla_block_name_from_state_767(state_id).map(str::to_owned)
    }

    /// The modded block that a block state belongs to, with `(resource_id, offset, count)`.
    fn modded_block_of_state(&self, state_id: u32) -> Option<(&str, u32, u32)> {
        let (first, block) = self.block_state_ids.range(..=state_id).next_back()?;
        let offset = state_id - first;
        (offset < block.count).then_some((block.resource_id.as_str(), offset, block.count))
    }

    /// Resolve a NeoForge 767 block state ID to a Sunrise 777 block state ID.
    pub fn remap_block_state(&self, state_id: u32, registry: &BridgeRegistry) -> u32 {
        if let Some(&default_767) = self.shifted_vanilla_block_states.get(&state_id) {
            return map_vanilla_block_state_767_to_777(default_767).unwrap_or(default_767);
        }
        if state_id <= VANILLA_1_21_1_MAX_BLOCK_STATE_ID {
            return map_vanilla_block_state_767_to_777(state_id).unwrap_or(state_id);
        }
        if let Some((res_id, offset, count)) = self.modded_block_of_state(state_id) {
            if !is_vanilla_id(res_id) {
                let ctx = BlockMapContext {
                    resource_id: res_id,
                    raw_state_id: state_id,
                    state_offset: Some(offset),
                    state_count: Some(count),
                    properties: &[],
                };
                if let Some(mapped) = registry.map_block_with_context(&ctx) {
                    return mapped;
                }
            }
            return state_id;
        }
        if let Some(ns) = self.single_modded_block_namespace() {
            let namespaced = format!("{ns}:block_state_{state_id}");
            let ctx = BlockMapContext {
                resource_id: &namespaced,
                raw_state_id: state_id,
                state_offset: None,
                state_count: None,
                properties: &[],
            };
            if let Some(mapped) = registry.map_block_with_context(&ctx) {
                return mapped;
            }
        }
        let synthetic = format!("unknown:block_state_{state_id}");
        let ctx = BlockMapContext {
            resource_id: &synthetic,
            raw_state_id: state_id,
            state_offset: None,
            state_count: None,
            properties: &[],
        };
        if let Some(mapped) = registry.map_block_with_context(&ctx) {
            return mapped;
        }
        state_id
    }

    /// Resolve a NeoForge 767 `minecraft:block` registry ID to a Sunrise 777 block registry ID.
    ///
    /// Returns `None` for unclaimed modded or unknown `minecraft:` entries instead of leaking
    /// raw `767` IDs or aliasing unrelated vanilla blocks.
    pub fn remap_block_registry_opt(&self, block_id: u32, registry: &BridgeRegistry) -> Option<u32> {
        if let Some(res_id) = self.block_registry_ids.get(&block_id) {
            if is_vanilla_id(res_id) {
                if let Some(mapped) = vanilla_registries::vanilla_block_name_to_777(res_id) {
                    return Some(mapped);
                }
            }
            let ctx = BlockMapContext {
                resource_id: res_id,
                raw_state_id: block_id,
                state_offset: None,
                state_count: None,
                properties: &[],
            };
            return registry.map_block_with_context(&ctx);
        }
        vanilla_registries::map_vanilla_block_767_to_777(block_id)
    }

    /// Resolve a NeoForge 767 `minecraft:block` registry ID to a Sunrise 777 block registry ID.
    #[allow(dead_code)]
    pub fn remap_block_registry(&self, block_id: u32, registry: &BridgeRegistry) -> Option<u32> {
        self.remap_block_registry_opt(block_id, registry)
    }

    /// Resolve a NeoForge 767 item ID to a Sunrise 777 item ID with full metadata.
    ///
    /// Unknown `minecraft:`-namespaced entries route through item mappers instead of aliasing
    /// unrelated vanilla entries by numeric ID; unclaimed modded items return `0` (`minecraft:air`)
    /// with `is_mapped = false` so raw `767` IDs never leak onto the `777` wire.
    pub fn remap_item_detailed(&self, item_id: i32, registry: &BridgeRegistry) -> ItemRemapOutcome {
        if let Some(res_id) = self.item_ids.get(&item_id) {
            if is_vanilla_id(res_id) {
                if let Some(mapped) = vanilla_registries::vanilla_item_name_to_777(res_id) {
                    return ItemRemapOutcome {
                        item_id_777: mapped,
                        resource_id: Some(res_id.clone()),
                        mapped_item: None,
                        via_fallback: false,
                        is_mapped: true,
                    };
                }
            }
            if let Some(res) = registry.map_item_detailed(res_id) {
                return ItemRemapOutcome {
                    item_id_777: res.item.item_id,
                    resource_id: Some(res_id.clone()),
                    mapped_item: Some(res.item),
                    via_fallback: res.via_fallback,
                    is_mapped: true,
                };
            }
            return ItemRemapOutcome {
                item_id_777: 0,
                resource_id: Some(res_id.clone()),
                mapped_item: None,
                via_fallback: false,
                is_mapped: false,
            };
        }
        if (0..=VANILLA_1_21_1_MAX_ITEM_ID).contains(&item_id) {
            if let Some(mapped) = map_vanilla_item_767_to_777(item_id) {
                return ItemRemapOutcome {
                    item_id_777: mapped,
                    resource_id: vanilla_registries::vanilla_item_767_name(item_id)
                        .map(str::to_owned),
                    mapped_item: None,
                    via_fallback: false,
                    is_mapped: true,
                };
            }
        }
        if item_id > VANILLA_1_21_1_MAX_ITEM_ID {
            let synthetic = format!("unknown:item_{item_id}");
            if let Some(res) = registry.map_item_detailed(&synthetic) {
                return ItemRemapOutcome {
                    item_id_777: res.item.item_id,
                    resource_id: Some(synthetic),
                    mapped_item: Some(res.item),
                    via_fallback: res.via_fallback,
                    is_mapped: true,
                };
            }
        }
        ItemRemapOutcome {
            item_id_777: 0,
            resource_id: None,
            mapped_item: None,
            via_fallback: false,
            is_mapped: false,
        }
    }

    /// Resolve a NeoForge 767 item ID to a Sunrise 777 item ID.
    pub fn remap_item(&self, item_id: i32, registry: &BridgeRegistry) -> i32 {
        self.remap_item_detailed(item_id, registry).item_id_777
    }

    /// Resolve the resource name of a NeoForge 767 item ID, preferring the frozen registry.
    pub fn item_resource_name(&self, item_id: i32) -> Option<String> {
        if let Some(name) = self.item_ids.get(&item_id) {
            return Some(name.clone());
        }
        vanilla_registries::vanilla_item_767_name(item_id).map(str::to_owned)
    }

    /// Resolve the numeric `767` item ID for a resource name (preferring the frozen registry).
    pub fn item_id_767_by_name(&self, resource_name: &str) -> Option<i32> {
        let target_path = strip_mc(resource_name);
        if !self.item_ids.is_empty() {
            for (&id_767, name) in &self.item_ids {
                if name == resource_name
                    || (is_vanilla_id(resource_name)
                        && is_vanilla_id(name)
                        && strip_mc(name) == target_path)
                {
                    return Some(id_767);
                }
            }
        }
        if is_vanilla_id(resource_name) {
            if let Some(id_777) = vanilla_registries::vanilla_item_name_to_777(resource_name) {
                return vanilla_registries::map_vanilla_item_777_to_767(id_777);
            }
        }
        None
    }

    /// Resolve a Sunrise 777 item ID back to its NeoForge 767 item ID, accounting for shifted
    /// vanilla IDs when `item_ids` is populated. Returns `None` for unmappable `26.3`-only IDs.
    pub fn remap_item_777_to_767(&self, item_777: i32) -> Option<i32> {
        let default_767 = vanilla_registries::map_vanilla_item_777_to_767(item_777)?;
        if !self.item_ids.is_empty() {
            if let Some(expected_name) = vanilla_registries::vanilla_item_767_name(default_767) {
                if self
                    .item_ids
                    .get(&default_767)
                    .is_some_and(|res_id| same_vanilla_name(res_id, expected_name))
                {
                    return Some(default_767);
                }
                for (&id_767, res_id) in &self.item_ids {
                    if same_vanilla_name(res_id, expected_name) {
                        return Some(id_767);
                    }
                }
            }
        }
        Some(default_767)
    }

    /// Resolve a NeoForge 767 entity type ID with contextual metadata and placeholder tracking.
    pub fn remap_entity_with_context(
        &self,
        entity_type_id: i32,
        session: Option<&SessionInfo>,
        entity_id: Option<i32>,
        registry: &BridgeRegistry,
    ) -> EntityRemapOutcome {
        if let Some(res_id) = self.entity_ids.get(&entity_type_id) {
            if is_vanilla_id(res_id) {
                if let Some(mapped) = vanilla_registries::vanilla_entity_name_to_777(res_id) {
                    return EntityRemapOutcome {
                        id_777: mapped,
                        is_placeholder: false,
                        is_mapped: true,
                    };
                }
            }
            let ctx = EntityMapContext {
                resource_id: res_id,
                session,
                entity_id,
                entity_type_767: entity_type_id,
            };
            if let Some(mapped) = registry.map_entity_with_context(&ctx) {
                return EntityRemapOutcome {
                    id_777: mapped,
                    is_placeholder: true,
                    is_mapped: true,
                };
            }
            return EntityRemapOutcome {
                id_777: entity_type_id,
                is_placeholder: true,
                is_mapped: false,
            };
        }
        if (0..=VANILLA_1_21_1_MAX_ENTITY_ID).contains(&entity_type_id) {
            if let Some(mapped) = map_vanilla_entity_767_to_777(entity_type_id) {
                return EntityRemapOutcome {
                    id_777: mapped,
                    is_placeholder: false,
                    is_mapped: true,
                };
            }
        }
        if entity_type_id > VANILLA_1_21_1_MAX_ENTITY_ID {
            let synthetic = format!("unknown:entity_{entity_type_id}");
            let ctx = EntityMapContext {
                resource_id: &synthetic,
                session,
                entity_id,
                entity_type_767: entity_type_id,
            };
            if let Some(mapped) = registry.map_entity_with_context(&ctx) {
                return EntityRemapOutcome {
                    id_777: mapped,
                    is_placeholder: true,
                    is_mapped: true,
                };
            }
        }
        EntityRemapOutcome {
            id_777: entity_type_id,
            is_placeholder: false,
            is_mapped: false,
        }
    }

    /// Resolve a NeoForge 767 entity type ID to a Sunrise 777 entity type ID.
    #[cfg(test)]
    pub fn remap_entity(&self, entity_type_id: i32, registry: &BridgeRegistry) -> i32 {
        self.remap_entity_with_context(entity_type_id, None, None, registry)
            .id_777
    }

    /// Resolve the resource name of a NeoForge 767 entity type ID, preferring the frozen registry.
    pub fn entity_resource_name(&self, entity_type_id: i32) -> Option<String> {
        if let Some(name) = self.entity_ids.get(&entity_type_id) {
            return Some(name.clone());
        }
        vanilla_registries::vanilla_entity_767_name(entity_type_id).map(str::to_owned)
    }

    /// Resolve a NeoForge 767 fluid ID to a Sunrise 777 fluid ID (`None` for non-vanilla/unknown).
    pub fn remap_fluid(&self, fluid_id: i32) -> Option<i32> {
        remap_vanilla_registry_entry(
            &self.fluid_ids,
            fluid_id,
            vanilla_registries::vanilla_fluid_name_to_777,
            vanilla_registries::map_vanilla_fluid_767_to_777,
        )
    }

    /// Resolve a NeoForge 767 mob effect ID to a Sunrise 777 mob effect ID (`None` for non-vanilla/unknown).
    pub fn remap_mob_effect(&self, effect_id: i32) -> Option<i32> {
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

    /// Resolve a NeoForge 767 attribute ID to a Sunrise 777 attribute ID (`None` for non-vanilla/unknown).
    pub fn remap_attribute(&self, attr_id: i32) -> Option<i32> {
        remap_vanilla_registry_entry(
            &self.attribute_ids,
            attr_id,
            vanilla_registries::vanilla_attribute_name_to_777,
            vanilla_registries::map_vanilla_attribute_767_to_777,
        )
    }

    /// Resolve a NeoForge 767 menu type ID to a Sunrise 777 menu type ID (`None` for non-vanilla/unknown).
    pub fn remap_menu(&self, menu_id: i32) -> Option<i32> {
        remap_vanilla_registry_entry(
            &self.menu_ids,
            menu_id,
            vanilla_registries::vanilla_menu_name_to_777,
            vanilla_registries::map_vanilla_menu_767_to_777,
        )
    }

    /// Resolve a NeoForge 767 particle type ID to a Sunrise 777 particle type ID (`None` for non-vanilla/unknown).
    pub fn remap_particle(&self, particle_id: i32) -> Option<i32> {
        remap_vanilla_registry_entry(
            &self.particle_ids,
            particle_id,
            vanilla_registries::vanilla_particle_name_to_777,
            vanilla_registries::map_vanilla_particle_767_to_777,
        )
    }

    /// Resolve a NeoForge `767` particle type ID to its canonical static `777` ID
    /// (ignoring runtime `registries.json` overrides) for option schema dispatch.
    pub fn canonical_particle_777(&self, particle_id: i32) -> Option<i32> {
        if let Some(res_id) = self.particle_ids.get(&particle_id) {
            if !is_vanilla_id(res_id) {
                return None;
            }
            return vanilla_registries::static_vanilla_particle_name_to_777(res_id);
        }
        vanilla_registries::static_map_vanilla_particle_767_to_777(particle_id)
    }

    /// Resolve the resource name of a NeoForge 767 particle type ID, preferring the frozen registry.
    pub fn particle_resource_name(&self, particle_id: i32) -> Option<String> {
        if let Some(name) = self.particle_ids.get(&particle_id) {
            return Some(name.clone());
        }
        vanilla_registries::vanilla_particle_name_767(particle_id).map(str::to_owned)
    }

    /// Resolve a NeoForge 767 sound event ID to a Sunrise 777 sound event ID.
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

    /// Return the canonical `767` block entity type ID (handling NeoForge shifts).
    pub fn canonical_vanilla_block_entity_767(&self, be_type_id: i32) -> Option<i32> {
        if let Some(res_id) = self.block_entity_type_ids.get(&be_type_id) {
            if !is_vanilla_id(res_id) {
                return None;
            }
            return vanilla_registries::vanilla_block_entity_type_name_to_767(res_id);
        }
        if (0..=VANILLA_1_21_1_MAX_BLOCK_ENTITY_TYPE_ID).contains(&be_type_id) {
            return Some(be_type_id);
        }
        None
    }

    /// Resolve the resource name of a NeoForge 767 block entity type ID.
    pub fn block_entity_type_name(&self, be_type_id: i32) -> Option<String> {
        if let Some(name) = self.block_entity_type_ids.get(&be_type_id) {
            return Some(name.clone());
        }
        vanilla_registries::vanilla_block_entity_type_767_name(be_type_id).map(str::to_owned)
    }

    /// Resolve a NeoForge 767 potion ID to a Sunrise 777 potion ID (`None` for non-vanilla/unknown).
    pub fn remap_potion(&self, potion_id: i32) -> Option<i32> {
        remap_vanilla_registry_entry(
            &self.potion_ids,
            potion_id,
            vanilla_registries::vanilla_potion_name_to_777,
            vanilla_registries::map_vanilla_potion_767_to_777,
        )
    }

    /// Map a wire `767` `minecraft:data_component_type` ID to its canonical vanilla `0..=56` ID.
    pub fn canonical_vanilla_data_component_767(&self, comp_id: i32) -> Option<i32> {
        if let Some(res_id) = self.data_component_type_ids.get(&comp_id) {
            if !is_vanilla_id(res_id) {
                return None;
            }
            return vanilla_registries::vanilla_data_component_name_to_767(res_id);
        }
        (0..=56).contains(&comp_id).then_some(comp_id)
    }

    /// Resolve the resource name of a wire `767` `minecraft:data_component_type` ID.
    pub fn data_component_type_name(&self, comp_id: i32) -> Option<String> {
        if let Some(name) = self.data_component_type_ids.get(&comp_id) {
            return Some(name.clone());
        }
        vanilla_registries::vanilla_data_component_767_name(comp_id).map(str::to_owned)
    }

    /// Map a wire `767` `minecraft:command_argument_type` ID to its canonical vanilla `0..=53` ID.
    pub fn canonical_vanilla_command_arg_767(&self, arg_id: i32) -> Option<i32> {
        if let Some(res_id) = self.command_argument_type_ids.get(&arg_id) {
            return vanilla_registries::vanilla_command_arg_name_to_767(res_id);
        }
        (0..=53).contains(&arg_id).then_some(arg_id)
    }

    /// Resolve a NeoForge 767 `minecraft:command_argument_type` ID to its Sunrise 777 ID
    /// (explicitly mapping `minecraft:color` -> `minecraft:team_color`).
    pub fn remap_command_arg(&self, arg_id: i32) -> Option<i32> {
        if let Some(res_id) = self.command_argument_type_ids.get(&arg_id) {
            return vanilla_registries::vanilla_command_arg_name_to_777(res_id);
        }
        if arg_id == 16 {
            return vanilla_registries::vanilla_command_arg_name_to_777("minecraft:team_color");
        }
        vanilla_registries::map_vanilla_command_arg_767_to_777(arg_id)
    }

    /// Resolve the resource name of a wire `767` `minecraft:command_argument_type` ID.
    pub fn command_argument_type_name(&self, arg_id: i32) -> Option<String> {
        if let Some(name) = self.command_argument_type_ids.get(&arg_id) {
            return Some(name.clone());
        }
        vanilla_registries::vanilla_command_arg_767_name(arg_id).map(str::to_owned)
    }

    /// Resolve a NeoForge 767 `minecraft:villager_type` ID to Sunrise 777.
    pub fn remap_villager_type(&self, id: i32) -> Option<i32> {
        remap_vanilla_registry_entry(
            &self.villager_type_ids,
            id,
            vanilla_registries::vanilla_villager_type_name_to_777,
            vanilla_registries::map_vanilla_villager_type_767_to_777,
        )
    }

    /// Resolve a NeoForge 767 `minecraft:villager_profession` ID to Sunrise 777.
    pub fn remap_villager_profession(&self, id: i32) -> Option<i32> {
        remap_vanilla_registry_entry(
            &self.villager_profession_ids,
            id,
            vanilla_registries::vanilla_villager_profession_name_to_777,
            vanilla_registries::map_vanilla_villager_profession_767_to_777,
        )
    }

    /// Resolve a `767` 0-based `minecraft:wolf_variant` ID to a Sunrise `777` 0-based ID.
    pub fn remap_wolf_variant(&self, id_0based: i32) -> Option<i32> {
        if id_0based < 0 {
            return None;
        }
        let name = self
            .wolf_variant_ids
            .get(&id_0based)
            .map(String::as_str)
            .or_else(|| self.synced_wolf_variants.get(id_0based as usize).map(String::as_str));
        if let Some(res_id) = name {
            if let Some(pos) = self
                .synced_wolf_variants
                .iter()
                .position(|entry| same_resource_name(entry, res_id))
            {
                return Some(pos as i32);
            }
            if is_vanilla_id(res_id) {
                return vanilla_registries::vanilla_wolf_variant_name_to_777(res_id);
            }
            return None;
        }
        let bound = if self.synced_wolf_variants.is_empty() {
            DEFAULT_VANILLA_WOLF_VARIANT_COUNT
        } else {
            self.synced_wolf_variants.len()
        };
        ((id_0based as usize) < bound).then_some(id_0based)
    }

    /// Resolve a `767` 1-based `Holder<PaintingVariant>` ID (`holder >= 1`) to a Sunrise `777`
    /// 1-based holder ID, dropping out-of-range IDs to avoid fatal Sunrise decode errors.
    pub fn remap_painting_variant_holder(&self, holder: i32) -> Option<i32> {
        if holder <= 0 {
            return None;
        }
        let id_0based = holder - 1;
        let name = self
            .painting_variant_ids
            .get(&id_0based)
            .map(String::as_str)
            .or_else(|| {
                self.synced_painting_variants
                    .get(id_0based as usize)
                    .map(String::as_str)
            });
        if let Some(res_id) = name {
            if !self.synced_painting_variants.is_empty() {
                return self
                    .synced_painting_variants
                    .iter()
                    .position(|entry| same_resource_name(entry, res_id))
                    .map(|idx| idx as i32 + 1);
            }
            if is_vanilla_id(res_id) && (id_0based as usize) < DEFAULT_VANILLA_PAINTING_VARIANT_COUNT
            {
                return Some(holder);
            }
            return None;
        }
        let bound = if self.synced_painting_variants.is_empty() {
            DEFAULT_VANILLA_PAINTING_VARIANT_COUNT
        } else {
            self.synced_painting_variants.len()
        };
        ((id_0based as usize) < bound).then_some(holder)
    }

    /// Resolve a `767` `minecraft:cat_variant` ID to Sunrise `777`.
    pub fn remap_cat_variant(&self, id: i32) -> Option<i32> {
        if id < 0 {
            return None;
        }
        let name = self
            .cat_variant_ids
            .get(&id)
            .map(String::as_str)
            .or_else(|| self.synced_cat_variants.get(id as usize).map(String::as_str))
            .or_else(|| vanilla_registries::vanilla_cat_variant_767_name(id));
        if let Some(res_id) = name {
            if let Some(pos) = self
                .synced_cat_variants
                .iter()
                .position(|entry| same_resource_name(entry, res_id))
            {
                return Some(pos as i32);
            }
            if is_vanilla_id(res_id) {
                return vanilla_registries::vanilla_cat_variant_name_to_777(res_id);
            }
            return None;
        }
        None
    }

    /// Resolve a `767` `minecraft:frog_variant` ID to Sunrise `777`.
    pub fn remap_frog_variant(&self, id: i32) -> Option<i32> {
        if id < 0 {
            return None;
        }
        let name = self
            .frog_variant_ids
            .get(&id)
            .map(String::as_str)
            .or_else(|| self.synced_frog_variants.get(id as usize).map(String::as_str))
            .or_else(|| vanilla_registries::vanilla_frog_variant_767_name(id));
        if let Some(res_id) = name {
            if let Some(pos) = self
                .synced_frog_variants
                .iter()
                .position(|entry| same_resource_name(entry, res_id))
            {
                return Some(pos as i32);
            }
            if is_vanilla_id(res_id) {
                return vanilla_registries::vanilla_frog_variant_name_to_777(res_id);
            }
            return None;
        }
        None
    }

    /// Resolve the resource name of an enchantment ID (checking synced `RegistryData` first,
    /// then `neoforge:frozen_registry`).
    pub fn enchantment_name(&self, id: i32) -> Option<&str> {
        if id < 0 {
            return None;
        }
        if let Some(name) = self.synced_enchantments.get(id as usize) {
            return Some(name.as_str());
        }
        self.enchantment_ids.get(&id).map(String::as_str)
    }

    /// Resolve the resource name of a `767` `minecraft:entity_data_serializer` ID if known.
    pub fn entity_data_serializer_name(&self, id: i32) -> Option<&str> {
        self.entity_data_serializer_ids.get(&id).map(String::as_str)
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
) -> Option<i32> {
    if let Some(res_id) = table.get(&id) {
        if !is_vanilla_id(res_id) {
            return None;
        }
        return by_name(res_id);
    }
    by_id(id)
}

fn same_vanilla_name(candidate: &str, expected_with_prefix: &str) -> bool {
    if !is_vanilla_id(candidate) {
        return false;
    }
    strip_mc(candidate) == strip_mc(expected_with_prefix)
}

fn same_resource_name(a: &str, b: &str) -> bool {
    if is_vanilla_id(a) && is_vanilla_id(b) {
        strip_mc(a) == strip_mc(b)
    } else {
        a == b
    }
}

fn strip_mc(id: &str) -> &str {
    id.strip_prefix("minecraft:").unwrap_or(id)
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
        assert_eq!(table.remap_item_777_to_767(1_012), Some(557));
        assert_eq!(table.remap_item_777_to_767(473), Some(900));
        // Unrecorded vanilla item falls back to canonical 777 -> 767 ID.
        assert_eq!(table.remap_item_777_to_767(691), Some(557));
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
        // Uncounted modded block create:cogwheel halts cursor advance (#25), so create:shaft
        // does not get assigned VANILLA_MAX + 2 and routes via single-namespace fallback (777).
        assert_eq!(
            table.remap_block_state(VANILLA_1_21_1_MAX_BLOCK_STATE_ID + 2, &reg),
            777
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

        assert_eq!(table.remap_fluid(10), Some(2));
        assert_eq!(table.remap_fluid(11), None);
        assert_eq!(table.remap_fluid(4), Some(4));

        assert_eq!(table.remap_mob_effect(40), Some(18));
        assert_eq!(table.remap_mob_effect_777_to_767(18), 40);
        assert_eq!(table.remap_mob_effect_777_to_767(0), 0);

        assert_eq!(table.remap_attribute(50), Some(23));
        assert_eq!(table.remap_attribute(0), Some(1)); // generic.armor
        assert_eq!(table.remap_attribute(6), Some(8)); // player.block_interaction_range

        assert_eq!(table.remap_menu(60), Some(14));
        assert_eq!(table.remap_particle(70), Some(39)); // flame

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

        assert_eq!(table.remap_potion(100), Some(24));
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

    #[test]
    fn halts_block_state_cursor_on_unknown_vanilla_and_uncounted_modded_blocks() {
        crate::diag::reset_key("block_state_cursor", "create:mystery");
        crate::diag::reset_key("block_state_cursor", "minecraft:future_block");

        let mut table = RemapTable::new();
        table.record_block_registry(0, "minecraft:air".into());
        table.record_block_registry(1, "minecraft:future_block".into());
        table.record_block_registry(2, "minecraft:stone".into());
        table.rebuild_block_states_from_registry(&BridgeRegistry::new());
        let reg = BridgeRegistry::new();
        // Cursor stopped at unknown vanilla block; stone at shifted cursor 2 must not be assigned.
        assert_eq!(table.shifted_vanilla_block_states.get(&2), None);
        assert!(crate::diag::count("block_state_cursor", "minecraft:future_block") >= 1);

        let mut table2 = RemapTable::new();
        table2.record_block_registry(1_060, "create:mystery".into());
        table2.record_block_registry(1_061, "create:after".into());
        table2.rebuild_block_states_from_registry(&reg);
        assert_eq!(
            table2
                .block_state_ids
                .get(&(VANILLA_1_21_1_MAX_BLOCK_STATE_ID + 1))
                .map(|m| m.resource_id.as_str()),
            Some("create:mystery")
        );
        assert_eq!(
            table2
                .block_state_ids
                .get(&(VANILLA_1_21_1_MAX_BLOCK_STATE_ID + 2))
                .map(|m| m.resource_id.as_str()),
            None
        );
        assert!(crate::diag::count("block_state_cursor", "create:mystery") >= 1);
    }

    #[test]
    fn returns_none_for_unmapped_modded_and_unknown_vanilla_registry_entries() {
        let mut table = RemapTable::new();
        let reg = BridgeRegistry::new();
        table.record_fluid(1, "mymod:oil".into());
        table.record_fluid(2, "minecraft:nonexistent_fluid".into());
        table.record_mob_effect(1, "mymod:freeze".into());
        table.record_mob_effect(2, "minecraft:nonexistent_effect".into());
        table.record_attribute(1, "mymod:mana".into());
        table.record_attribute(2, "minecraft:nonexistent_attr".into());
        table.record_menu(1, "mymod:crusher".into());
        table.record_menu(2, "minecraft:nonexistent_menu".into());
        table.record_particle(1, "mymod:spark".into());
        table.record_particle(2, "minecraft:nonexistent_particle".into());
        table.record_sound(1, "mymod:buzz".into());
        table.record_sound(2, "minecraft:nonexistent_sound".into());
        table.record_potion(1, "mymod:brew".into());
        table.record_potion(2, "minecraft:nonexistent_potion".into());
        table.record_command_argument_type(1, "mymod:arg".into());
        table.record_command_argument_type(2, "minecraft:nonexistent_arg".into());
        table.record_item(500, "mymod:unclaimed".into());
        table.record_item(501, "minecraft:nonexistent_item".into());

        for id in [1, 2] {
            assert_eq!(table.remap_fluid(id), None);
            assert_eq!(table.remap_mob_effect(id), None);
            assert_eq!(table.remap_attribute(id), None);
            assert_eq!(table.remap_menu(id), None);
            assert_eq!(table.remap_particle(id), None);
            assert_eq!(table.remap_sound(id), None);
            assert_eq!(table.remap_potion(id), None);
            assert_eq!(table.remap_command_arg(id), None);
        }
        let unclaimed = table.remap_item_detailed(500, &reg);
        assert!(!unclaimed.is_mapped);
        assert_eq!(unclaimed.item_id_777, 0);
        let unknown_vanilla = table.remap_item_detailed(501, &reg);
        assert!(!unknown_vanilla.is_mapped);
        assert_eq!(unknown_vanilla.item_id_777, 0);
    }
}
