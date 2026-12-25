//! `UPDATE_TAGS` (`767 -> 777`) payload translator shared by Configuration (`13 -> 14`)
//! and Play (`120 -> 137`).
//!
//! Wire layout (identical in MC `1.21.1` / `767` and Sunrise `26.3` / `777`):
//! `List<(registry_id: String, tags: List<(tag_name: String, ids: List<VarInt>)>)>`.

use crate::api::BridgeRegistry;
use crate::remap::RemapTable;
use crate::wire::{Reader, WireResult, Writer};

/// Translate an `UPDATE_TAGS` payload (`767 -> 777`), remapping numeric registry IDs
/// according to the normalized registry name and dropping removed `minecraft:bed` block
/// entity type entries so list lengths stay exact.
pub fn translate_update_tags_767_to_777(
    payload: &[u8],
    remap: &RemapTable,
    registry: &BridgeRegistry,
) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len());

    let reg_count = r.count(r.remaining())?;
    w.varint(reg_count as i32);

    for _ in 0..reg_count {
        let reg_name = r.string(32767)?;
        let normalized = reg_name.strip_prefix("minecraft:").unwrap_or(&reg_name);
        w.string(&reg_name);

        let tag_count = r.count(r.remaining())?;
        w.varint(tag_count as i32);

        for _ in 0..tag_count {
            let tag_name = r.string(32767)?;
            let id_count = r.count(r.remaining())?;
            let mut remapped_ids = Vec::with_capacity(id_count.min(4096));

            for _ in 0..id_count {
                let id = r.varint()?;
                match normalized {
                    "block" => {
                        if id >= 0 {
                            remapped_ids.push(remap.remap_block_registry(id as u32, registry) as i32);
                        } else {
                            remapped_ids.push(id);
                        }
                    }
                    "item" => remapped_ids.push(remap.remap_item(id, registry)),
                    "entity_type" => remapped_ids.push(remap.remap_entity(id, registry)),
                    "fluid" => remapped_ids.push(remap.remap_fluid(id)),
                    "mob_effect" => remapped_ids.push(remap.remap_mob_effect(id)),
                    "attribute" => remapped_ids.push(remap.remap_attribute(id)),
                    "block_entity_type" => {
                        if let Some(mapped) = remap.remap_block_entity_type(id) {
                            remapped_ids.push(mapped);
                        }
                    }
                    _ => remapped_ids.push(id),
                }
            }

            w.string(&tag_name);
            w.varint(remapped_ids.len() as i32);
            for mapped in remapped_ids {
                w.varint(mapped);
            }
        }
    }

    Ok(w.data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn write_registry_tags(w: &mut Writer, registry: &str, tags: &[(&str, &[i32])]) {
        w.string(registry);
        w.varint(tags.len() as i32);
        for &(tag, ids) in tags {
            w.string(tag);
            w.varint(ids.len() as i32);
            for &id in ids {
                w.varint(id);
            }
        }
    }

    fn read_all_tags(bytes: &[u8]) -> Vec<(String, Vec<(String, Vec<i32>)>)> {
        let mut r = Reader::new(bytes);
        let reg_count = r.count(r.remaining()).unwrap();
        let mut out = Vec::with_capacity(reg_count);
        for _ in 0..reg_count {
            let reg = r.string(32767).unwrap();
            let tag_count = r.count(r.remaining()).unwrap();
            let mut tags = Vec::with_capacity(tag_count);
            for _ in 0..tag_count {
                let tag = r.string(32767).unwrap();
                let id_count = r.count(r.remaining()).unwrap();
                let mut ids = Vec::with_capacity(id_count);
                for _ in 0..id_count {
                    ids.push(r.varint().unwrap());
                }
                tags.push((tag, ids));
            }
            out.push((reg, tags));
        }
        assert_eq!(r.remaining(), 0);
        out
    }

    #[test]
    fn remaps_supported_registries_drops_bed_and_passes_through_biome() {
        let mut remap = RemapTable::new();
        remap.record_block_registry(1_060, "create:cogwheel".into());
        remap.record_item(557, "minecraft:diamond".into()); // shifted diamond
        remap.record_entity(3, "minecraft:zombie".into()); // shifted zombie
        remap.record_fluid(10, "minecraft:lava".into());
        remap.record_mob_effect(40, "minecraft:poison".into());
        remap.record_attribute(50, "minecraft:generic.max_health".into());
        remap.record_block_entity_type(90, "minecraft:bed".into());

        let mut reg = BridgeRegistry::new();
        reg.register_block_mapper("create".into(), Arc::new(|_| Some(500)));

        let mut input = Writer::new();
        input.varint(8);
        write_registry_tags(&mut input, "minecraft:block", &[("minecraft:mineable/pickaxe", &[147, 1_060])]);
        write_registry_tags(&mut input, "minecraft:item", &[("minecraft:gems", &[557, 356])]);
        write_registry_tags(&mut input, "minecraft:entity_type", &[("minecraft:undead", &[3, 124])]);
        write_registry_tags(&mut input, "minecraft:fluid", &[("minecraft:hot", &[10, 2])]);
        write_registry_tags(&mut input, "minecraft:mob_effect", &[("minecraft:bad", &[40, 0])]);
        write_registry_tags(&mut input, "minecraft:attribute", &[("minecraft:core", &[50, 0])]);
        write_registry_tags(
            &mut input,
            "minecraft:block_entity_type",
            &[("minecraft:containers", &[1, 24, 90, 39])],
        );
        write_registry_tags(
            &mut input,
            "minecraft:worldgen/biome",
            &[("minecraft:is_overworld", &[12, 34])],
        );

        let out = translate_update_tags_767_to_777(&input.data, &remap, &reg).unwrap();
        let parsed = read_all_tags(&out);

        assert_eq!(
            parsed,
            vec![
                (
                    "minecraft:block".to_owned(),
                    vec![("minecraft:mineable/pickaxe".to_owned(), vec![200, 500])],
                ),
                (
                    "minecraft:item".to_owned(),
                    vec![("minecraft:gems".to_owned(), vec![1_012, 473])],
                ),
                (
                    "minecraft:entity_type".to_owned(),
                    vec![("minecraft:undead".to_owned(), vec![154, 154])],
                ),
                (
                    "minecraft:fluid".to_owned(),
                    vec![("minecraft:hot".to_owned(), vec![4, 2])],
                ),
                (
                    "minecraft:mob_effect".to_owned(),
                    vec![("minecraft:bad".to_owned(), vec![18, 0])],
                ),
                (
                    "minecraft:attribute".to_owned(),
                    vec![("minecraft:core".to_owned(), vec![23, 1])],
                ),
                (
                    "minecraft:block_entity_type".to_owned(),
                    vec![("minecraft:containers".to_owned(), vec![1, 40])],
                ),
                (
                    "minecraft:worldgen/biome".to_owned(),
                    vec![("minecraft:is_overworld".to_owned(), vec![12, 34])],
                ),
            ]
        );
    }

    #[test]
    fn empty_update_tags_round_trips() {
        let remap = RemapTable::new();
        let reg = BridgeRegistry::new();
        let out = translate_update_tags_767_to_777(&[0], &remap, &reg).unwrap();
        assert_eq!(out, vec![0]);
    }
}
