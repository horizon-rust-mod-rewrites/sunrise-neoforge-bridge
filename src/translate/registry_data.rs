//! `767 -> 777` `RegistryData` schema translation for Sunrise 26.3 strict decoders.
//!
//! Because [`crate::translate::configuration::translate_c2s`] replies to `SELECT_KNOWN_PACKS`
//! with an empty list so NeoForge 1.21.1 sends full `RegistryData` entries, every vanilla and
//! modded entry arrives in its 1.21.1 (`767`) or backport NBT schema. Sunrise 26.3 (`777`)
//! strictly validates all 12 `VariantTables` registries (`sunrise-sim/src/mobs/variants.rs`)
//! plus `minecraft:trim_material` and `minecraft:trim_pattern` (`sunrise-client-render/src/trims.rs`),
//! refusing the entire configuration if any single entry fails to decode or if an unknown entry
//! omits NBT (`has_data = false`).
//!
//! This module dispatches by `registry_id` across all 14 registries, preserving exact entry
//! count and ordering:
//! - Entries that already conform to the Sunrise 26.3 `NETWORK_CODEC` are preserved as-is.
//! - Known built-in vanilla 26.3 entries arriving in legacy 1.21.1 format are emitted with
//!   `has_data = false` so Sunrise resolves its exact built-in 26.3 definitions (including
//!   baby textures and baby sounds).
//! - Modded, backported, or non-built-in entries (including custom entries under `minecraft:`)
//!   are translated into valid 26.3 `NETWORK_CODEC` compounds with `has_data = true`.

use std::collections::BTreeMap;

use crate::wire::{read_nbt_value, write_nbt_value, NbtValue, Reader, WireResult, Writer};

const VANILLA_WOLF_VARIANTS: &[&str] = &[
    "ashen", "black", "chestnut", "pale", "rusty", "snowy", "spotted", "striped", "woods",
];

const VANILLA_CAT_VARIANTS: &[&str] = &[
    "all_black",
    "black",
    "british_shorthair",
    "calico",
    "jellie",
    "persian",
    "ragdoll",
    "red",
    "siamese",
    "tabby",
    "white",
];

const VANILLA_FARM_VARIANTS: &[&str] = &["cold", "temperate", "warm"];
const VANILLA_FROG_VARIANTS: &[&str] = &["cold", "temperate", "warm"];
const VANILLA_ZOMBIE_NAUTILUS_VARIANTS: &[&str] = &["temperate", "warm"];

const VANILLA_WOLF_SOUND_VARIANTS: &[&str] = &[
    "angry", "big", "classic", "cute", "grumpy", "puglin", "sad",
];
const VANILLA_CAT_SOUND_VARIANTS: &[&str] = &["classic", "royal"];
const VANILLA_PIG_SOUND_VARIANTS: &[&str] = &["big", "classic", "mini"];
const VANILLA_CHICKEN_SOUND_VARIANTS: &[&str] = &["classic", "picky"];
const VANILLA_COW_SOUND_VARIANTS: &[&str] = &["classic", "moody"];

const WOLF_SOUND_DEFAULTS: &[(&str, &str)] = &[
    ("ambient_sound", "minecraft:entity.wolf.ambient"),
    ("death_sound", "minecraft:entity.wolf.death"),
    ("growl_sound", "minecraft:entity.wolf.growl"),
    ("hurt_sound", "minecraft:entity.wolf.hurt"),
    ("pant_sound", "minecraft:entity.wolf.pant"),
    ("whine_sound", "minecraft:entity.wolf.whine"),
    ("step_sound", "minecraft:entity.wolf.step"),
];

const CAT_SOUND_DEFAULTS: &[(&str, &str)] = &[
    ("ambient_sound", "minecraft:entity.cat.ambient"),
    ("stray_ambient_sound", "minecraft:entity.cat.stray_ambient"),
    ("hiss_sound", "minecraft:entity.cat.hiss"),
    ("hurt_sound", "minecraft:entity.cat.hurt"),
    ("death_sound", "minecraft:entity.cat.death"),
    ("eat_sound", "minecraft:entity.cat.eat"),
    ("beg_for_food_sound", "minecraft:entity.cat.beg_for_food"),
    ("purr_sound", "minecraft:entity.cat.purr"),
    ("purreow_sound", "minecraft:entity.cat.purreow"),
];

const PIG_SOUND_DEFAULTS: &[(&str, &str)] = &[
    ("ambient_sound", "minecraft:entity.pig.ambient"),
    ("hurt_sound", "minecraft:entity.pig.hurt"),
    ("death_sound", "minecraft:entity.pig.death"),
    ("step_sound", "minecraft:entity.pig.step"),
    ("eat_sound", "minecraft:entity.pig.eat"),
];

const CHICKEN_SOUND_DEFAULTS: &[(&str, &str)] = &[
    ("ambient_sound", "minecraft:entity.chicken.ambient"),
    ("hurt_sound", "minecraft:entity.chicken.hurt"),
    ("death_sound", "minecraft:entity.chicken.death"),
    ("step_sound", "minecraft:entity.chicken.step"),
];

const COW_SOUND_DEFAULTS: &[(&str, &str)] = &[
    ("ambient_sound", "minecraft:entity.cow.ambient"),
    ("hurt_sound", "minecraft:entity.cow.hurt"),
    ("death_sound", "minecraft:entity.cow.death"),
    ("step_sound", "minecraft:entity.cow.step"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ManagedRegistry {
    WolfVariant,
    CatVariant,
    PigVariant,
    CowVariant,
    ChickenVariant,
    FrogVariant,
    ZombieNautilusVariant,
    WolfSoundVariant,
    CatSoundVariant,
    PigSoundVariant,
    ChickenSoundVariant,
    CowSoundVariant,
    TrimMaterial,
    TrimPattern,
}

impl ManagedRegistry {
    fn from_registry_id(registry_id: &str) -> Option<Self> {
        let normalized = registry_id.strip_prefix("minecraft:").unwrap_or(registry_id);
        match normalized {
            "wolf_variant" => Some(Self::WolfVariant),
            "cat_variant" => Some(Self::CatVariant),
            "pig_variant" => Some(Self::PigVariant),
            "cow_variant" => Some(Self::CowVariant),
            "chicken_variant" => Some(Self::ChickenVariant),
            "frog_variant" => Some(Self::FrogVariant),
            "zombie_nautilus_variant" => Some(Self::ZombieNautilusVariant),
            "wolf_sound_variant" => Some(Self::WolfSoundVariant),
            "cat_sound_variant" => Some(Self::CatSoundVariant),
            "pig_sound_variant" => Some(Self::PigSoundVariant),
            "chicken_sound_variant" => Some(Self::ChickenSoundVariant),
            "cow_sound_variant" => Some(Self::CowSoundVariant),
            "trim_material" => Some(Self::TrimMaterial),
            "trim_pattern" => Some(Self::TrimPattern),
            _ => None,
        }
    }
}

/// Translate `s2c_767::REGISTRY_DATA` payloads whose NBT schemas changed in Sunrise 26.3 (`777`).
///
/// Registries not strictly affected by 767 -> 777 schema drift are returned verbatim.
pub fn translate_registry_data_767_to_777(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let registry_id = r.string(32767)?;
    let Some(kind) = ManagedRegistry::from_registry_id(&registry_id) else {
        return Ok(payload.to_vec());
    };

    let count = r.count(65536)?;
    let mut w = Writer::with_capacity(payload.len() + count * 32);
    w.string(&registry_id);
    w.varint(count as i32);

    for _ in 0..count {
        let entry_id = r.string(32767)?;
        let has_data = r.bool()?;
        w.string(&entry_id);
        if !has_data {
            w.bool(false);
            continue;
        }

        let nbt = read_nbt_value(&mut r)?;
        let map = match nbt {
            NbtValue::Compound(map) => map,
            _ => BTreeMap::new(),
        };

        match translate_entry(kind, &entry_id, map) {
            Some(translated) => {
                w.bool(true);
                write_nbt_value(&mut w, &NbtValue::Compound(translated));
            }
            None => {
                w.bool(false);
            }
        }
    }

    Ok(w.data)
}

/// Translate a single entry's NBT compound.
///
/// Returning `None` signals `has_data = false` (resolve from Sunrise's built-in 26.3 pack).
fn translate_entry(
    kind: ManagedRegistry,
    entry_id: &str,
    map: BTreeMap<String, NbtValue>,
) -> Option<BTreeMap<String, NbtValue>> {
    match kind {
        ManagedRegistry::WolfVariant => translate_wolf_variant(entry_id, map),
        ManagedRegistry::CatVariant => translate_simple_baby_variant(
            entry_id,
            map,
            VANILLA_CAT_VARIANTS,
            None,
            "minecraft:entity/cat/tabby",
        ),
        ManagedRegistry::PigVariant => translate_simple_baby_variant(
            entry_id,
            map,
            VANILLA_FARM_VARIANTS,
            Some(&["normal", "cold"]),
            "minecraft:entity/pig/pig_temperate",
        ),
        ManagedRegistry::CowVariant => translate_simple_baby_variant(
            entry_id,
            map,
            VANILLA_FARM_VARIANTS,
            Some(&["normal", "cold", "warm"]),
            "minecraft:entity/cow/cow_temperate",
        ),
        ManagedRegistry::ChickenVariant => translate_simple_baby_variant(
            entry_id,
            map,
            VANILLA_FARM_VARIANTS,
            Some(&["normal", "cold"]),
            "minecraft:entity/chicken/chicken_temperate",
        ),
        ManagedRegistry::FrogVariant => translate_single_asset_variant(
            entry_id,
            map,
            VANILLA_FROG_VARIANTS,
            None,
            "minecraft:entity/frog/temperate_frog",
        ),
        ManagedRegistry::ZombieNautilusVariant => translate_single_asset_variant(
            entry_id,
            map,
            VANILLA_ZOMBIE_NAUTILUS_VARIANTS,
            Some(&["normal", "warm"]),
            "minecraft:entity/nautilus/zombie_nautilus",
        ),
        ManagedRegistry::WolfSoundVariant => translate_paired_sound_variant(
            entry_id,
            map,
            VANILLA_WOLF_SOUND_VARIANTS,
            WOLF_SOUND_DEFAULTS,
        ),
        ManagedRegistry::CatSoundVariant => translate_paired_sound_variant(
            entry_id,
            map,
            VANILLA_CAT_SOUND_VARIANTS,
            CAT_SOUND_DEFAULTS,
        ),
        ManagedRegistry::PigSoundVariant => translate_paired_sound_variant(
            entry_id,
            map,
            VANILLA_PIG_SOUND_VARIANTS,
            PIG_SOUND_DEFAULTS,
        ),
        ManagedRegistry::ChickenSoundVariant => translate_paired_sound_variant(
            entry_id,
            map,
            VANILLA_CHICKEN_SOUND_VARIANTS,
            CHICKEN_SOUND_DEFAULTS,
        ),
        ManagedRegistry::CowSoundVariant => translate_flat_sound_variant(
            entry_id,
            map,
            VANILLA_COW_SOUND_VARIANTS,
            COW_SOUND_DEFAULTS,
        ),
        ManagedRegistry::TrimMaterial => translate_trim_material(entry_id, map),
        ManagedRegistry::TrimPattern => translate_trim_pattern(entry_id, map),
    }
}

fn translate_wolf_variant(
    entry_id: &str,
    mut map: BTreeMap<String, NbtValue>,
) -> Option<BTreeMap<String, NbtValue>> {
    let assets_valid = map.get("assets").is_some_and(is_valid_wolf_asset_info);
    let baby_assets_valid = map.get("baby_assets").is_some_and(is_valid_wolf_asset_info);
    if assets_valid && baby_assets_valid {
        return Some(map);
    }

    if is_builtin_vanilla_entry(entry_id, VANILLA_WOLF_VARIANTS) {
        return None;
    }

    let assets = if assets_valid {
        match map.get("assets") {
            Some(NbtValue::Compound(c)) => c.clone(),
            _ => unreachable!(),
        }
    } else {
        let mut c = BTreeMap::new();
        let wild = get_string(&map, "wild_texture")
            .unwrap_or("minecraft:entity/wolf/wolf")
            .to_owned();
        let tame = get_string(&map, "tame_texture")
            .unwrap_or("minecraft:entity/wolf/wolf_tame")
            .to_owned();
        let angry = get_string(&map, "angry_texture")
            .unwrap_or("minecraft:entity/wolf/wolf_angry")
            .to_owned();
        c.insert("wild".to_owned(), NbtValue::String(wild));
        c.insert("tame".to_owned(), NbtValue::String(tame));
        c.insert("angry".to_owned(), NbtValue::String(angry));
        c
    };

    if !assets_valid {
        map.insert("assets".to_owned(), NbtValue::Compound(assets.clone()));
    }
    if !baby_assets_valid {
        map.insert("baby_assets".to_owned(), NbtValue::Compound(assets));
    }
    Some(map)
}

fn is_valid_wolf_asset_info(val: &NbtValue) -> bool {
    let NbtValue::Compound(c) = val else {
        return false;
    };
    matches!(c.get("wild"), Some(NbtValue::String(_)))
        && matches!(c.get("tame"), Some(NbtValue::String(_)))
        && matches!(c.get("angry"), Some(NbtValue::String(_)))
}

fn translate_simple_baby_variant(
    entry_id: &str,
    mut map: BTreeMap<String, NbtValue>,
    vanilla_ids: &[&str],
    valid_models: Option<&[&str]>,
    default_asset: &str,
) -> Option<BTreeMap<String, NbtValue>> {
    let model_ok = is_valid_optional_model(&map, valid_models);
    let has_asset = matches!(map.get("asset_id"), Some(NbtValue::String(_)));
    let has_baby = matches!(map.get("baby_asset_id"), Some(NbtValue::String(_)));
    if model_ok && has_asset && has_baby {
        return Some(map);
    }

    if is_builtin_vanilla_entry(entry_id, vanilla_ids) {
        return None;
    }

    normalize_optional_model(&mut map, valid_models);
    let asset_id = get_string(&map, "asset_id")
        .or_else(|| get_string(&map, "texture"))
        .unwrap_or(default_asset)
        .to_owned();
    if !has_asset {
        map.insert("asset_id".to_owned(), NbtValue::String(asset_id.clone()));
    }
    if !has_baby {
        map.insert("baby_asset_id".to_owned(), NbtValue::String(asset_id));
    }
    Some(map)
}

fn translate_single_asset_variant(
    entry_id: &str,
    mut map: BTreeMap<String, NbtValue>,
    vanilla_ids: &[&str],
    valid_models: Option<&[&str]>,
    default_asset: &str,
) -> Option<BTreeMap<String, NbtValue>> {
    let model_ok = is_valid_optional_model(&map, valid_models);
    let has_asset = matches!(map.get("asset_id"), Some(NbtValue::String(_)));
    if model_ok && has_asset {
        return Some(map);
    }

    if is_builtin_vanilla_entry(entry_id, vanilla_ids) {
        return None;
    }

    normalize_optional_model(&mut map, valid_models);
    if !has_asset {
        let asset_id = get_string(&map, "texture")
            .unwrap_or(default_asset)
            .to_owned();
        map.insert("asset_id".to_owned(), NbtValue::String(asset_id));
    }
    Some(map)
}

fn translate_paired_sound_variant(
    entry_id: &str,
    mut map: BTreeMap<String, NbtValue>,
    vanilla_ids: &[&str],
    defaults: &[(&str, &str)],
) -> Option<BTreeMap<String, NbtValue>> {
    let adult_valid = map
        .get("adult_sounds")
        .is_some_and(|v| is_valid_sound_set(v, defaults));
    let baby_valid = map
        .get("baby_sounds")
        .is_some_and(|v| is_valid_sound_set(v, defaults));
    if adult_valid && baby_valid {
        return Some(map);
    }

    if is_builtin_vanilla_entry(entry_id, vanilla_ids) {
        return None;
    }

    let adult = build_sound_set(
        map.get("adult_sounds").and_then(as_compound),
        Some(&map),
        defaults,
    );
    let baby = build_sound_set(
        map.get("baby_sounds").and_then(as_compound),
        Some(&adult),
        defaults,
    );
    map.insert("adult_sounds".to_owned(), NbtValue::Compound(adult));
    map.insert("baby_sounds".to_owned(), NbtValue::Compound(baby));
    Some(map)
}

fn translate_flat_sound_variant(
    entry_id: &str,
    mut map: BTreeMap<String, NbtValue>,
    vanilla_ids: &[&str],
    defaults: &[(&str, &str)],
) -> Option<BTreeMap<String, NbtValue>> {
    let all_valid = defaults
        .iter()
        .all(|(k, _)| map.get(*k).is_some_and(is_valid_sound_holder));
    if all_valid {
        return Some(map);
    }

    if is_builtin_vanilla_entry(entry_id, vanilla_ids) {
        return None;
    }

    let nested_adult = map.get("adult_sounds").and_then(as_compound).cloned();
    for &(key, default_sound) in defaults {
        if map.get(key).is_some_and(is_valid_sound_holder) {
            continue;
        }
        let replacement = nested_adult
            .as_ref()
            .and_then(|c| c.get(key))
            .filter(|v| is_valid_sound_holder(v))
            .cloned()
            .unwrap_or_else(|| NbtValue::String(default_sound.to_owned()));
        map.insert(key.to_owned(), replacement);
    }
    Some(map)
}

fn translate_trim_material(
    entry_id: &str,
    mut map: BTreeMap<String, NbtValue>,
) -> Option<BTreeMap<String, NbtValue>> {
    let has_valid_palette_id = matches!(
        map.get("palette_id"),
        Some(NbtValue::String(s)) if is_valid_namespaced_identifier(s)
    );

    // For vanilla `minecraft:*` entries without an explicit `palette_id`, emit
    // `has_data = false` so Sunrise resolves them from its built-in trim_material files
    // (matching the exact 26.3 `minecraft:trim/<material>` palette paths).
    if !has_valid_palette_id && is_vanilla_identifier(entry_id) {
        return None;
    }

    if !has_valid_palette_id {
        let palette_id = map
            .get("asset_name")
            .and_then(|v| match v {
                NbtValue::String(s) => qualify_identifier(s),
                _ => None,
            })
            .or_else(|| qualify_identifier(entry_id))
            .unwrap_or_else(|| "minecraft:missing".to_owned());
        map.insert("palette_id".to_owned(), NbtValue::String(palette_id));
    }

    if !has_valid_description(&map) {
        map.insert("description".to_owned(), NbtValue::String(entry_id.to_owned()));
    }

    Some(map)
}

fn translate_trim_pattern(
    entry_id: &str,
    mut map: BTreeMap<String, NbtValue>,
) -> Option<BTreeMap<String, NbtValue>> {
    let has_valid_asset_id = matches!(
        map.get("asset_id"),
        Some(NbtValue::String(s)) if is_valid_namespaced_identifier(s)
    );
    let desc_ok = has_valid_description(&map);
    let decal_ok = match map.get("decal") {
        None | Some(NbtValue::Byte(_)) => true,
        Some(_) => false,
    };

    if has_valid_asset_id && desc_ok && decal_ok {
        return Some(map);
    }

    if !has_valid_asset_id && is_vanilla_identifier(entry_id) {
        return None;
    }

    if !has_valid_asset_id {
        let asset_id = map
            .get("asset_id")
            .and_then(|v| match v {
                NbtValue::String(s) => qualify_identifier(s),
                _ => None,
            })
            .or_else(|| qualify_identifier(entry_id))
            .unwrap_or_else(|| "minecraft:missing".to_owned());
        map.insert("asset_id".to_owned(), NbtValue::String(asset_id));
    }

    if !desc_ok {
        map.insert("description".to_owned(), NbtValue::String(entry_id.to_owned()));
    }

    if !decal_ok {
        match map.get("decal") {
            Some(NbtValue::Int(v)) => {
                map.insert("decal".to_owned(), NbtValue::Byte(i8::from(*v != 0)));
            }
            Some(NbtValue::Short(v)) => {
                map.insert("decal".to_owned(), NbtValue::Byte(i8::from(*v != 0)));
            }
            Some(NbtValue::Long(v)) => {
                map.insert("decal".to_owned(), NbtValue::Byte(i8::from(*v != 0)));
            }
            Some(NbtValue::String(s)) if s.eq_ignore_ascii_case("true") || s == "1" => {
                map.insert("decal".to_owned(), NbtValue::Byte(1));
            }
            Some(NbtValue::String(s)) if s.eq_ignore_ascii_case("false") || s == "0" => {
                map.insert("decal".to_owned(), NbtValue::Byte(0));
            }
            _ => {
                map.remove("decal");
            }
        }
    }

    Some(map)
}

fn is_valid_optional_model(
    map: &BTreeMap<String, NbtValue>,
    valid_models: Option<&[&str]>,
) -> bool {
    let Some(allowed) = valid_models else {
        return true;
    };
    match map.get("model") {
        None => true,
        Some(NbtValue::String(s)) => allowed.contains(&s.as_str()),
        Some(_) => false,
    }
}

fn normalize_optional_model(
    map: &mut BTreeMap<String, NbtValue>,
    valid_models: Option<&[&str]>,
) {
    if !is_valid_optional_model(map, valid_models) {
        map.remove("model");
    }
}

fn is_valid_sound_holder(val: &NbtValue) -> bool {
    match val {
        NbtValue::String(_) => true,
        NbtValue::Compound(c) => matches!(c.get("sound_id"), Some(NbtValue::String(_))),
        _ => false,
    }
}

fn is_valid_sound_set(val: &NbtValue, defaults: &[(&str, &str)]) -> bool {
    let NbtValue::Compound(c) = val else {
        return false;
    };
    defaults
        .iter()
        .all(|(k, _)| c.get(*k).is_some_and(is_valid_sound_holder))
}

fn build_sound_set(
    primary: Option<&BTreeMap<String, NbtValue>>,
    fallback: Option<&BTreeMap<String, NbtValue>>,
    defaults: &[(&str, &str)],
) -> BTreeMap<String, NbtValue> {
    let mut out = primary.cloned().unwrap_or_default();
    for &(key, default_sound) in defaults {
        if out.get(key).is_some_and(is_valid_sound_holder) {
            continue;
        }
        let val = fallback
            .and_then(|fb| fb.get(key))
            .filter(|v| is_valid_sound_holder(v))
            .cloned()
            .unwrap_or_else(|| NbtValue::String(default_sound.to_owned()));
        out.insert(key.to_owned(), val);
    }
    out
}

fn get_string<'a>(map: &'a BTreeMap<String, NbtValue>, key: &str) -> Option<&'a str> {
    match map.get(key) {
        Some(NbtValue::String(s)) => Some(s.as_str()),
        _ => None,
    }
}

fn as_compound(val: &NbtValue) -> Option<&BTreeMap<String, NbtValue>> {
    match val {
        NbtValue::Compound(c) => Some(c),
        _ => None,
    }
}

fn has_valid_description(map: &BTreeMap<String, NbtValue>) -> bool {
    matches!(
        map.get("description"),
        Some(NbtValue::String(_) | NbtValue::Compound(_) | NbtValue::List(_))
    )
}

fn is_builtin_vanilla_entry(entry_id: &str, allowlist: &[&str]) -> bool {
    let path = match entry_id.split_once(':') {
        Some(("minecraft", path)) => path,
        Some(_) => return false,
        None => entry_id,
    };
    allowlist.contains(&path)
}

fn is_vanilla_identifier(id: &str) -> bool {
    id.starts_with("minecraft:") || !id.contains(':')
}

fn is_valid_namespace(ns: &str) -> bool {
    !ns.is_empty()
        && ns
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'.'))
}

fn is_valid_path(path: &str) -> bool {
    !path.is_empty()
        && path
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'.' | b'/'))
}

fn is_valid_namespaced_identifier(s: &str) -> bool {
    match s.split_once(':') {
        Some((ns, path)) => is_valid_namespace(ns) && is_valid_path(path),
        None => false,
    }
}

fn qualify_identifier(raw: &str) -> Option<String> {
    if let Some((ns, path)) = raw.split_once(':') {
        if is_valid_namespace(ns) && is_valid_path(path) {
            Some(format!("{ns}:{path}"))
        } else {
            None
        }
    } else if is_valid_path(raw) {
        Some(format!("minecraft:{raw}"))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_registry_packet(
        registry_id: &str,
        entries: Vec<(&str, Option<NbtValue>)>,
    ) -> Vec<u8> {
        let mut w = Writer::new();
        w.string(registry_id);
        w.varint(entries.len() as i32);
        for (id, nbt) in entries {
            w.string(id);
            match nbt {
                Some(val) => {
                    w.bool(true);
                    write_nbt_value(&mut w, &val);
                }
                None => w.bool(false),
            }
        }
        w.data
    }

    fn parse_registry_packet(bytes: &[u8]) -> (String, Vec<(String, Option<NbtValue>)>) {
        let mut r = Reader::new(bytes);
        let reg_id = r.string(32767).unwrap();
        let count = r.count(65536).unwrap();
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            let id = r.string(32767).unwrap();
            let has_data = r.bool().unwrap();
            let nbt = if has_data {
                Some(read_nbt_value(&mut r).unwrap())
            } else {
                None
            };
            entries.push((id, nbt));
        }
        assert_eq!(r.remaining(), 0);
        (reg_id, entries)
    }

    fn compound(pairs: Vec<(&str, NbtValue)>) -> NbtValue {
        let mut map = BTreeMap::new();
        for (k, v) in pairs {
            map.insert(k.to_owned(), v);
        }
        NbtValue::Compound(map)
    }

    fn nbt_str(s: &str) -> NbtValue {
        NbtValue::String(s.to_owned())
    }

    #[test]
    fn translates_vanilla_modded_and_custom_wolf_variants() {
        let vanilla_ashen = compound(vec![
            ("wild_texture", nbt_str("minecraft:entity/wolf/wolf_ashen")),
            ("tame_texture", nbt_str("minecraft:entity/wolf/wolf_ashen_tame")),
            ("angry_texture", nbt_str("minecraft:entity/wolf/wolf_ashen_angry")),
            ("biomes", nbt_str("minecraft:snowy_taiga")),
        ]);
        let modded_timber = compound(vec![
            ("wild_texture", nbt_str("mymod:entity/wolf/timber")),
            ("tame_texture", nbt_str("mymod:entity/wolf/timber_tame")),
            ("angry_texture", nbt_str("mymod:entity/wolf/timber_angry")),
        ]);
        // Custom entry under `minecraft:` namespace that is NOT in 26.3's built-in wolf table
        // must NOT emit has_data = false (would fail with `not in the client's known pack`).
        let custom_mc_wolf = compound(vec![
            ("wild_texture", nbt_str("minecraft:entity/wolf/custom")),
        ]);
        let already_26_3 = compound(vec![
            (
                "assets",
                compound(vec![
                    ("wild", nbt_str("mymod:entity/wolf/v2")),
                    ("tame", nbt_str("mymod:entity/wolf/v2_tame")),
                    ("angry", nbt_str("mymod:entity/wolf/v2_angry")),
                ]),
            ),
            (
                "baby_assets",
                compound(vec![
                    ("wild", nbt_str("mymod:entity/wolf/v2_baby")),
                    ("tame", nbt_str("mymod:entity/wolf/v2_baby_tame")),
                    ("angry", nbt_str("mymod:entity/wolf/v2_baby_angry")),
                ]),
            ),
        ]);

        let raw = build_registry_packet(
            "minecraft:wolf_variant",
            vec![
                ("minecraft:ashen", Some(vanilla_ashen)),
                ("mymod:timber", Some(modded_timber)),
                ("minecraft:custom_wolf", Some(custom_mc_wolf)),
                ("mymod:v2", Some(already_26_3.clone())),
            ],
        );

        let out = translate_registry_data_767_to_777(&raw).unwrap();
        let (reg_id, entries) = parse_registry_packet(&out);
        assert_eq!(reg_id, "minecraft:wolf_variant");
        assert_eq!(entries.len(), 4);

        // 1. Vanilla built-in -> has_data = false
        assert_eq!(entries[0].0, "minecraft:ashen");
        assert_eq!(entries[0].1, None);

        // 2. Modded -> assets + mirrored baby_assets
        assert_eq!(entries[1].0, "mymod:timber");
        let NbtValue::Compound(timber) = entries[1].1.as_ref().unwrap() else {
            panic!("expected compound");
        };
        assert!(is_valid_wolf_asset_info(timber.get("assets").unwrap()));
        assert_eq!(timber.get("assets"), timber.get("baby_assets"));
        let NbtValue::Compound(assets) = timber.get("assets").unwrap() else {
            panic!("expected assets compound");
        };
        assert_eq!(assets.get("wild"), Some(&nbt_str("mymod:entity/wolf/timber")));
        assert_eq!(assets.get("tame"), Some(&nbt_str("mymod:entity/wolf/timber_tame")));
        assert_eq!(assets.get("angry"), Some(&nbt_str("mymod:entity/wolf/timber_angry")));

        // 3. Non-built-in `minecraft:` entry -> translated with safe defaults for missing fields
        assert_eq!(entries[2].0, "minecraft:custom_wolf");
        let NbtValue::Compound(custom) = entries[2].1.as_ref().unwrap() else {
            panic!("expected compound");
        };
        assert!(is_valid_wolf_asset_info(custom.get("assets").unwrap()));
        assert!(is_valid_wolf_asset_info(custom.get("baby_assets").unwrap()));
        let NbtValue::Compound(c_assets) = custom.get("assets").unwrap() else {
            panic!("expected assets compound");
        };
        assert_eq!(c_assets.get("wild"), Some(&nbt_str("minecraft:entity/wolf/custom")));
        assert_eq!(c_assets.get("tame"), Some(&nbt_str("minecraft:entity/wolf/wolf_tame")));
        assert_eq!(c_assets.get("angry"), Some(&nbt_str("minecraft:entity/wolf/wolf_angry")));

        // 4. Already 26.3 -> preserved verbatim
        assert_eq!(entries[3].0, "mymod:v2");
        assert_eq!(entries[3].1.as_ref(), Some(&already_26_3));
    }

    #[test]
    fn translates_cat_pig_cow_chicken_frog_and_zombie_nautilus_variants() {
        // Cat: vanilla -> None, modded with legacy `texture` -> asset_id + baby_asset_id
        let cat_raw = build_registry_packet(
            "minecraft:cat_variant",
            vec![
                ("minecraft:tabby", Some(compound(vec![("texture", nbt_str("minecraft:entity/cat/tabby"))]))),
                ("mymod:lynx", Some(compound(vec![("texture", nbt_str("mymod:entity/cat/lynx"))]))),
            ],
        );
        let (_, cats) = parse_registry_packet(&translate_registry_data_767_to_777(&cat_raw).unwrap());
        assert_eq!(cats[0].1, None);
        let NbtValue::Compound(lynx) = cats[1].1.as_ref().unwrap() else { panic!() };
        assert_eq!(lynx.get("asset_id"), Some(&nbt_str("mymod:entity/cat/lynx")));
        assert_eq!(lynx.get("baby_asset_id"), Some(&nbt_str("mymod:entity/cat/lynx")));

        // Pig: vanilla -> None, modded with unrecognized model and missing baby_asset_id -> normalized
        let pig_raw = build_registry_packet(
            "minecraft:pig_variant",
            vec![
                ("minecraft:temperate", Some(compound(vec![("asset_id", nbt_str("minecraft:entity/pig/pig_temperate"))]))),
                (
                    "mymod:boar",
                    Some(compound(vec![
                        ("model", nbt_str("warm")), // invalid for PigModelType (only normal|cold)
                        ("asset_id", nbt_str("mymod:entity/pig/boar")),
                    ])),
                ),
            ],
        );
        let (_, pigs) = parse_registry_packet(&translate_registry_data_767_to_777(&pig_raw).unwrap());
        assert_eq!(pigs[0].1, None);
        let NbtValue::Compound(boar) = pigs[1].1.as_ref().unwrap() else { panic!() };
        assert_eq!(boar.get("model"), None);
        assert_eq!(boar.get("asset_id"), Some(&nbt_str("mymod:entity/pig/boar")));
        assert_eq!(boar.get("baby_asset_id"), Some(&nbt_str("mymod:entity/pig/boar")));

        // Cow: preserves valid `warm` model, mirrors baby_asset_id
        let cow_raw = build_registry_packet(
            "minecraft:cow_variant",
            vec![
                ("minecraft:warm", Some(compound(vec![("model", nbt_str("warm")), ("asset_id", nbt_str("minecraft:entity/cow/cow_warm"))]))),
                (
                    "mymod:yak",
                    Some(compound(vec![
                        ("model", nbt_str("warm")),
                        ("asset_id", nbt_str("mymod:entity/cow/yak")),
                    ])),
                ),
            ],
        );
        let (_, cows) = parse_registry_packet(&translate_registry_data_767_to_777(&cow_raw).unwrap());
        assert_eq!(cows[0].1, None);
        let NbtValue::Compound(yak) = cows[1].1.as_ref().unwrap() else { panic!() };
        assert_eq!(yak.get("model"), Some(&nbt_str("warm")));
        assert_eq!(yak.get("baby_asset_id"), Some(&nbt_str("mymod:entity/cow/yak")));

        // Chicken: vanilla -> None, modded with `cold` model preserved
        let chicken_raw = build_registry_packet(
            "minecraft:chicken_variant",
            vec![
                ("minecraft:cold", Some(compound(vec![("asset_id", nbt_str("minecraft:entity/chicken/chicken_cold"))]))),
                (
                    "mymod:pheasant",
                    Some(compound(vec![
                        ("model", nbt_str("cold")),
                        ("asset_id", nbt_str("mymod:entity/chicken/pheasant")),
                    ])),
                ),
            ],
        );
        let (_, chickens) =
            parse_registry_packet(&translate_registry_data_767_to_777(&chicken_raw).unwrap());
        assert_eq!(chickens[0].1, None);
        let NbtValue::Compound(pheasant) = chickens[1].1.as_ref().unwrap() else { panic!() };
        assert_eq!(pheasant.get("model"), Some(&nbt_str("cold")));
        assert_eq!(pheasant.get("baby_asset_id"), Some(&nbt_str("mymod:entity/chicken/pheasant")));

        // Frog: legacy `texture` -> `asset_id`
        let frog_raw = build_registry_packet(
            "minecraft:frog_variant",
            vec![
                ("minecraft:warm", Some(compound(vec![("texture", nbt_str("minecraft:entity/frog/warm_frog"))]))),
                ("mymod:poison", Some(compound(vec![("texture", nbt_str("mymod:entity/frog/poison"))]))),
            ],
        );
        let (_, frogs) = parse_registry_packet(&translate_registry_data_767_to_777(&frog_raw).unwrap());
        assert_eq!(frogs[0].1, None);
        let NbtValue::Compound(poison) = frogs[1].1.as_ref().unwrap() else { panic!() };
        assert_eq!(poison.get("asset_id"), Some(&nbt_str("mymod:entity/frog/poison")));

        // Zombie nautilus: invalid model stripped, `texture` mapped to `asset_id`
        let zn_raw = build_registry_packet(
            "minecraft:zombie_nautilus_variant",
            vec![
                ("minecraft:temperate", Some(compound(vec![("texture", nbt_str("minecraft:entity/nautilus/zombie_nautilus"))]))),
                (
                    "mymod:coral",
                    Some(compound(vec![
                        ("model", nbt_str("cold")), // invalid for ZombieNautilusModelType (normal|warm)
                        ("texture", nbt_str("mymod:entity/nautilus/coral")),
                    ])),
                ),
            ],
        );
        let (_, zns) = parse_registry_packet(&translate_registry_data_767_to_777(&zn_raw).unwrap());
        assert_eq!(zns[0].1, None);
        let NbtValue::Compound(coral) = zns[1].1.as_ref().unwrap() else { panic!() };
        assert_eq!(coral.get("model"), None);
        assert_eq!(coral.get("asset_id"), Some(&nbt_str("mymod:entity/nautilus/coral")));
    }

    #[test]
    fn translates_all_five_sound_variant_registries() {
        // Wolf sound variant: vanilla -> None; modded flat -> wrapped adult_sounds + baby_sounds
        let wolf_raw = build_registry_packet(
            "minecraft:wolf_sound_variant",
            vec![
                ("minecraft:classic", Some(compound(vec![("ambient_sound", nbt_str("minecraft:entity.wolf.ambient"))]))),
                (
                    "mymod:husky",
                    Some(compound(vec![
                        ("ambient_sound", nbt_str("mymod:wolf.husky.ambient")),
                        (
                            "hurt_sound",
                            compound(vec![("sound_id", nbt_str("mymod:wolf.husky.hurt"))]),
                        ),
                    ])),
                ),
            ],
        );
        let (_, wolves) =
            parse_registry_packet(&translate_registry_data_767_to_777(&wolf_raw).unwrap());
        assert_eq!(wolves[0].1, None);
        let NbtValue::Compound(husky) = wolves[1].1.as_ref().unwrap() else { panic!() };
        assert!(is_valid_sound_set(husky.get("adult_sounds").unwrap(), WOLF_SOUND_DEFAULTS));
        assert!(is_valid_sound_set(husky.get("baby_sounds").unwrap(), WOLF_SOUND_DEFAULTS));
        let NbtValue::Compound(adult) = husky.get("adult_sounds").unwrap() else { panic!() };
        assert_eq!(adult.get("ambient_sound"), Some(&nbt_str("mymod:wolf.husky.ambient")));
        assert_eq!(
            adult.get("hurt_sound"),
            Some(&compound(vec![("sound_id", nbt_str("mymod:wolf.husky.hurt"))]))
        );
        assert_eq!(adult.get("step_sound"), Some(&nbt_str("minecraft:entity.wolf.step")));

        // Cat, Pig, Chicken paired sound variants
        for (reg_id, vanilla_id, modded_id, defaults) in [
            ("minecraft:cat_sound_variant", "minecraft:royal", "mymod:meow", CAT_SOUND_DEFAULTS),
            ("minecraft:pig_sound_variant", "minecraft:big", "mymod:oink", PIG_SOUND_DEFAULTS),
            (
                "minecraft:chicken_sound_variant",
                "minecraft:picky",
                "mymod:cluck",
                CHICKEN_SOUND_DEFAULTS,
            ),
        ] {
            let raw = build_registry_packet(
                reg_id,
                vec![
                    (vanilla_id, Some(compound(vec![]))),
                    (modded_id, Some(compound(vec![("ambient_sound", nbt_str("mymod:custom.ambient"))]))),
                ],
            );
            let (_, items) =
                parse_registry_packet(&translate_registry_data_767_to_777(&raw).unwrap());
            assert_eq!(items[0].1, None, "expected vanilla {vanilla_id} -> None");
            let NbtValue::Compound(modded) = items[1].1.as_ref().unwrap() else { panic!() };
            assert!(is_valid_sound_set(modded.get("adult_sounds").unwrap(), defaults));
            assert!(is_valid_sound_set(modded.get("baby_sounds").unwrap(), defaults));
        }

        // Cow sound variant (flat schema in Sunrise 26.3)
        let cow_raw = build_registry_packet(
            "minecraft:cow_sound_variant",
            vec![
                ("minecraft:moody", Some(compound(vec![]))),
                ("mymod:moo", Some(compound(vec![("ambient_sound", nbt_str("mymod:cow.moo"))]))),
            ],
        );
        let (_, cows) = parse_registry_packet(&translate_registry_data_767_to_777(&cow_raw).unwrap());
        assert_eq!(cows[0].1, None);
        let NbtValue::Compound(moo) = cows[1].1.as_ref().unwrap() else { panic!() };
        assert_eq!(moo.get("ambient_sound"), Some(&nbt_str("mymod:cow.moo")));
        assert_eq!(moo.get("hurt_sound"), Some(&nbt_str("minecraft:entity.cow.hurt")));
        assert_eq!(moo.get("death_sound"), Some(&nbt_str("minecraft:entity.cow.death")));
        assert_eq!(moo.get("step_sound"), Some(&nbt_str("minecraft:entity.cow.step")));
    }

    #[test]
    fn translates_trim_pattern_and_preserves_valid_entries() {
        let already_valid = compound(vec![
            ("asset_id", nbt_str("mymod:spiral")),
            ("description", nbt_str("Spiral Pattern")),
            ("decal", NbtValue::Byte(1)),
        ]);
        let raw = build_registry_packet(
            "minecraft:trim_pattern",
            vec![
                (
                    "minecraft:coast",
                    Some(compound(vec![
                        ("asset_id", nbt_str("coast")), // unnamespaced legacy
                        ("description", nbt_str("Coast")),
                    ])),
                ),
                (
                    "mymod:zig",
                    Some(compound(vec![
                        ("asset_id", nbt_str("zig")),
                        ("decal", nbt_str("true")), // non-byte decal normalized to Byte(1)
                    ])),
                ),
                ("mymod:spiral", Some(already_valid.clone())),
            ],
        );

        let out = translate_registry_data_767_to_777(&raw).unwrap();
        let (_, entries) = parse_registry_packet(&out);
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].1, None);

        let NbtValue::Compound(zig) = entries[1].1.as_ref().unwrap() else { panic!() };
        assert_eq!(zig.get("asset_id"), Some(&nbt_str("minecraft:zig")));
        assert_eq!(zig.get("description"), Some(&nbt_str("mymod:zig")));
        assert_eq!(zig.get("decal"), Some(&NbtValue::Byte(1)));

        assert_eq!(entries[2].1.as_ref(), Some(&already_valid));
    }

    #[test]
    fn leaves_unaffected_registries_untouched() {
        let raw = build_registry_packet(
            "minecraft:worldgen/biome",
            vec![("minecraft:plains", None)],
        );
        let out = translate_registry_data_767_to_777(&raw).unwrap();
        assert_eq!(out, raw);
    }
}
