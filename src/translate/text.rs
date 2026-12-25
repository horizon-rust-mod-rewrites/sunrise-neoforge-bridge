//! `767 -> 777` Minecraft text component and style NBT rewriter.
//!
//! Rewrites NeoForge `1.21.1` (protocol `767`) text component NBT trees into canonical
//! Sunrise `26.3` (protocol `777`) format that passes `TrustedComponent` and
//! `TrustedStyle` validation (`sunrise-world/src/component_value/source.rs`).
//!
//! Because [`crate::wire::write_nbt_value`] encodes a list's element tag from its first
//! element and emits `TAG_End` for [`NbtValue::End`], this module also homogenizes list
//! element tags (`extra`, `with`, root lists, `lore`, `shadow_color`, book pages, etc.)
//! and strips or replaces `NbtValue::End` so wire serialization can never corrupt NBT.

use std::collections::BTreeMap;
use std::net::Ipv6Addr;

use crate::wire::{read_nbt_value, write_nbt_value, NbtValue, Reader, WireResult, Writer};

/// Maximum recursion depth matching [`crate::wire`]'s NBT depth bound.
const MAX_REWRITE_DEPTH: usize = 512;

/// Exact named `TextColor` values (`sunrise-core/src/text.rs::CHAT_COLORS`).
/// Note: `"reset"` is intentionally excluded because `source.rs` rejects it.
const NAMED_COLORS: &[&str] = &[
    "black",
    "dark_blue",
    "dark_green",
    "dark_aqua",
    "dark_red",
    "dark_purple",
    "gold",
    "gray",
    "dark_gray",
    "blue",
    "green",
    "aqua",
    "red",
    "light_purple",
    "yellow",
    "white",
];

/// Valid `DyeColor` enum values (`source.rs::validate_codec_limits`).
const DYE_COLORS: &[&str] = &[
    "white",
    "orange",
    "magenta",
    "light_blue",
    "yellow",
    "lime",
    "pink",
    "gray",
    "light_gray",
    "cyan",
    "purple",
    "blue",
    "brown",
    "green",
    "red",
    "black",
];

/// Built-in persistent data component IDs for Sunrise 26.3 (`777`), derived from
/// `sunrise-world/src/component_value/component.rs::NAMES` minus the three transient
/// types (`creative_slot_lock`, `additional_trade_cost`, `map_post_processing`).
const BUILTIN_PERSISTENT_COMPONENTS: &[&str] = &[
    "minecraft:custom_data",
    "minecraft:max_stack_size",
    "minecraft:max_damage",
    "minecraft:damage",
    "minecraft:unbreakable",
    "minecraft:use_effects",
    "minecraft:custom_name",
    "minecraft:minimum_attack_charge",
    "minecraft:damage_type",
    "minecraft:item_name",
    "minecraft:item_model",
    "minecraft:lore",
    "minecraft:rarity",
    "minecraft:enchantments",
    "minecraft:can_place_on",
    "minecraft:can_break",
    "minecraft:attribute_modifiers",
    "minecraft:custom_model_data",
    "minecraft:tooltip_display",
    "minecraft:repair_cost",
    "minecraft:enchantment_glint_override",
    "minecraft:intangible_projectile",
    "minecraft:food",
    "minecraft:consumable",
    "minecraft:use_remainder",
    "minecraft:use_cooldown",
    "minecraft:damage_resistant",
    "minecraft:tool",
    "minecraft:weapon",
    "minecraft:attack_range",
    "minecraft:enchantable",
    "minecraft:equippable",
    "minecraft:repairable",
    "minecraft:glider",
    "minecraft:tooltip_style",
    "minecraft:death_protection",
    "minecraft:blocks_attacks",
    "minecraft:piercing_weapon",
    "minecraft:kinetic_weapon",
    "minecraft:attack_animation",
    "minecraft:interact_animation",
    "minecraft:block_transformer",
    "minecraft:villager_food",
    "minecraft:stored_enchantments",
    "minecraft:dye",
    "minecraft:dyed_color",
    "minecraft:map_id",
    "minecraft:map_decorations",
    "minecraft:charged_projectiles",
    "minecraft:bundle_contents",
    "minecraft:potion_contents",
    "minecraft:potion_duration_scale",
    "minecraft:suspicious_stew_effects",
    "minecraft:writable_book_content",
    "minecraft:written_book_content",
    "minecraft:trim",
    "minecraft:debug_stick_state",
    "minecraft:entity_data",
    "minecraft:bucket_entity_data",
    "minecraft:block_entity_data",
    "minecraft:instrument",
    "minecraft:provides_trim_material",
    "minecraft:ominous_bottle_amplifier",
    "minecraft:jukebox_playable",
    "minecraft:provides_banner_patterns",
    "minecraft:recipes",
    "minecraft:lodestone_tracker",
    "minecraft:firework_explosion",
    "minecraft:fireworks",
    "minecraft:profile",
    "minecraft:note_block_sound",
    "minecraft:banner_patterns",
    "minecraft:base_color",
    "minecraft:pot_decorations",
    "minecraft:container",
    "minecraft:block_state",
    "minecraft:bees",
    "minecraft:sulfur_cube_content",
    "minecraft:lock",
    "minecraft:container_loot",
    "minecraft:break_sound",
    "minecraft:compostable",
    "minecraft:cooking_fuel",
    "minecraft:brewing_fuel",
    "minecraft:mob_visibility",
    "minecraft:villager/variant",
    "minecraft:wolf/variant",
    "minecraft:wolf/sound_variant",
    "minecraft:wolf/collar",
    "minecraft:fox/variant",
    "minecraft:salmon/size",
    "minecraft:parrot/variant",
    "minecraft:tropical_fish/pattern",
    "minecraft:tropical_fish/base_color",
    "minecraft:tropical_fish/pattern_color",
    "minecraft:mooshroom/variant",
    "minecraft:rabbit/variant",
    "minecraft:pig/variant",
    "minecraft:pig/sound_variant",
    "minecraft:cow/variant",
    "minecraft:cow/sound_variant",
    "minecraft:chicken/variant",
    "minecraft:chicken/sound_variant",
    "minecraft:zombie_nautilus/variant",
    "minecraft:frog/variant",
    "minecraft:horse/variant",
    "minecraft:painting/variant",
    "minecraft:llama/variant",
    "minecraft:axolotl/variant",
    "minecraft:cat/variant",
    "minecraft:cat/sound_variant",
    "minecraft:cat/collar",
    "minecraft:sheep/color",
    "minecraft:shulker/color",
    "minecraft:provides_pottery_pattern",
    "minecraft:sign_text_front",
    "minecraft:sign_text_back",
    "minecraft:waxed",
    "minecraft:cushion/color",
];

const INLINE_DIALOG_TYPES: &[&str] = &[
    "minecraft:notice",
    "minecraft:server_links",
    "minecraft:dialog_list",
    "minecraft:multi_action",
    "minecraft:confirmation",
];

const STYLE_BOOL_KEYS: &[&str] = &[
    "bold",
    "italic",
    "underlined",
    "strikethrough",
    "obfuscated",
];

/// Rewrite a `767` text component NBT value into a valid `777` `TrustedComponent` NBT value.
pub fn rewrite_text_component_nbt(val: NbtValue) -> NbtValue {
    rewrite_text_component(val, 0)
}

/// Rewrite a `767` style NBT value into a valid `777` `TrustedStyle` compound.
///
/// Non-compound inputs become an empty compound because `Style.Serializer.CODEC`
/// requires a map root.
#[allow(dead_code)]
pub fn rewrite_text_style_nbt(val: NbtValue) -> NbtValue {
    match val {
        NbtValue::Compound(mut map) => {
            rewrite_style_fields(&mut map, 0);
            let mut out = BTreeMap::new();
            for key in [
                "color",
                "shadow_color",
                "bold",
                "italic",
                "underlined",
                "strikethrough",
                "obfuscated",
                "insertion",
                "font",
                "click_event",
                "hover_event",
            ] {
                if let Some(v) = map.remove(key) {
                    out.insert(key.to_owned(), v);
                }
            }
            NbtValue::Compound(out)
        }
        _ => NbtValue::Compound(BTreeMap::new()),
    }
}

/// Read one unnamed network NBT text component from `r`, rewrite it `767 -> 777`, and write it to `w`.
pub fn translate_text_component_767_to_777(r: &mut Reader<'_>, w: &mut Writer) -> WireResult<()> {
    let val = read_nbt_value(r)?;
    let rewritten = rewrite_text_component_nbt(val);
    write_nbt_value(w, &rewritten);
    Ok(())
}

/// Read a boolean-prefixed optional network NBT text component from `r`, rewrite it if present, and write to `w`.
#[allow(dead_code)]
pub fn translate_optional_text_component_767_to_777(
    r: &mut Reader<'_>,
    w: &mut Writer,
) -> WireResult<()> {
    let present = r.bool()?;
    w.bool(present);
    if present {
        translate_text_component_767_to_777(r, w)?;
    }
    Ok(())
}

/// Translate a standalone unnamed network NBT text component byte slice (`767 -> 777`).
pub fn translate_text_component_bytes(payload: &[u8]) -> WireResult<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::with_capacity(payload.len());
    translate_text_component_767_to_777(&mut r, &mut w)?;
    Ok(w.data)
}

fn rewrite_text_component(val: NbtValue, depth: usize) -> NbtValue {
    if depth > MAX_REWRITE_DEPTH {
        return NbtValue::String(String::new());
    }
    match val {
        NbtValue::String(s) => NbtValue::String(s),
        NbtValue::End => NbtValue::String(String::new()),
        NbtValue::List(items) => {
            if items.is_empty() {
                return NbtValue::String(String::new());
            }
            let rewritten: Vec<NbtValue> = items
                .into_iter()
                .map(|item| rewrite_text_component(item, depth + 1))
                .collect();
            NbtValue::List(normalize_text_list(rewritten, false))
        }
        NbtValue::Compound(map) => NbtValue::Compound(rewrite_text_compound(map, depth)),
        other => NbtValue::String(scalar_to_string(&other)),
    }
}

fn rewrite_text_compound(
    mut map: BTreeMap<String, NbtValue>,
    depth: usize,
) -> BTreeMap<String, NbtValue> {
    if depth > MAX_REWRITE_DEPTH {
        return empty_text_map();
    }
    // Never leave TAG_End inside a compound map (write_nbt_value would emit a compound terminator).
    map.retain(|_, v| !matches!(v, NbtValue::End));

    if let Some(kind_val) = map.get("type") {
        let valid = matches!(
            kind_val,
            NbtValue::String(s)
                if matches!(
                    s.as_str(),
                    "text" | "translatable" | "keybind" | "score" | "selector" | "nbt" | "object"
                )
        );
        if !valid {
            map.remove("type");
        }
    }

    // Coerce stringified/numeric booleans on style fields and `interpret`.
    rewrite_style_fields(&mut map, depth);
    coerce_bool_field(&mut map, "interpret");

    // Rewrite `extra`, dropping empty/invalid lists because source.rs rejects empty `extra`.
    if let Some(extra_val) = map.remove("extra") {
        if let NbtValue::List(items) = extra_val {
            if !items.is_empty() {
                let rewritten: Vec<NbtValue> = items
                    .into_iter()
                    .map(|item| rewrite_text_component(item, depth + 1))
                    .collect();
                let normalized = normalize_text_list(rewritten, false);
                if !normalized.is_empty() {
                    map.insert("extra".to_owned(), NbtValue::List(normalized));
                }
            }
        }
    }

    let kind = map
        .get("type")
        .and_then(|v| match v {
            NbtValue::String(s) => Some(s.as_str()),
            _ => None,
        })
        .or_else(|| {
            for candidate in [
                "text",
                "translatable",
                "keybind",
                "score",
                "selector",
                "nbt",
                "object",
            ] {
                let present = match candidate {
                    "translatable" => map.contains_key("translate"),
                    "object" => ["object", "sprite", "player"]
                        .iter()
                        .any(|k| map.contains_key(*k)),
                    _ => map.contains_key(candidate),
                };
                if present {
                    return Some(candidate);
                }
            }
            None
        })
        .map(str::to_owned);

    match kind.as_deref() {
        Some("text") => {
            let text_val = map
                .remove("text")
                .map(|v| coerce_to_string(v))
                .unwrap_or_default();
            map.insert("text".to_owned(), NbtValue::String(text_val));
        }
        Some("translatable") => {
            let translate_val = map
                .remove("translate")
                .map(|v| coerce_to_string(v))
                .unwrap_or_default();
            map.insert("translate".to_owned(), NbtValue::String(translate_val));

            if let Some(fb) = map.get("fallback") {
                if !matches!(fb, NbtValue::String(_)) {
                    map.remove("fallback");
                }
            }
            if let Some(with_val) = map.remove("with") {
                match with_val {
                    NbtValue::List(items) if !items.is_empty() => {
                        let rewritten: Vec<NbtValue> = items
                            .into_iter()
                            .map(|item| {
                                if is_nbt_number(&item) {
                                    item
                                } else {
                                    rewrite_text_component(item, depth + 1)
                                }
                            })
                            .collect();
                        let normalized = normalize_text_list(rewritten, true);
                        if !normalized.is_empty() {
                            map.insert("with".to_owned(), NbtValue::List(normalized));
                        }
                    }
                    arr @ (NbtValue::ByteArray(_)
                    | NbtValue::IntArray(_)
                    | NbtValue::LongArray(_)) => {
                        map.insert("with".to_owned(), arr);
                    }
                    _ => {}
                }
            }
        }
        Some("keybind") => {
            let kb = map
                .remove("keybind")
                .map(|v| coerce_to_string(v))
                .unwrap_or_default();
            map.insert("keybind".to_owned(), NbtValue::String(kb));
        }
        Some("score") => {
            let valid_score = match map.remove("score") {
                Some(NbtValue::Compound(mut score_map)) => {
                    let name = score_map.remove("name").map(coerce_to_string);
                    let objective = score_map.remove("objective").map(coerce_to_string);
                    match (name, objective) {
                        (Some(name), Some(objective)) => {
                            let mut out = BTreeMap::new();
                            out.insert("name".to_owned(), NbtValue::String(name));
                            out.insert("objective".to_owned(), NbtValue::String(objective));
                            Some(NbtValue::Compound(out))
                        }
                        _ => None,
                    }
                }
                _ => None,
            };
            if let Some(score) = valid_score {
                map.insert("score".to_owned(), score);
            } else {
                map.remove("type");
                map.insert("text".to_owned(), NbtValue::String(String::new()));
            }
        }
        Some("selector") => {
            let sel = map
                .remove("selector")
                .map(|v| coerce_to_string(v))
                .unwrap_or_default();
            map.insert("selector".to_owned(), NbtValue::String(sel));
            if let Some(sep) = map.remove("separator") {
                map.insert(
                    "separator".to_owned(),
                    rewrite_text_component(sep, depth + 1),
                );
            }
        }
        Some("nbt") => {
            let nbt_path = map
                .remove("nbt")
                .map(|v| coerce_to_string(v))
                .unwrap_or_default();
            map.insert("nbt".to_owned(), NbtValue::String(nbt_path));

            coerce_bool_field(&mut map, "plain");
            let interpret_true = matches!(map.get("interpret"), Some(NbtValue::Byte(1)));
            let plain_true = matches!(map.get("plain"), Some(NbtValue::Byte(1)));
            if interpret_true && plain_true {
                // source.rs rejects both enabled simultaneously.
                map.remove("plain");
            }

            if let Some(src) = map.get("source") {
                let valid = matches!(
                    src,
                    NbtValue::String(s) if matches!(s.as_str(), "entity" | "block" | "storage")
                );
                if !valid {
                    map.remove("source");
                }
            }
            let data_source = match map.get("source") {
                Some(NbtValue::String(s)) => s.clone(),
                _ if matches!(map.get("entity"), Some(NbtValue::String(_))) => "entity".to_owned(),
                _ if matches!(map.get("block"), Some(NbtValue::String(_))) => "block".to_owned(),
                _ => "storage".to_owned(),
            };
            let source_ok = match data_source.as_str() {
                "entity" => match map.remove("entity") {
                    Some(v) => {
                        map.insert("entity".to_owned(), NbtValue::String(coerce_to_string(v)));
                        true
                    }
                    None => false,
                },
                "block" => match map.remove("block") {
                    Some(v) => {
                        map.insert("block".to_owned(), NbtValue::String(coerce_to_string(v)));
                        true
                    }
                    None => false,
                },
                "storage" => match map.remove("storage") {
                    Some(NbtValue::String(s)) => {
                        if let Some(norm) = normalize_codec_identifier(&s, true) {
                            map.insert("storage".to_owned(), NbtValue::String(norm));
                            true
                        } else {
                            false
                        }
                    }
                    _ => false,
                },
                _ => false,
            };
            if !source_ok {
                map.remove("type");
                map.remove("source");
                map.insert("text".to_owned(), NbtValue::String(String::new()));
            }
            if let Some(sep) = map.remove("separator") {
                map.insert(
                    "separator".to_owned(),
                    rewrite_text_component(sep, depth + 1),
                );
            }
        }
        Some("object") => {
            let obj_kind = match map.get("object") {
                Some(NbtValue::String(s)) => Some(s.clone()),
                Some(_) => {
                    map.remove("object");
                    None
                }
                None => None,
            };
            let atlas_ok = |m: &mut BTreeMap<String, NbtValue>| -> bool {
                let Some(NbtValue::String(sprite)) = m.get("sprite") else {
                    return false;
                };
                let Some(norm_sprite) = normalize_codec_identifier(sprite, true) else {
                    return false;
                };
                m.insert("sprite".to_owned(), NbtValue::String(norm_sprite));
                if let Some(atlas) = m.remove("atlas") {
                    if let NbtValue::String(s) = atlas {
                        if let Some(norm_atlas) = normalize_codec_identifier(&s, true) {
                            m.insert("atlas".to_owned(), NbtValue::String(norm_atlas));
                        }
                    }
                }
                true
            };
            let player_ok = |m: &mut BTreeMap<String, NbtValue>| -> bool {
                let Some(profile) = m.remove("player") else {
                    return false;
                };
                let Some(clean_profile) = sanitize_profile(profile) else {
                    return false;
                };
                m.insert("player".to_owned(), clean_profile);
                coerce_bool_field(m, "hat");
                true
            };
            let ok = match obj_kind.as_deref() {
                Some("atlas") => atlas_ok(&mut map),
                Some("player") => player_ok(&mut map),
                Some(_) => false,
                None => atlas_ok(&mut map) || player_ok(&mut map),
            };
            if !ok {
                map.remove("type");
                map.remove("object");
                map.insert("text".to_owned(), NbtValue::String(String::new()));
            }
            if let Some(fb) = map.remove("fallback") {
                map.insert("fallback".to_owned(), rewrite_text_component(fb, depth + 1));
            }
        }
        None => {
            map.insert("text".to_owned(), NbtValue::String(String::new()));
        }
        Some(_) => {
            map.remove("type");
            map.insert("text".to_owned(), NbtValue::String(String::new()));
        }
    }

    sanitize_map_no_end(&mut map);
    map
}

fn rewrite_style_fields(map: &mut BTreeMap<String, NbtValue>, depth: usize) {
    // color: 16 named colors (not "reset") or normalized #RRGGBB.
    if let Some(color_val) = map.remove("color") {
        if let NbtValue::String(s) = color_val {
            if let Some(norm) = normalize_text_color(&s) {
                map.insert("color".to_owned(), NbtValue::String(norm));
            }
        }
    }

    // shadow_color: packed number, 4-element primitive array, or 4-element numeric list.
    if let Some(shadow_val) = map.remove("shadow_color") {
        if let Some(norm) = normalize_shadow_color(shadow_val) {
            map.insert("shadow_color".to_owned(), norm);
        }
    }

    for key in STYLE_BOOL_KEYS {
        coerce_bool_field(map, key);
    }

    // insertion: strict string.
    if let Some(ins) = map.get("insertion") {
        if !matches!(ins, NbtValue::String(_)) {
            map.remove("insertion");
        }
    }

    // font: codec identifier allowing empty path (e.g. "..:").
    if let Some(font_val) = map.remove("font") {
        if let NbtValue::String(s) = font_val {
            if let Some(norm) = normalize_codec_identifier(&s, true) {
                map.insert("font".to_owned(), NbtValue::String(norm));
            }
        }
    }

    // clickEvent -> click_event (prefer modern key if both exist).
    let legacy_click = map.remove("clickEvent");
    let modern_click = map.remove("click_event");
    if let Some(click) = modern_click.or(legacy_click) {
        if let Some(rewritten) = rewrite_click_event(click, depth + 1) {
            map.insert("click_event".to_owned(), rewritten);
        }
    }

    // hoverEvent -> hover_event (prefer modern key if both exist).
    let legacy_hover = map.remove("hoverEvent");
    let modern_hover = map.remove("hover_event");
    if let Some(hover) = modern_hover.or(legacy_hover) {
        if let Some(rewritten) = rewrite_hover_event(hover, depth + 1) {
            map.insert("hover_event".to_owned(), rewritten);
        }
    }
}

fn rewrite_click_event(val: NbtValue, depth: usize) -> Option<NbtValue> {
    if depth > MAX_REWRITE_DEPTH {
        return None;
    }
    let NbtValue::Compound(mut map) = val else {
        return None;
    };
    let action = match map.remove("action") {
        Some(NbtValue::String(s)) => s,
        _ => return None,
    };

    let mut out = BTreeMap::new();
    match action.as_str() {
        "open_url" => {
            let url = match map.remove("url").or_else(|| map.remove("value")) {
                Some(NbtValue::String(u)) if untrusted_http_url(&u) => u,
                _ => return None,
            };
            out.insert("action".to_owned(), NbtValue::String(action));
            out.insert("url".to_owned(), NbtValue::String(url));
        }
        "run_command" | "suggest_command" => {
            let cmd = match map.remove("command").or_else(|| map.remove("value")) {
                Some(NbtValue::String(c)) if is_valid_click_command(&c) => c,
                _ => return None,
            };
            out.insert("action".to_owned(), NbtValue::String(action));
            out.insert("command".to_owned(), NbtValue::String(cmd));
        }
        "change_page" => {
            let page_val = map.remove("page").or_else(|| map.remove("value"))?;
            let page = match page_val {
                NbtValue::String(s) => s.parse::<i32>().ok()?,
                other => nbt_to_i32(&other)?,
            };
            if page < 1 {
                return None;
            }
            out.insert("action".to_owned(), NbtValue::String(action));
            out.insert("page".to_owned(), NbtValue::Int(page));
        }
        "copy_to_clipboard" => {
            let value = match map.remove("value") {
                Some(NbtValue::String(v)) => v,
                _ => return None,
            };
            out.insert("action".to_owned(), NbtValue::String(action));
            out.insert("value".to_owned(), NbtValue::String(value));
        }
        "custom" => {
            let id = match map.remove("id") {
                Some(NbtValue::String(s)) => normalize_codec_identifier(&s, true)?,
                _ => return None,
            };
            out.insert("action".to_owned(), NbtValue::String(action));
            out.insert("id".to_owned(), NbtValue::String(id));
            if let Some(payload) = map.remove("payload") {
                if let Some(clean) = sanitize_opaque_nbt(payload, depth + 1) {
                    out.insert("payload".to_owned(), clean);
                }
            }
        }
        "show_dialog" => {
            let dialog = map.remove("dialog")?;
            let clean_dialog = match dialog {
                NbtValue::String(s) => NbtValue::String(normalize_codec_identifier(&s, true)?),
                NbtValue::Compound(mut dmap) => {
                    let kind = match dmap.remove("type") {
                        Some(NbtValue::String(s)) => normalize_codec_identifier(&s, true)?,
                        _ => return None,
                    };
                    if !INLINE_DIALOG_TYPES.contains(&kind.as_str()) {
                        return None;
                    }
                    let title = rewrite_text_component(dmap.remove("title")?, depth + 1);
                    let mut norm = BTreeMap::new();
                    norm.insert("type".to_owned(), NbtValue::String(kind));
                    norm.insert("title".to_owned(), title);
                    if let Some(ext) = dmap.remove("external_title") {
                        norm.insert(
                            "external_title".to_owned(),
                            rewrite_text_component(ext, depth + 1),
                        );
                    }
                    for (k, v) in dmap {
                        if let Some(clean) = sanitize_opaque_nbt(v, depth + 1) {
                            norm.insert(k, clean);
                        }
                    }
                    NbtValue::Compound(norm)
                }
                _ => return None,
            };
            out.insert("action".to_owned(), NbtValue::String(action));
            out.insert("dialog".to_owned(), clean_dialog);
        }
        // Drop open_file and any unknown action.
        _ => return None,
    }
    Some(NbtValue::Compound(out))
}

fn rewrite_hover_event(val: NbtValue, depth: usize) -> Option<NbtValue> {
    if depth > MAX_REWRITE_DEPTH {
        return None;
    }
    let NbtValue::Compound(mut map) = val else {
        return None;
    };
    let action = match map.remove("action") {
        Some(NbtValue::String(s)) => s,
        _ => return None,
    };

    let mut out = BTreeMap::new();
    match action.as_str() {
        "show_text" => {
            let text_val = map.remove("value").or_else(|| map.remove("contents"))?;
            if matches!(text_val, NbtValue::End) {
                return None;
            }
            out.insert("action".to_owned(), NbtValue::String(action));
            out.insert(
                "value".to_owned(),
                rewrite_text_component(text_val, depth + 1),
            );
        }
        "show_item" => {
            let item_val = map
                .remove("contents")
                .unwrap_or_else(|| NbtValue::Compound(map));
            let (id, count, components) = sanitize_item_template(item_val, depth + 1)?;
            out.insert("action".to_owned(), NbtValue::String(action));
            out.insert("id".to_owned(), NbtValue::String(id));
            if let Some(count) = count {
                out.insert("count".to_owned(), NbtValue::Int(count));
            }
            if let Some(components) = components {
                out.insert("components".to_owned(), NbtValue::Compound(components));
            }
        }
        "show_entity" => {
            let (entity_id_val, uuid_val, name_val) = match map.remove("contents") {
                Some(NbtValue::Compound(mut contents)) => (
                    contents.remove("type"),
                    contents.remove("id"),
                    contents.remove("name"),
                ),
                Some(_) => return None,
                None => (map.remove("id"), map.remove("uuid"), map.remove("name")),
            };
            let entity_id = match entity_id_val {
                Some(NbtValue::String(s)) => {
                    let norm = normalize_codec_identifier(&s, false)?;
                    rename_entity_767_to_777(&norm).to_owned()
                }
                _ => return None,
            };
            let uuid = parse_uuid_nbt(&uuid_val?)?;
            out.insert("action".to_owned(), NbtValue::String(action));
            out.insert("id".to_owned(), NbtValue::String(entity_id));
            out.insert("uuid".to_owned(), uuid_to_int_array(uuid));
            if let Some(name) = name_val {
                if !matches!(name, NbtValue::End) {
                    out.insert("name".to_owned(), rewrite_text_component(name, depth + 1));
                }
            }
        }
        _ => return None,
    }
    Some(NbtValue::Compound(out))
}

fn sanitize_item_template(
    val: NbtValue,
    depth: usize,
) -> Option<(String, Option<i32>, Option<BTreeMap<String, NbtValue>>)> {
    if depth > MAX_REWRITE_DEPTH {
        return None;
    }
    match val {
        NbtValue::String(raw_id) => {
            let id = normalize_item_id(&raw_id)?;
            Some((id, None, None))
        }
        NbtValue::Compound(mut map) => {
            let raw_id = match map.remove("id") {
                Some(NbtValue::String(s)) => s,
                _ => return None,
            };
            let id = normalize_item_id(&raw_id)?;
            let count = match map.remove("count") {
                Some(v) => match nbt_to_i32(&v) {
                    Some(n) if n > 99 => Some(99),
                    Some(n) if n >= 2 => Some(n),
                    _ => None, // Omit count for <= 1 or invalid so Sunrise defaults to 1.
                },
                None => None,
            };
            // Legacy 1.20.4 `tag` is intentionally dropped.
            map.remove("tag");
            let components = match map.remove("components") {
                Some(NbtValue::Compound(cmap)) => {
                    let clean = sanitize_item_components(cmap, depth + 1);
                    (!clean.is_empty()).then_some(clean)
                }
                _ => None,
            };
            Some((id, count, components))
        }
        _ => None,
    }
}

fn normalize_item_id(raw: &str) -> Option<String> {
    let norm = normalize_codec_identifier(raw, false)?;
    let renamed = rename_item_767_to_777(&norm);
    if renamed == "minecraft:air" {
        return None;
    }
    Some(renamed.to_owned())
}

fn rename_item_767_to_777(id: &str) -> &str {
    match id {
        "minecraft:chain" => "minecraft:iron_chain",
        other => other,
    }
}

fn rename_entity_767_to_777(id: &str) -> &str {
    match id {
        "minecraft:boat" => "minecraft:oak_boat",
        "minecraft:chest_boat" => "minecraft:oak_chest_boat",
        "minecraft:potion" => "minecraft:splash_potion",
        other => other,
    }
}

fn is_builtin_persistent_component(id: &str) -> bool {
    BUILTIN_PERSISTENT_COMPONENTS.contains(&id)
}

fn sanitize_item_components(
    components: BTreeMap<String, NbtValue>,
    depth: usize,
) -> BTreeMap<String, NbtValue> {
    if depth > MAX_REWRITE_DEPTH {
        return BTreeMap::new();
    }
    let mut out = BTreeMap::new();
    for (raw_key, value) in components {
        if let Some(removed_key) = raw_key.strip_prefix('!') {
            let Some(norm_id) = normalize_codec_identifier(removed_key, false) else {
                continue;
            };
            if is_builtin_persistent_component(&norm_id) && matches!(value, NbtValue::Compound(_)) {
                out.insert(format!("!{norm_id}"), NbtValue::Compound(BTreeMap::new()));
            }
            continue;
        }
        let Some(norm_id) = normalize_codec_identifier(&raw_key, false) else {
            continue;
        };
        if !is_builtin_persistent_component(&norm_id) {
            continue;
        }
        if let Some(clean_val) = sanitize_component_value(&norm_id, value, depth) {
            out.insert(norm_id, clean_val);
        }
    }
    out
}

fn sanitize_component_value(id: &str, value: NbtValue, depth: usize) -> Option<NbtValue> {
    match id {
        "minecraft:custom_name" | "minecraft:item_name" => {
            Some(rewrite_text_component(value, depth + 1))
        }
        "minecraft:lore" => {
            let NbtValue::List(items) = value else {
                return None;
            };
            let rewritten: Vec<NbtValue> = items
                .into_iter()
                .take(256)
                .map(|line| rewrite_text_component(line, depth + 1))
                .collect();
            Some(NbtValue::List(normalize_text_list(rewritten, false)))
        }
        "minecraft:max_stack_size" => nbt_to_i32(&value)
            .filter(|n| (1..=99).contains(n))
            .map(NbtValue::Int),
        "minecraft:max_damage" => nbt_to_i32(&value).filter(|n| *n >= 1).map(NbtValue::Int),
        "minecraft:damage" | "minecraft:repair_cost" => {
            nbt_to_i32(&value).filter(|n| *n >= 0).map(NbtValue::Int)
        }
        "minecraft:ominous_bottle_amplifier" => nbt_to_i32(&value)
            .filter(|n| (0..=4).contains(n))
            .map(NbtValue::Int),
        "minecraft:map_id" => nbt_to_i32(&value).map(NbtValue::Int),
        "minecraft:enchantment_glint_override" => coerce_bool(&value),
        "minecraft:unbreakable"
        | "minecraft:glider"
        | "minecraft:waxed"
        | "minecraft:intangible_projectile" => Some(NbtValue::Compound(BTreeMap::new())),
        "minecraft:custom_data" | "minecraft:bucket_entity_data" => match value {
            NbtValue::Compound(mut m) => {
                sanitize_map_no_end(&mut m);
                Some(NbtValue::Compound(m))
            }
            _ => None,
        },
        "minecraft:enchantments" | "minecraft:stored_enchantments" => {
            let NbtValue::Compound(mut m) = value else {
                return None;
            };
            // Unwrap 767 `{ levels: { ... }, show_in_tooltip?: bool }` into flat 777 map.
            let entries = match m.remove("levels") {
                Some(NbtValue::Compound(levels)) => levels,
                Some(_) => return None,
                None => m,
            };
            let mut out = BTreeMap::new();
            for (k, v) in entries {
                let Some(norm_k) = normalize_codec_identifier(&k, false) else {
                    continue;
                };
                if let Some(level) = nbt_to_i32(&v).filter(|l| (1..=255).contains(l)) {
                    out.insert(norm_k, NbtValue::Int(level));
                }
            }
            Some(NbtValue::Compound(out))
        }
        "minecraft:rarity" => match value {
            NbtValue::String(s)
                if matches!(s.as_str(), "common" | "uncommon" | "rare" | "epic") =>
            {
                Some(NbtValue::String(s))
            }
            _ => None,
        },
        "minecraft:dyed_color" => match value {
            NbtValue::Compound(mut m) => m
                .remove("rgb")
                .and_then(|v| nbt_to_i32(&v))
                .map(NbtValue::Int),
            other => nbt_to_i32(&other).map(NbtValue::Int),
        },
        "minecraft:item_model"
        | "minecraft:tooltip_style"
        | "minecraft:note_block_sound"
        | "minecraft:damage_type" => match value {
            NbtValue::String(s) => normalize_codec_identifier(&s, false).map(NbtValue::String),
            _ => None,
        },
        "minecraft:recipes" => match value {
            NbtValue::List(items) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    let NbtValue::String(s) = item else {
                        return None;
                    };
                    out.push(NbtValue::String(normalize_codec_identifier(&s, false)?));
                }
                Some(NbtValue::List(out))
            }
            _ => None,
        },
        "minecraft:block_state" => match value {
            NbtValue::Compound(m) => {
                if m.values().all(|v| matches!(v, NbtValue::String(_))) {
                    Some(NbtValue::Compound(m))
                } else {
                    None
                }
            }
            _ => None,
        },
        "minecraft:debug_stick_state" => match value {
            NbtValue::Compound(m) => {
                let mut out = BTreeMap::new();
                for (k, v) in m {
                    let NbtValue::String(s) = v else {
                        return None;
                    };
                    out.insert(normalize_codec_identifier(&k, false)?, NbtValue::String(s));
                }
                Some(NbtValue::Compound(out))
            }
            _ => None,
        },
        "minecraft:base_color"
        | "minecraft:dye"
        | "minecraft:wolf/collar"
        | "minecraft:tropical_fish/base_color"
        | "minecraft:tropical_fish/pattern_color"
        | "minecraft:cat/collar"
        | "minecraft:sheep/color"
        | "minecraft:shulker/color"
        | "minecraft:cushion/color" => match value {
            NbtValue::String(s) if DYE_COLORS.contains(&s.as_str()) => Some(NbtValue::String(s)),
            _ => None,
        },
        "minecraft:custom_model_data" => match value {
            // 767 stored an integer; 777 expects `{ floats?, flags?, strings?, colors? }`.
            NbtValue::Byte(_) | NbtValue::Short(_) | NbtValue::Int(_) | NbtValue::Long(_) => {
                let n = nbt_to_i32(&value)?;
                let mut out = BTreeMap::new();
                out.insert("floats".to_owned(), NbtValue::List(vec![NbtValue::Float(n as f32)]));
                Some(NbtValue::Compound(out))
            }
            NbtValue::Compound(mut m) => {
                let mut out = BTreeMap::new();
                if let Some(NbtValue::List(floats)) = m.remove("floats") {
                    let vals: Option<Vec<NbtValue>> = floats
                        .iter()
                        .map(|v| nbt_to_f32(v).map(NbtValue::Float))
                        .collect();
                    if let Some(vals) = vals {
                        if !vals.is_empty() {
                            out.insert("floats".to_owned(), NbtValue::List(vals));
                        }
                    }
                }
                if let Some(NbtValue::List(flags)) = m.remove("flags") {
                    let vals: Option<Vec<NbtValue>> = flags.iter().map(coerce_bool).collect();
                    if let Some(vals) = vals {
                        if !vals.is_empty() {
                            out.insert("flags".to_owned(), NbtValue::List(vals));
                        }
                    }
                }
                if let Some(NbtValue::List(strings)) = m.remove("strings") {
                    if strings.iter().all(|v| matches!(v, NbtValue::String(_)))
                        && !strings.is_empty()
                    {
                        out.insert("strings".to_owned(), NbtValue::List(strings));
                    }
                }
                if let Some(NbtValue::List(colors)) = m.remove("colors") {
                    let vals: Option<Vec<NbtValue>> = colors
                        .iter()
                        .map(|v| nbt_to_i32(v).map(NbtValue::Int))
                        .collect();
                    if let Some(vals) = vals {
                        if !vals.is_empty() {
                            out.insert("colors".to_owned(), NbtValue::List(vals));
                        }
                    }
                }
                Some(NbtValue::Compound(out))
            }
            _ => None,
        },
        "minecraft:potion_contents" => match value {
            NbtValue::String(s) => normalize_codec_identifier(&s, false).map(NbtValue::String),
            NbtValue::Compound(mut m) => {
                let mut out = BTreeMap::new();
                if let Some(NbtValue::String(p)) = m.remove("potion") {
                    if let Some(norm) = normalize_codec_identifier(&p, false) {
                        out.insert("potion".to_owned(), NbtValue::String(norm));
                    }
                }
                if let Some(color) = m.remove("custom_color").and_then(|v| nbt_to_i32(&v)) {
                    out.insert("custom_color".to_owned(), NbtValue::Int(color));
                }
                if let Some(NbtValue::String(name)) = m.remove("custom_name") {
                    out.insert("custom_name".to_owned(), NbtValue::String(name));
                }
                Some(NbtValue::Compound(out))
            }
            _ => None,
        },
        "minecraft:entity_data" | "minecraft:block_entity_data" => match value {
            NbtValue::Compound(mut m) => {
                let raw_id = match m.remove("id") {
                    Some(NbtValue::String(s)) => s,
                    _ => return None,
                };
                let mut norm_id = normalize_codec_identifier(&raw_id, false)?;
                if id == "minecraft:entity_data" {
                    norm_id = rename_entity_767_to_777(&norm_id).to_owned();
                }
                m.insert("id".to_owned(), NbtValue::String(norm_id));
                sanitize_map_no_end(&mut m);
                Some(NbtValue::Compound(m))
            }
            _ => None,
        },
        "minecraft:profile" => sanitize_profile(value),
        "minecraft:food" => {
            let NbtValue::Compound(mut m) = value else {
                return None;
            };
            let nutrition = m
                .remove("nutrition")
                .and_then(|v| nbt_to_i32(&v))
                .filter(|n| *n >= 0)?;
            let saturation = m.remove("saturation").and_then(|v| nbt_to_f32(&v))?;
            let mut out = BTreeMap::new();
            out.insert("nutrition".to_owned(), NbtValue::Int(nutrition));
            out.insert("saturation".to_owned(), NbtValue::Float(saturation));
            if let Some(can_eat) = m.remove("can_always_eat").and_then(|v| coerce_bool(&v)) {
                out.insert("can_always_eat".to_owned(), can_eat);
            }
            Some(NbtValue::Compound(out))
        }
        "minecraft:firework_explosion" => sanitize_firework_explosion(value),
        "minecraft:writable_book_content" => {
            let NbtValue::Compound(mut m) = value else {
                return None;
            };
            let mut out = BTreeMap::new();
            if let Some(NbtValue::List(pages)) = m.remove("pages") {
                if pages.len() > 100 {
                    return None;
                }
                let mut clean_pages = Vec::with_capacity(pages.len());
                let mut any_compound = false;
                for page in pages {
                    match page {
                        NbtValue::String(s) if utf16_len(&s) <= 1024 => {
                            clean_pages.push(NbtValue::String(s));
                        }
                        NbtValue::Compound(mut pmap) => {
                            let NbtValue::String(raw) = pmap.remove("raw")? else {
                                return None;
                            };
                            if utf16_len(&raw) > 1024 {
                                return None;
                            }
                            let mut entry = BTreeMap::new();
                            entry.insert("raw".to_owned(), NbtValue::String(raw));
                            if let Some(filtered) = pmap.remove("filtered") {
                                let NbtValue::String(f) = filtered else {
                                    return None;
                                };
                                if utf16_len(&f) > 1024 {
                                    return None;
                                }
                                entry.insert("filtered".to_owned(), NbtValue::String(f));
                            }
                            any_compound = true;
                            clean_pages.push(NbtValue::Compound(entry));
                        }
                        _ => return None,
                    }
                }
                if any_compound {
                    clean_pages = clean_pages
                        .into_iter()
                        .map(|p| match p {
                            NbtValue::Compound(c) => NbtValue::Compound(c),
                            other => {
                                let mut entry = BTreeMap::new();
                                entry.insert("raw".to_owned(), other);
                                NbtValue::Compound(entry)
                            }
                        })
                        .collect();
                }
                if !clean_pages.is_empty() {
                    out.insert("pages".to_owned(), NbtValue::List(clean_pages));
                }
            }
            Some(NbtValue::Compound(out))
        }
        "minecraft:written_book_content" => {
            let NbtValue::Compound(mut m) = value else {
                return None;
            };
            let title = match m.remove("title")? {
                NbtValue::String(s) if utf16_len(&s) <= 32 => NbtValue::String(s),
                NbtValue::Compound(mut tmap) => {
                    let NbtValue::String(raw) = tmap.remove("raw")? else {
                        return None;
                    };
                    if utf16_len(&raw) > 32 {
                        return None;
                    }
                    let mut entry = BTreeMap::new();
                    entry.insert("raw".to_owned(), NbtValue::String(raw));
                    if let Some(filtered) = tmap.remove("filtered") {
                        let NbtValue::String(f) = filtered else {
                            return None;
                        };
                        if utf16_len(&f) > 32 {
                            return None;
                        }
                        entry.insert("filtered".to_owned(), NbtValue::String(f));
                    }
                    NbtValue::Compound(entry)
                }
                _ => return None,
            };
            let author = match m.remove("author")? {
                NbtValue::String(s) => s,
                _ => return None,
            };
            let mut out = BTreeMap::new();
            out.insert("title".to_owned(), title);
            out.insert("author".to_owned(), NbtValue::String(author));
            if let Some(generation) = m
                .remove("generation")
                .and_then(|v| nbt_to_i32(&v))
                .filter(|g| (0..=3).contains(g))
            {
                out.insert("generation".to_owned(), NbtValue::Int(generation));
            }
            if let Some(resolved) = m.remove("resolved").and_then(|v| coerce_bool(&v)) {
                out.insert("resolved".to_owned(), resolved);
            }
            if let Some(NbtValue::List(pages)) = m.remove("pages") {
                let mut clean_pages = Vec::with_capacity(pages.len());
                let mut any_compound = false;
                for page in pages {
                    match page {
                        NbtValue::Compound(mut pmap) if pmap.contains_key("raw") => {
                            let raw = rewrite_text_component(pmap.remove("raw")?, depth + 1);
                            let mut entry = BTreeMap::new();
                            entry.insert("raw".to_owned(), raw);
                            if let Some(filtered) = pmap.remove("filtered") {
                                entry.insert(
                                    "filtered".to_owned(),
                                    rewrite_text_component(filtered, depth + 1),
                                );
                            }
                            any_compound = true;
                            clean_pages.push(NbtValue::Compound(entry));
                        }
                        other => {
                            let rewritten = rewrite_text_component(other, depth + 1);
                            if matches!(rewritten, NbtValue::Compound(_) | NbtValue::List(_)) {
                                any_compound = true;
                            }
                            clean_pages.push(rewritten);
                        }
                    }
                }
                if any_compound {
                    clean_pages = clean_pages
                        .into_iter()
                        .map(|p| match p {
                            NbtValue::Compound(c) if c.contains_key("raw") => NbtValue::Compound(c),
                            other => {
                                let mut entry = BTreeMap::new();
                                entry.insert("raw".to_owned(), other);
                                NbtValue::Compound(entry)
                            }
                        })
                        .collect();
                }
                if !clean_pages.is_empty() {
                    out.insert("pages".to_owned(), NbtValue::List(clean_pages));
                }
            }
            Some(NbtValue::Compound(out))
        }
        "minecraft:attribute_modifiers" => {
            let list = match value {
                NbtValue::List(items) => items,
                NbtValue::Compound(mut m) => match m.remove("modifiers") {
                    Some(NbtValue::List(items)) => items,
                    _ => return None,
                },
                _ => return None,
            };
            let mut out = Vec::with_capacity(list.len());
            for entry in list {
                let NbtValue::Compound(mut emap) = entry else {
                    continue;
                };
                let attr_type = match emap.remove("type") {
                    Some(NbtValue::String(s)) => match normalize_codec_identifier(&s, false) {
                        Some(id) => id,
                        None => continue,
                    },
                    _ => continue,
                };
                let mod_id = match emap.remove("id") {
                    Some(NbtValue::String(s)) => match normalize_codec_identifier(&s, false) {
                        Some(id) => id,
                        None => continue,
                    },
                    _ => continue,
                };
                let Some(amount) = emap.remove("amount").and_then(|v| nbt_to_f64(&v)) else {
                    continue;
                };
                let operation = match emap.remove("operation") {
                    Some(NbtValue::String(s))
                        if matches!(
                            s.as_str(),
                            "add_value" | "add_multiplied_base" | "add_multiplied_total"
                        ) =>
                    {
                        s
                    }
                    _ => continue,
                };
                let mut clean = BTreeMap::new();
                clean.insert("type".to_owned(), NbtValue::String(attr_type));
                clean.insert("id".to_owned(), NbtValue::String(mod_id));
                clean.insert("amount".to_owned(), NbtValue::Double(amount));
                clean.insert("operation".to_owned(), NbtValue::String(operation));
                if let Some(NbtValue::String(slot)) = emap.remove("slot") {
                    if matches!(
                        slot.as_str(),
                        "any"
                            | "mainhand"
                            | "offhand"
                            | "hand"
                            | "feet"
                            | "legs"
                            | "chest"
                            | "head"
                            | "armor"
                            | "body"
                            | "saddle"
                    ) {
                        clean.insert("slot".to_owned(), NbtValue::String(slot));
                    }
                }
                if let Some(NbtValue::Compound(mut dmap)) = emap.remove("display") {
                    match dmap.remove("type") {
                        Some(NbtValue::String(kind)) if kind == "hidden" => {
                            let mut disp = BTreeMap::new();
                            disp.insert("type".to_owned(), NbtValue::String(kind));
                            clean.insert("display".to_owned(), NbtValue::Compound(disp));
                        }
                        Some(NbtValue::String(kind)) if kind == "override" => {
                            if let Some(val) = dmap.remove("value") {
                                let mut disp = BTreeMap::new();
                                disp.insert("type".to_owned(), NbtValue::String(kind));
                                disp.insert(
                                    "value".to_owned(),
                                    rewrite_text_component(val, depth + 1),
                                );
                                clean.insert("display".to_owned(), NbtValue::Compound(disp));
                            }
                        }
                        _ => {}
                    }
                }
                out.push(NbtValue::Compound(clean));
            }
            Some(NbtValue::List(out))
        }
        // Strip components whose 767 -> 777 schemas are not explicitly validated here.
        _ => None,
    }
}

fn sanitize_firework_explosion(value: NbtValue) -> Option<NbtValue> {
    let NbtValue::Compound(mut m) = value else {
        return None;
    };
    let shape = match m.remove("shape") {
        Some(NbtValue::String(s))
            if matches!(
                s.as_str(),
                "small_ball" | "large_ball" | "star" | "creeper" | "burst"
            ) =>
        {
            s
        }
        _ => return None,
    };
    let mut out = BTreeMap::new();
    out.insert("shape".to_owned(), NbtValue::String(shape));
    for key in ["colors", "fade_colors"] {
        if let Some(v) = m.remove(key) {
            if let Some(ints) = nbt_to_int_vec(&v) {
                if !ints.is_empty() {
                    out.insert(key.to_owned(), NbtValue::IntArray(ints));
                }
            }
        }
    }
    for key in ["has_trail", "has_twinkle"] {
        if let Some(b) = m.remove(key).and_then(|v| coerce_bool(&v)) {
            out.insert(key.to_owned(), b);
        }
    }
    Some(NbtValue::Compound(out))
}

fn sanitize_profile(value: NbtValue) -> Option<NbtValue> {
    match value {
        NbtValue::String(s) => Some(NbtValue::String(s)),
        NbtValue::Compound(mut m) => {
            let mut out = BTreeMap::new();
            if let Some(NbtValue::String(name)) = m.remove("name") {
                out.insert("name".to_owned(), NbtValue::String(name));
            }
            if let Some(id_val) = m.remove("id") {
                if let Some(uuid) = parse_uuid_nbt(&id_val) {
                    out.insert("id".to_owned(), uuid_to_int_array(uuid));
                }
            }
            if let Some(props_val) = m.remove("properties") {
                if let Some(clean_props) = sanitize_profile_properties(props_val) {
                    if !clean_props.is_empty() {
                        out.insert("properties".to_owned(), NbtValue::List(clean_props));
                    }
                }
            }
            for key in ["texture", "cape", "elytra", "model"] {
                if let Some(NbtValue::String(s)) = m.remove(key) {
                    out.insert(key.to_owned(), NbtValue::String(s));
                }
            }
            Some(NbtValue::Compound(out))
        }
        _ => None,
    }
}

fn sanitize_profile_properties(value: NbtValue) -> Option<Vec<NbtValue>> {
    let mut out = Vec::new();
    match value {
        NbtValue::List(items) => {
            if items.len() > 16 {
                return None;
            }
            for item in items {
                let NbtValue::Compound(mut pmap) = item else {
                    return None;
                };
                let NbtValue::String(name) = pmap.remove("name")? else {
                    return None;
                };
                let NbtValue::String(val) = pmap.remove("value")? else {
                    return None;
                };
                if utf16_len(&name) > 64 || utf16_len(&val) > 32767 {
                    return None;
                }
                let mut entry = BTreeMap::new();
                entry.insert("name".to_owned(), NbtValue::String(name));
                entry.insert("value".to_owned(), NbtValue::String(val));
                if let Some(sig_val) = pmap.remove("signature") {
                    let NbtValue::String(sig) = sig_val else {
                        return None;
                    };
                    if utf16_len(&sig) > 1024 {
                        return None;
                    }
                    entry.insert("signature".to_owned(), NbtValue::String(sig));
                }
                out.push(NbtValue::Compound(entry));
            }
            Some(out)
        }
        NbtValue::Compound(map) => {
            if map.len() > 16 {
                return None;
            }
            for (name, vals) in map {
                if utf16_len(&name) > 64 {
                    return None;
                }
                let NbtValue::List(vals) = vals else {
                    return None;
                };
                for val in vals {
                    let NbtValue::String(s) = val else {
                        return None;
                    };
                    if utf16_len(&s) > 32767 {
                        return None;
                    }
                    let mut entry = BTreeMap::new();
                    entry.insert("name".to_owned(), NbtValue::String(name.clone()));
                    entry.insert("value".to_owned(), NbtValue::String(s));
                    out.push(NbtValue::Compound(entry));
                }
            }
            Some(out)
        }
        _ => None,
    }
}

/// Homogenize a non-empty list of rewritten text components so [`crate::wire::write_nbt_value`]
/// never writes mismatched element tags.
fn normalize_text_list(items: Vec<NbtValue>, allow_numbers: bool) -> Vec<NbtValue> {
    if items.is_empty() {
        return items;
    }
    if allow_numbers {
        let first_tag = nbt_kind_code(&items[0]);
        let all_same_valid = matches!(first_tag, 1..=6 | 8 | 10)
            && items.iter().all(|item| nbt_kind_code(item) == first_tag);
        if all_same_valid {
            return items;
        }
    } else {
        let all_string = items.iter().all(|item| matches!(item, NbtValue::String(_)));
        let all_compound = items
            .iter()
            .all(|item| matches!(item, NbtValue::Compound(_)));
        if all_string || all_compound {
            return items;
        }
    }

    let has_compound_or_list = items
        .iter()
        .any(|item| matches!(item, NbtValue::Compound(_) | NbtValue::List(_)));
    if has_compound_or_list {
        items.into_iter().map(into_text_compound).collect()
    } else {
        items
            .into_iter()
            .map(|item| NbtValue::String(coerce_to_string(item)))
            .collect()
    }
}

fn into_text_compound(val: NbtValue) -> NbtValue {
    match val {
        NbtValue::Compound(map) => NbtValue::Compound(map),
        NbtValue::List(mut items) => {
            if items.is_empty() {
                return NbtValue::Compound(empty_text_map());
            }
            let first = items.remove(0);
            let mut head = match into_text_compound(first) {
                NbtValue::Compound(m) => m,
                _ => empty_text_map(),
            };
            if !items.is_empty() {
                let mut combined = match head.remove("extra") {
                    Some(NbtValue::List(existing)) => existing,
                    _ => Vec::new(),
                };
                combined.extend(items);
                let normalized = normalize_text_list(combined, false);
                if !normalized.is_empty() {
                    head.insert("extra".to_owned(), NbtValue::List(normalized));
                }
            }
            NbtValue::Compound(head)
        }
        NbtValue::String(s) => {
            let mut m = BTreeMap::new();
            m.insert("text".to_owned(), NbtValue::String(s));
            NbtValue::Compound(m)
        }
        other => {
            let mut m = BTreeMap::new();
            m.insert("text".to_owned(), NbtValue::String(scalar_to_string(&other)));
            NbtValue::Compound(m)
        }
    }
}

fn empty_text_map() -> BTreeMap<String, NbtValue> {
    let mut m = BTreeMap::new();
    m.insert("text".to_owned(), NbtValue::String(String::new()));
    m
}

fn nbt_kind_code(val: &NbtValue) -> u8 {
    match val {
        NbtValue::End => 0,
        NbtValue::Byte(_) => 1,
        NbtValue::Short(_) => 2,
        NbtValue::Int(_) => 3,
        NbtValue::Long(_) => 4,
        NbtValue::Float(_) => 5,
        NbtValue::Double(_) => 6,
        NbtValue::ByteArray(_) => 7,
        NbtValue::String(_) => 8,
        NbtValue::List(_) => 9,
        NbtValue::Compound(_) => 10,
        NbtValue::IntArray(_) => 11,
        NbtValue::LongArray(_) => 12,
    }
}

fn is_nbt_number(val: &NbtValue) -> bool {
    matches!(
        val,
        NbtValue::Byte(_)
            | NbtValue::Short(_)
            | NbtValue::Int(_)
            | NbtValue::Long(_)
            | NbtValue::Float(_)
            | NbtValue::Double(_)
    )
}

fn nbt_to_i32(val: &NbtValue) -> Option<i32> {
    match val {
        NbtValue::Byte(v) => Some(i32::from(*v)),
        NbtValue::Short(v) => Some(i32::from(*v)),
        NbtValue::Int(v) => Some(*v),
        NbtValue::Long(v) => Some(*v as i32),
        NbtValue::Float(v) => v.is_finite().then_some(*v as i32),
        NbtValue::Double(v) => v.is_finite().then_some(*v as i32),
        _ => None,
    }
}

fn nbt_to_f32(val: &NbtValue) -> Option<f32> {
    let f = match val {
        NbtValue::Byte(v) => *v as f32,
        NbtValue::Short(v) => *v as f32,
        NbtValue::Int(v) => *v as f32,
        NbtValue::Long(v) => *v as f32,
        NbtValue::Float(v) => *v,
        NbtValue::Double(v) => *v as f32,
        _ => return None,
    };
    f.is_finite().then_some(f)
}

fn nbt_to_f64(val: &NbtValue) -> Option<f64> {
    let f = match val {
        NbtValue::Byte(v) => *v as f64,
        NbtValue::Short(v) => *v as f64,
        NbtValue::Int(v) => *v as f64,
        NbtValue::Long(v) => *v as f64,
        NbtValue::Float(v) => *v as f64,
        NbtValue::Double(v) => *v,
        _ => return None,
    };
    f.is_finite().then_some(f)
}

fn nbt_to_int_vec(val: &NbtValue) -> Option<Vec<i32>> {
    match val {
        NbtValue::IntArray(v) => Some(v.clone()),
        NbtValue::ByteArray(v) => Some(v.iter().map(|&b| i32::from(b as i8)).collect()),
        NbtValue::LongArray(v) => Some(v.iter().map(|&l| l as i32).collect()),
        NbtValue::List(items) => items.iter().map(nbt_to_i32).collect(),
        _ => None,
    }
}

fn scalar_to_string(val: &NbtValue) -> String {
    match val {
        NbtValue::End => String::new(),
        NbtValue::Byte(v) => v.to_string(),
        NbtValue::Short(v) => v.to_string(),
        NbtValue::Int(v) => v.to_string(),
        NbtValue::Long(v) => v.to_string(),
        NbtValue::Float(v) => v.to_string(),
        NbtValue::Double(v) => v.to_string(),
        NbtValue::String(s) => s.clone(),
        other => other.to_plain_text(),
    }
}

fn coerce_to_string(val: NbtValue) -> String {
    match val {
        NbtValue::String(s) => s,
        other => scalar_to_string(&other),
    }
}

fn coerce_bool(val: &NbtValue) -> Option<NbtValue> {
    match val {
        NbtValue::Byte(v) => Some(NbtValue::Byte(i8::from(*v != 0))),
        NbtValue::Short(v) => Some(NbtValue::Byte(i8::from(*v != 0))),
        NbtValue::Int(v) => Some(NbtValue::Byte(i8::from(*v != 0))),
        NbtValue::Long(v) => Some(NbtValue::Byte(i8::from(*v != 0))),
        NbtValue::Float(v) => Some(NbtValue::Byte(i8::from(*v != 0.0))),
        NbtValue::Double(v) => Some(NbtValue::Byte(i8::from(*v != 0.0))),
        NbtValue::String(s) if s.eq_ignore_ascii_case("true") => Some(NbtValue::Byte(1)),
        NbtValue::String(s) if s.eq_ignore_ascii_case("false") => Some(NbtValue::Byte(0)),
        _ => None,
    }
}

fn coerce_bool_field(map: &mut BTreeMap<String, NbtValue>, key: &str) {
    if let Some(val) = map.remove(key) {
        if let Some(b) = coerce_bool(&val) {
            map.insert(key.to_owned(), b);
        }
    }
}

fn normalize_shadow_color(val: NbtValue) -> Option<NbtValue> {
    if is_nbt_number(&val) {
        return nbt_to_i32(&val).map(NbtValue::Int);
    }
    match val {
        NbtValue::ByteArray(ref a) if a.len() == 4 => Some(val),
        NbtValue::IntArray(ref a) if a.len() == 4 => Some(val),
        NbtValue::LongArray(ref a) if a.len() == 4 => Some(val),
        NbtValue::List(items) if items.len() == 4 => {
            let floats: Option<Vec<NbtValue>> = items
                .iter()
                .map(|v| nbt_to_f32(v).map(NbtValue::Float))
                .collect();
            floats.map(NbtValue::List)
        }
        _ => None,
    }
}

fn sanitize_map_no_end(map: &mut BTreeMap<String, NbtValue>) {
    map.retain(|_, v| !matches!(v, NbtValue::End));
}

fn sanitize_opaque_nbt(val: NbtValue, depth: usize) -> Option<NbtValue> {
    if depth > MAX_REWRITE_DEPTH {
        return None;
    }
    match val {
        NbtValue::End => None,
        NbtValue::Compound(m) => {
            let mut clean = BTreeMap::new();
            for (k, v) in m {
                if let Some(cv) = sanitize_opaque_nbt(v, depth + 1) {
                    clean.insert(k, cv);
                }
            }
            Some(NbtValue::Compound(clean))
        }
        NbtValue::List(items) => {
            let mut clean = Vec::with_capacity(items.len());
            for item in items {
                if let Some(cv) = sanitize_opaque_nbt(item, depth + 1) {
                    clean.push(cv);
                }
            }
            Some(NbtValue::List(clean))
        }
        other => Some(other),
    }
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// `Identifier.CODEC` / `text_identifier` (`source.rs:21-39`).
fn normalize_codec_identifier(s: &str, allow_empty_path: bool) -> Option<String> {
    let (namespace, path) = s.split_once(':').unwrap_or(("", s));
    if (!allow_empty_path && path.is_empty())
        || !namespace
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"_.-".contains(&c))
        || !path
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"/_.-".contains(&c))
    {
        return None;
    }
    Some(if namespace.is_empty() {
        format!("minecraft:{path}")
    } else {
        s.to_owned()
    })
}

/// `TextColor.parseColor` followed by `TextColor.serialize` (`source.rs:323-347`).
fn normalize_text_color(name: &str) -> Option<String> {
    if let Some(hex) = name.strip_prefix('#') {
        let negative = hex.starts_with('-');
        let hex = hex.strip_prefix(['+', '-']).unwrap_or(hex);
        if hex.is_empty() {
            return None;
        }
        let mut value: u32 = 0;
        for ch in hex.chars() {
            let digit = ch.to_digit(16)?;
            value = (value << 4) | digit;
            if value > 0xFF_FFFF {
                return None;
            }
        }
        if negative && value != 0 {
            return None;
        }
        return Some(format!("#{value:06X}"));
    }
    NAMED_COLORS.contains(&name).then(|| name.to_owned())
}

/// Command validation matching `source.rs:365-370`.
fn is_valid_click_command(cmd: &str) -> bool {
    !cmd.encode_utf16()
        .any(|unit| unit < 32 || unit == 127 || unit == 167)
}

/// Parse a UUID from a Java UUID string or `UUIDUtil.CODEC` 4-element integer array/list.
fn parse_uuid_nbt(val: &NbtValue) -> Option<u128> {
    if let NbtValue::String(s) = val {
        return parse_java_uuid(s);
    }
    let ints = nbt_to_int_vec(val)?;
    if ints.len() != 4 {
        return None;
    }
    Some(
        (u128::from(ints[0] as u32) << 96)
            | (u128::from(ints[1] as u32) << 64)
            | (u128::from(ints[2] as u32) << 32)
            | u128::from(ints[3] as u32),
    )
}

fn uuid_to_int_array(uuid: u128) -> NbtValue {
    NbtValue::IntArray(
        [96, 64, 32, 0]
            .into_iter()
            .map(|shift| (uuid >> shift) as i32)
            .collect(),
    )
}

/// `UUID.fromString` (`sunrise-core/src/text.rs:101-145`).
fn parse_java_uuid(name: &str) -> Option<u128> {
    if let Ok(b) = <&[u8; 36]>::try_from(name.as_bytes()) {
        if b[8] == b'-' && b[13] == b'-' && b[18] == b'-' && b[23] == b'-' {
            let parse_hex = |slice: &[u8]| -> Option<u64> {
                let mut acc = 0u64;
                for &byte in slice {
                    let digit = (byte as char).to_digit(16)?;
                    acc = (acc << 4) | u64::from(digit);
                }
                Some(acc)
            };
            let a = parse_hex(&b[0..8])?;
            let b1 = parse_hex(&b[9..13])?;
            let b2 = parse_hex(&b[14..18])?;
            let c = parse_hex(&b[19..23])?;
            let d = parse_hex(&b[24..36])?;
            let most = (a << 32) | (b1 << 16) | b2;
            let least = (c << 48) | d;
            return Some((u128::from(most) << 64) | u128::from(least));
        }
    }
    if utf16_len(name) > 36 {
        return None;
    }
    let mut parts = name.split('-');
    let mut values = [0u64; 5];
    for value in &mut values {
        let group = parts.next()?;
        let digits = group.strip_prefix('+').unwrap_or(group);
        if digits.is_empty() {
            return None;
        }
        for ch in digits.chars() {
            if !ch.is_ascii_hexdigit() {
                return None;
            }
            let digit = ch.to_digit(16)?;
            *value = value.checked_mul(16)?.checked_add(u64::from(digit))?;
            if *value > i64::MAX as u64 {
                return None;
            }
        }
    }
    if parts.next().is_some() {
        return None;
    }
    let most =
        ((values[0] & 0xFFFF_FFFF) << 32) | ((values[1] & 0xFFFF) << 16) | (values[2] & 0xFFFF);
    let least = ((values[3] & 0xFFFF) << 48) | (values[4] & 0xFFFF_FFFF_FFFF);
    Some((u128::from(most) << 64) | u128::from(least))
}

/// `ExtraCodecs.UNTRUSTED_URI` (`sunrise-core/src/text.rs:151-262`).
fn untrusted_http_url(url: &str) -> bool {
    fn valid(mut part: &str, reserved: &str) -> bool {
        while let Some(c) = part.chars().next() {
            part = &part[c.len_utf8()..];
            if c == '%' {
                let Some(hex) = part.as_bytes().get(..2) else {
                    return false;
                };
                if !hex.iter().all(u8::is_ascii_hexdigit) {
                    return false;
                }
                part = &part[2..];
            } else if !(c.is_ascii_alphanumeric()
                || "-_.!~*'()".contains(c)
                || reserved.contains(c)
                || (!c.is_ascii() && !c.is_whitespace() && !c.is_control()))
            {
                return false;
            }
        }
        true
    }

    let Some((scheme, rest)) = url.split_once(':') else {
        return false;
    };
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return false;
    }
    const URIC: &str = ";/?:@&=+$,[]";
    let (main, fragment) = rest
        .split_once('#')
        .map_or((rest, None), |(main, frag)| (main, Some(frag)));
    if main.is_empty() || fragment.is_some_and(|frag| !valid(frag, URIC)) {
        return false;
    }
    if !main.starts_with('/') {
        return valid(main, URIC);
    }
    let (path, query) = main
        .split_once('?')
        .map_or((main, None), |(path, query)| (path, Some(query)));
    let path = if let Some(suffix) = path.strip_prefix("//") {
        let end = suffix.find('/').unwrap_or(suffix.len());
        let (authority, path) = suffix.split_at(end);
        if authority.is_empty() && path.is_empty() && query.is_none() && fragment.is_none() {
            return false;
        }
        if let Some((prefix, literal)) = authority.split_once('[') {
            let Some((ip, port)) = literal.split_once(']') else {
                return false;
            };
            let (address, scope) = ip
                .split_once('%')
                .map_or((ip, None), |(ip, scope)| (ip, Some(scope)));
            let valid_address = if let Some((prefix, tail)) = address
                .rsplit_once(':')
                .filter(|(_, tail)| tail.contains('.'))
            {
                let mut octets = tail.split('.');
                let mut next = || {
                    let octet = octets.next()?;
                    if !octet.bytes().all(|b| b.is_ascii_digit()) {
                        return None;
                    }
                    octet.parse::<u8>().ok()
                };
                match (next(), next(), next(), next(), octets.next()) {
                    (Some(a), Some(b), Some(c), Some(d), None) => format!(
                        "{prefix}:{:x}:{:x}",
                        u16::from_be_bytes([a, b]),
                        u16::from_be_bytes([c, d]),
                    )
                    .parse::<Ipv6Addr>()
                    .is_ok(),
                    _ => false,
                }
            } else {
                address.parse::<Ipv6Addr>().is_ok()
            };
            if (!prefix.is_empty()
                && !prefix
                    .strip_suffix('@')
                    .is_some_and(|user| valid(user, ";:&=+$,")))
                || !valid_address
                || scope.is_some_and(|id| {
                    id.is_empty()
                        || !id
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.')
                })
                || (!port.is_empty()
                    && !port.strip_prefix(':').is_some_and(|port| {
                        port.is_empty()
                            || (port.bytes().all(|b| b.is_ascii_digit())
                                && port.parse::<i32>().is_ok())
                    }))
            {
                return false;
            }
        } else if !valid(authority, "$,;:@&=+") {
            return false;
        }
        path
    } else {
        path
    };
    valid(path, "/;:@&=+$,") && query.is_none_or(|query| valid(query, URIC))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compound<const N: usize>(entries: [(&str, NbtValue); N]) -> NbtValue {
        let mut map = BTreeMap::new();
        for (k, v) in entries {
            map.insert(k.to_owned(), v);
        }
        NbtValue::Compound(map)
    }

    fn s(text: &str) -> NbtValue {
        NbtValue::String(text.to_owned())
    }

    fn roundtrip(val: NbtValue) -> NbtValue {
        let rewritten = rewrite_text_component_nbt(val);
        let mut w = Writer::new();
        write_nbt_value(&mut w, &rewritten);
        let mut r = Reader::new(&w.data);
        let decoded = read_nbt_value(&mut r).expect("rewritten NBT must round-trip cleanly");
        assert_eq!(r.remaining(), 0, "trailing bytes after round-trip");
        assert_eq!(decoded, rewritten);
        decoded
    }

    #[test]
    fn end_and_empty_list_and_style_only_compound() {
        assert_eq!(roundtrip(NbtValue::End), s(""));
        assert_eq!(roundtrip(NbtValue::List(vec![])), s(""));
        assert_eq!(
            roundtrip(compound([("color", s("red"))])),
            compound([("color", s("red")), ("text", s(""))])
        );
        // Empty `extra` must be removed because source.rs rejects it.
        assert_eq!(
            roundtrip(compound([("text", s("hi")), ("extra", NbtValue::List(vec![]))])),
            compound([("text", s("hi"))])
        );
        // `End` inside compound is stripped rather than writing a premature TAG_End.
        assert_eq!(
            roundtrip(compound([("text", s("hi")), ("junk", NbtValue::End)])),
            compound([("text", s("hi"))])
        );
    }

    #[test]
    fn click_event_variants_and_drops() {
        // open_url: value -> url, case-insensitive http/https
        let open_ok = roundtrip(compound([
            ("text", s("link")),
            (
                "clickEvent",
                compound([("action", s("open_url")), ("value", s("HTTPS://example.org/a?b=1#c"))]),
            ),
        ]));
        assert_eq!(
            open_ok,
            compound([
                ("text", s("link")),
                (
                    "click_event",
                    compound([("action", s("open_url")), ("url", s("HTTPS://example.org/a?b=1#c"))]),
                ),
            ])
        );

        // open_url: invalid scheme or bad percent escape dropped
        for bad_url in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "https://example.org/%zz",
            "http://",
        ] {
            let out = roundtrip(compound([
                ("text", s("bad")),
                (
                    "clickEvent",
                    compound([("action", s("open_url")), ("value", s(bad_url))]),
                ),
            ]));
            assert_eq!(out, compound([("text", s("bad"))]), "{bad_url}");
        }

        // run_command / suggest_command: value -> command; disallowed chars dropped
        for action in ["run_command", "suggest_command"] {
            let ok = roundtrip(compound([
                ("text", s("cmd")),
                (
                    "clickEvent",
                    compound([("action", s(action)), ("value", s("/say hi"))]),
                ),
            ]));
            assert_eq!(
                ok,
                compound([
                    ("text", s("cmd")),
                    (
                        "click_event",
                        compound([("action", s(action)), ("command", s("/say hi"))]),
                    ),
                ])
            );
            let bad = roundtrip(compound([
                ("text", s("cmd")),
                (
                    "clickEvent",
                    compound([("action", s(action)), ("value", s("/say \u{00a7}red"))]),
                ),
            ]));
            assert_eq!(bad, compound([("text", s("cmd"))]));
            let ctrl = roundtrip(compound([
                ("text", s("cmd")),
                (
                    "clickEvent",
                    compound([("action", s(action)), ("value", s("/say\nnow"))]),
                ),
            ]));
            assert_eq!(ctrl, compound([("text", s("cmd"))]));
        }

        // change_page: string or numeric >= 1 -> Int; < 1 or invalid dropped
        assert_eq!(
            roundtrip(compound([
                ("text", s("p")),
                (
                    "clickEvent",
                    compound([("action", s("change_page")), ("value", s("3"))]),
                ),
            ])),
            compound([
                ("text", s("p")),
                (
                    "click_event",
                    compound([("action", s("change_page")), ("page", NbtValue::Int(3))]),
                ),
            ])
        );
        assert_eq!(
            roundtrip(compound([
                ("text", s("p")),
                (
                    "click_event",
                    compound([("action", s("change_page")), ("page", NbtValue::Short(2))]),
                ),
            ])),
            compound([
                ("text", s("p")),
                (
                    "click_event",
                    compound([("action", s("change_page")), ("page", NbtValue::Int(2))]),
                ),
            ])
        );
        for bad_page in [s("0"), s("-2"), s("nope"), NbtValue::Int(0)] {
            let out = roundtrip(compound([
                ("text", s("p")),
                (
                    "clickEvent",
                    compound([("action", s("change_page")), ("value", bad_page)]),
                ),
            ]));
            assert_eq!(out, compound([("text", s("p"))]));
        }

        // copy_to_clipboard: keeps value
        assert_eq!(
            roundtrip(compound([
                ("text", s("c")),
                (
                    "clickEvent",
                    compound([("action", s("copy_to_clipboard")), ("value", s("hello"))]),
                ),
            ])),
            compound([
                ("text", s("c")),
                (
                    "click_event",
                    compound([("action", s("copy_to_clipboard")), ("value", s("hello"))]),
                ),
            ])
        );

        // open_file and unknown actions dropped
        for action in ["open_file", "bogus_action"] {
            assert_eq!(
                roundtrip(compound([
                    ("text", s("x")),
                    ("clickEvent", compound([("action", s(action)), ("value", s("/tmp/a"))])),
                ])),
                compound([("text", s("x"))])
            );
        }
    }

    #[test]
    fn hover_event_show_text_show_item_and_show_entity() {
        // show_text: contents -> value (recursively rewritten)
        let show_text = roundtrip(compound([
            ("text", s("hover")),
            (
                "hoverEvent",
                compound([
                    ("action", s("show_text")),
                    (
                        "contents",
                        compound([
                            ("text", s("inner")),
                            ("bold", s("true")),
                            (
                                "clickEvent",
                                compound([("action", s("run_command")), ("value", s("/help"))]),
                            ),
                        ]),
                    ),
                ]),
            ),
        ]));
        assert_eq!(
            show_text,
            compound([
                ("text", s("hover")),
                (
                    "hover_event",
                    compound([
                        ("action", s("show_text")),
                        (
                            "value",
                            compound([
                                ("text", s("inner")),
                                ("bold", NbtValue::Byte(1)),
                                (
                                    "click_event",
                                    compound([
                                        ("action", s("run_command")),
                                        ("command", s("/help")),
                                    ]),
                                ),
                            ]),
                        ),
                    ]),
                ),
            ])
        );

        // show_item: String contents + chain -> iron_chain rename
        assert_eq!(
            roundtrip(compound([
                ("text", s("item")),
                (
                    "hoverEvent",
                    compound([("action", s("show_item")), ("contents", s("chain"))]),
                ),
            ])),
            compound([
                ("text", s("item")),
                (
                    "hover_event",
                    compound([("action", s("show_item")), ("id", s("minecraft:iron_chain"))]),
                ),
            ])
        );

        // show_item: Compound contents flattened, legacy tag & incompatible/mod/transient stripped,
        // 767 enchantments/unbreakable/dyed_color/custom_model_data upgraded.
        let show_item = roundtrip(compound([
            ("text", s("sword")),
            (
                "hoverEvent",
                compound([
                    ("action", s("show_item")),
                    (
                        "contents",
                        compound([
                            ("id", s("minecraft:chain")),
                            ("count", NbtValue::Byte(3)),
                            ("tag", compound([("display", compound([]))])),
                            (
                                "components",
                                compound([
                                    (
                                        "enchantments",
                                        compound([
                                            (
                                                "levels",
                                                compound([
                                                    ("sharpness", NbtValue::Short(5)),
                                                    ("bad_lvl", NbtValue::Int(0)),
                                                ]),
                                            ),
                                            ("show_in_tooltip", NbtValue::Byte(0)),
                                        ]),
                                    ),
                                    ("unbreakable", compound([("show_in_tooltip", NbtValue::Byte(1))])),
                                    ("dyed_color", compound([("rgb", NbtValue::Int(0x112233))])),
                                    ("custom_model_data", NbtValue::Int(7)),
                                    ("creative_slot_lock", compound([])),
                                    ("!minecraft:map_post_processing", compound([])),
                                    ("!damage", compound([("ignored", NbtValue::Int(1))])),
                                    ("mod:custom_thing", compound([])),
                                    ("custom_data", compound([("bold", NbtValue::Byte(7))])),
                                    (
                                        "custom_name",
                                        compound([("text", s("Excalibur")), ("italic", s("false"))]),
                                    ),
                                    (
                                        "lore",
                                        NbtValue::List(vec![
                                            s("plain"),
                                            compound([("text", s("line2")), ("bold", s("true"))]),
                                        ]),
                                    ),
                                ]),
                            ),
                        ]),
                    ),
                ]),
            ),
        ]));
        assert_eq!(
            show_item,
            compound([
                ("text", s("sword")),
                (
                    "hover_event",
                    compound([
                        ("action", s("show_item")),
                        ("id", s("minecraft:iron_chain")),
                        ("count", NbtValue::Int(3)),
                        (
                            "components",
                            compound([
                                ("!minecraft:damage", compound([])),
                                ("minecraft:custom_data", compound([("bold", NbtValue::Byte(7))])),
                                (
                                    "minecraft:custom_model_data",
                                    compound([("floats", NbtValue::List(vec![NbtValue::Float(7.0)]))]),
                                ),
                                (
                                    "minecraft:custom_name",
                                    compound([
                                        ("text", s("Excalibur")),
                                        ("italic", NbtValue::Byte(0)),
                                    ]),
                                ),
                                ("minecraft:dyed_color", NbtValue::Int(0x112233)),
                                (
                                    "minecraft:enchantments",
                                    compound([("minecraft:sharpness", NbtValue::Int(5))]),
                                ),
                                (
                                    "minecraft:lore",
                                    NbtValue::List(vec![
                                        compound([("text", s("plain"))]),
                                        compound([
                                            ("text", s("line2")),
                                            ("bold", NbtValue::Byte(1)),
                                        ]),
                                    ]),
                                ),
                                ("minecraft:unbreakable", compound([])),
                            ]),
                        ),
                    ]),
                ),
            ])
        );

        // show_item: count 1 omitted, air dropped, invalid id dropped
        assert_eq!(
            roundtrip(compound([
                ("text", s("one")),
                (
                    "hoverEvent",
                    compound([
                        ("action", s("show_item")),
                        ("contents", compound([("id", s("stone")), ("count", NbtValue::Int(1))])),
                    ]),
                ),
            ])),
            compound([
                ("text", s("one")),
                (
                    "hover_event",
                    compound([("action", s("show_item")), ("id", s("minecraft:stone"))]),
                ),
            ])
        );
        assert_eq!(
            roundtrip(compound([
                ("text", s("air")),
                (
                    "hoverEvent",
                    compound([("action", s("show_item")), ("contents", s("minecraft:air"))]),
                ),
            ])),
            compound([("text", s("air"))])
        );

        // show_entity: String UUID -> IntArray[4], type -> id, legacy boat renamed, name rewritten
        let uuid_str = "01234567-89ab-cdef-fedc-ba9876543210";
        let expected_uuid = NbtValue::IntArray(vec![
            0x0123_4567,
            0x89ab_cdef_u32 as i32,
            0xfedc_ba98_u32 as i32,
            0x7654_3210,
        ]);
        assert_eq!(
            roundtrip(compound([
                ("text", s("e")),
                (
                    "hoverEvent",
                    compound([
                        ("action", s("show_entity")),
                        (
                            "contents",
                            compound([
                                ("type", s("boat")),
                                ("id", s(uuid_str)),
                                ("name", compound([("text", s("Bob")), ("italic", s("false"))])),
                            ]),
                        ),
                    ]),
                ),
            ])),
            compound([
                ("text", s("e")),
                (
                    "hover_event",
                    compound([
                        ("action", s("show_entity")),
                        ("id", s("minecraft:oak_boat")),
                        ("uuid", expected_uuid.clone()),
                        (
                            "name",
                            compound([("text", s("Bob")), ("italic", NbtValue::Byte(0))]),
                        ),
                    ]),
                ),
            ])
        );

        // show_entity: IntArray[4] UUID accepted in 767 contents or 777 flattened form
        assert_eq!(
            roundtrip(compound([
                ("text", s("e2")),
                (
                    "hover_event",
                    compound([
                        ("action", s("show_entity")),
                        ("id", s("pig")),
                        ("uuid", expected_uuid.clone()),
                    ]),
                ),
            ])),
            compound([
                ("text", s("e2")),
                (
                    "hover_event",
                    compound([
                        ("action", s("show_entity")),
                        ("id", s("minecraft:pig")),
                        ("uuid", expected_uuid),
                    ]),
                ),
            ])
        );

        // show_entity: invalid UUID drops event
        assert_eq!(
            roundtrip(compound([
                ("text", s("bad_e")),
                (
                    "hoverEvent",
                    compound([
                        ("action", s("show_entity")),
                        (
                            "contents",
                            compound([("type", s("pig")), ("id", NbtValue::IntArray(vec![1, 2]))]),
                        ),
                    ]),
                ),
            ])),
            compound([("text", s("bad_e"))])
        );
    }

    #[test]
    fn nested_extra_with_separator_and_heterogeneous_lists() {
        // Mixed String + Compound in `extra` becomes homogeneous List<Compound>.
        let mixed_extra = roundtrip(compound([
            ("text", s("a")),
            (
                "extra",
                NbtValue::List(vec![
                    s("b"),
                    compound([("text", s("c")), ("bold", s("true"))]),
                    NbtValue::Int(4),
                ]),
            ),
        ]));
        assert_eq!(
            mixed_extra,
            compound([
                ("text", s("a")),
                (
                    "extra",
                    NbtValue::List(vec![
                        compound([("text", s("b"))]),
                        compound([("text", s("c")), ("bold", NbtValue::Byte(1))]),
                        compound([("text", s("4"))]),
                    ]),
                ),
            ])
        );

        // Mixed Int + Compound in `with` becomes homogeneous List<Compound>.
        let mixed_with = roundtrip(compound([
            ("translate", s("chat.test")),
            (
                "with",
                NbtValue::List(vec![
                    NbtValue::Int(42),
                    compound([("text", s("Steve")), ("obfuscated", s("false"))]),
                ]),
            ),
        ]));
        assert_eq!(
            mixed_with,
            compound([
                ("translate", s("chat.test")),
                (
                    "with",
                    NbtValue::List(vec![
                        compound([("text", s("42"))]),
                        compound([("text", s("Steve")), ("obfuscated", NbtValue::Byte(0))]),
                    ]),
                ),
            ])
        );

        // Mixed Int + String in `with` becomes homogeneous List<String>.
        assert_eq!(
            roundtrip(compound([
                ("translate", s("k")),
                ("with", NbtValue::List(vec![NbtValue::Int(1), s("two")])),
            ])),
            compound([
                ("translate", s("k")),
                ("with", NbtValue::List(vec![s("1"), s("two")])),
            ])
        );

        // Selector separator and NBT interpret/plain conflict.
        assert_eq!(
            roundtrip(compound([
                ("selector", s("@a")),
                (
                    "separator",
                    compound([
                        ("text", s(", ")),
                        ("underlined", s("true")),
                        ("strikethrough", s("false")),
                    ]),
                ),
            ])),
            compound([
                ("selector", s("@a")),
                (
                    "separator",
                    compound([
                        ("text", s(", ")),
                        ("underlined", NbtValue::Byte(1)),
                        ("strikethrough", NbtValue::Byte(0)),
                    ]),
                ),
            ])
        );
        assert_eq!(
            roundtrip(compound([
                ("nbt", s("Items")),
                ("storage", s("demo:bag")),
                ("interpret", s("true")),
                ("plain", NbtValue::Byte(1)),
            ])),
            compound([
                ("nbt", s("Items")),
                ("storage", s("demo:bag")),
                ("interpret", NbtValue::Byte(1)),
            ])
        );

        // Root mixed list becomes homogeneous List<Compound>.
        assert_eq!(
            roundtrip(NbtValue::List(vec![
                s("head"),
                compound([("text", s("tail"))]),
            ])),
            NbtValue::List(vec![
                compound([("text", s("head"))]),
                compound([("text", s("tail"))]),
            ])
        );
    }

    #[test]
    fn style_validation_and_rewrite_text_style_nbt() {
        assert_eq!(
            rewrite_text_style_nbt(s("not a style")),
            NbtValue::Compound(BTreeMap::new())
        );
        let style = rewrite_text_style_nbt(compound([
            ("text", s("ignored in style")),
            ("color", s("reset")),
            ("font", s("UPPER:uniform")),
            ("bold", s("yes")),
            ("italic", s("true")),
            (
                "shadow_color",
                NbtValue::List(vec![
                    NbtValue::Int(1),
                    NbtValue::Float(0.5),
                    NbtValue::Double(0.0),
                    NbtValue::Byte(1),
                ]),
            ),
            (
                "clickEvent",
                compound([("action", s("open_url")), ("value", s("https://example.com"))]),
            ),
        ]));
        assert_eq!(
            style,
            compound([
                ("italic", NbtValue::Byte(1)),
                (
                    "shadow_color",
                    NbtValue::List(vec![
                        NbtValue::Float(1.0),
                        NbtValue::Float(0.5),
                        NbtValue::Float(0.0),
                        NbtValue::Float(1.0),
                    ]),
                ),
                (
                    "click_event",
                    compound([("action", s("open_url")), ("url", s("https://example.com"))]),
                ),
            ])
        );

        let mut w = Writer::new();
        write_nbt_value(&mut w, &style);
        let mut r = Reader::new(&w.data);
        assert_eq!(read_nbt_value(&mut r).unwrap(), style);

        // Hex color normalized to uppercase #RRGGBB; font normalized with default namespace.
        assert_eq!(
            rewrite_text_style_nbt(compound([
                ("color", s("#a0f")),
                ("font", s(":uniform")),
                ("insertion", NbtValue::Int(9)),
            ])),
            compound([("color", s("#000A0F")), ("font", s("minecraft:uniform"))])
        );
    }

    #[test]
    fn wire_helpers_and_optional_component() {
        let input = compound([
            ("text", s("hello")),
            (
                "clickEvent",
                compound([("action", s("run_command")), ("value", s("/ping"))]),
            ),
        ]);
        let mut raw = Writer::new();
        write_nbt_value(&mut raw, &input);
        let translated = translate_text_component_bytes(&raw.data).unwrap();
        let mut r = Reader::new(&translated);
        assert_eq!(
            read_nbt_value(&mut r).unwrap(),
            compound([
                ("text", s("hello")),
                (
                    "click_event",
                    compound([("action", s("run_command")), ("command", s("/ping"))]),
                ),
            ])
        );

        // Optional absent
        let mut opt_absent_in = Writer::new();
        opt_absent_in.bool(false);
        let mut opt_absent_out = Writer::new();
        translate_optional_text_component_767_to_777(
            &mut Reader::new(&opt_absent_in.data),
            &mut opt_absent_out,
        )
        .unwrap();
        assert_eq!(opt_absent_out.data, vec![0]);

        // Optional present with End
        let mut opt_end_in = Writer::new();
        opt_end_in.bool(true);
        write_nbt_value(&mut opt_end_in, &NbtValue::End);
        let mut opt_end_out = Writer::new();
        translate_optional_text_component_767_to_777(
            &mut Reader::new(&opt_end_in.data),
            &mut opt_end_out,
        )
        .unwrap();
        let mut rr = Reader::new(&opt_end_out.data);
        assert!(rr.bool().unwrap());
        assert_eq!(read_nbt_value(&mut rr).unwrap(), s(""));
    }
}
