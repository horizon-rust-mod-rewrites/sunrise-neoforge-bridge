//! Exact vanilla Minecraft `1.21.1` (protocol `767`) <-> Sunrise `26.3` (protocol `777`)
//! registry ID, name, block-state-span, ageable-mob, and fluid-bearing-state tables.
//!
//! Generated from official Minecraft `1.21.1` and `26.3` `--reports` (`registries.json` and
//! `blocks.json`) and cross-verified against Sunrise (`sunrise-org/sunrise` @ `ada3964`).
//! At runtime, callers may invoke [`crate::api::load_sunrise_registries_json`] (or set
//! `SUNRISE_REGISTRIES_JSON`) to verify these tables against the installed Sunrise `814d486`
//! build's `registries.json` and install dynamic overrides if any ID drifted.
//!
//! Renamed entries mapped explicitly:
//! - Block & item: `minecraft:chain` -> `minecraft:iron_chain`
//! - Entity types: `minecraft:boat` -> `minecraft:oak_boat`,
//!   `minecraft:chest_boat` -> `minecraft:oak_chest_boat`,
//!   `minecraft:potion` -> `minecraft:splash_potion`
//! - Attributes: `generic.` / `player.` / `zombie.` prefixes stripped (all 31 map cleanly)
//!
//! Unmapped entries removed in `26.3` (return `None` from `767 -> 777` lookups):
//! - `minecraft:block_entity_type`: `minecraft:bed`
//! - `minecraft:command_argument_type`: `minecraft:color`
//! - `minecraft:sound_event`: `minecraft:entity.goat.screaming.horn_break`,
//!   `minecraft:entity.leash_knot.break`, `minecraft:entity.leash_knot.place`,
//!   `minecraft:entity.puffer_fish.ambient`, `minecraft:entity.wolf.howl`,
//!   `minecraft:item.goat_horn.play`

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};

use crate::api::RegistrySyncReport;

#[inline]
fn lookup_run(runs: &[(u32, u32, u32)], id: u32) -> Option<u32> {
    let idx = runs.partition_point(|&(src, _, _)| src <= id);
    if idx == 0 {
        return None;
    }
    let (src, len, dst) = runs[idx - 1];
    let offset = id - src;
    if offset < len {
        Some(dst + offset)
    } else {
        None
    }
}

#[inline]
fn lookup_run_i32(runs: &[(u32, u32, u32)], id: i32) -> Option<i32> {
    let id = u32::try_from(id).ok()?;
    lookup_run(runs, id).map(|mapped| mapped as i32)
}

#[inline]
fn strip_minecraft_prefix(name: &str) -> Option<&str> {
    if let Some((ns, path)) = name.split_once(':') {
        if ns.is_empty() || ns == "minecraft" {
            Some(path)
        } else {
            None
        }
    } else {
        Some(name)
    }
}

#[inline]
fn normalize_command_arg_key(name: &str) -> Option<&str> {
    if let Some((ns, path)) = name.split_once(':') {
        match ns {
            "" | "minecraft" => Some(path),
            "brigadier" => Some(name),
            _ => None,
        }
    } else {
        Some(name)
    }
}

#[inline]
fn lookup_name_i32(table: &[(&str, i32)], name: &str) -> Option<i32> {
    let path = strip_minecraft_prefix(name)?;
    let idx = table.binary_search_by_key(&path, |&(k, _)| k).ok()?;
    Some(table[idx].1)
}

#[inline]
fn lookup_name_767(table: &[&'static str], id: i32) -> Option<&'static str> {
    let idx = usize::try_from(id).ok()?;
    table.get(idx).copied()
}

#[inline]
fn in_sorted_ranges(ranges: &[(u32, u32)], value: u32) -> bool {
    let idx = ranges.partition_point(|&(start, _)| start <= value);
    if idx == 0 {
        return false;
    }
    value <= ranges[idx - 1].1
}

// ---------------------------------------------------------------------------
// Blocks (`minecraft:block`: 1060 in 767, 1286 in 777)
// ---------------------------------------------------------------------------

const BLOCK_RUNS_767_TO_777: &[(u32, u32, u32)] = &[
    (0, 20, 0), (20, 1, 22), (21, 9, 24), (30, 1, 34),
    (31, 22, 36), (53, 1, 59), (54, 9, 61), (63, 2, 71),
    (65, 9, 74), (74, 7, 84), (81, 1, 92), (82, 7, 94),
    (89, 1, 102), (90, 29, 106), (119, 7, 136), (126, 20, 147),
    (146, 2, 199), (148, 21, 202), (169, 7, 236), (176, 17, 244),
    (193, 1, 262), (194, 12, 264), (206, 1, 277), (207, 8, 279),
    (215, 3, 288), (218, 8, 292), (226, 1, 301), (227, 13, 303),
    (240, 1, 317), (241, 10, 319), (251, 11, 330), (262, 29, 343),
    (291, 1, 373), (292, 17, 375), (309, 1, 400), (310, 9, 409),
    (319, 6, 419), (325, 16, 431), (341, 23, 448), (364, 3, 473),
    (367, 25, 477), (392, 1, 503), (393, 67, 505), (460, 1, 573),
    (461, 85, 575), (546, 1, 661), (547, 3, 663), (550, 1, 678),
    (551, 11, 666), (562, 1, 716), (563, 1, 677), (564, 9, 679),
    (573, 1, 689), (574, 7, 691), (581, 1, 699), (582, 7, 701),
    (589, 1, 709), (590, 5, 711), (595, 67, 717), (662, 21, 816),
    (683, 103, 838), (786, 48, 949), (834, 89, 999), (923, 13, 1115),
    (936, 2, 1132), (938, 1, 1137), (939, 1, 1136), (940, 1, 1135),
    (941, 1, 1134), (942, 1, 1145), (943, 1, 1144), (944, 1, 1143),
    (945, 1, 1142), (946, 1, 1149), (947, 1, 1148), (948, 1, 1147),
    (949, 1, 1146), (950, 1, 1153), (951, 1, 1152), (952, 1, 1151),
    (953, 1, 1150), (954, 1, 1161), (955, 1, 1160), (956, 1, 1159),
    (957, 1, 1158), (958, 1, 1128), (959, 1, 1130), (960, 1, 1129),
    (961, 1, 1131), (962, 1, 1141), (963, 1, 1140), (964, 1, 1139),
    (965, 1, 1138), (966, 1, 1157), (967, 1, 1156), (968, 1, 1155),
    (969, 1, 1154), (970, 1, 1165), (971, 1, 1164), (972, 1, 1163),
    (973, 1, 1162), (974, 2, 1166), (976, 1, 1169), (977, 1, 1168),
    (978, 2, 1170), (980, 1, 1173), (981, 1, 1172), (982, 2, 1174),
    (984, 1, 1177), (985, 1, 1176), (986, 2, 1178), (988, 1, 1181),
    (989, 1, 1180), (990, 16, 1182), (1006, 1, 1214), (1007, 1, 1223),
    (1008, 1, 1222), (1009, 7, 1225), (1016, 44, 1234),
];

const BLOCK_NAME_TO_777: &[(&str, u32)] = &[
    ("acacia_button", 499), ("acacia_door", 705), ("acacia_fence", 695),
    ("acacia_fence_gate", 685), ("acacia_hanging_sign", 283), ("acacia_leaves", 98),
    ("acacia_log", 55), ("acacia_planks", 17), ("acacia_pressure_plate", 313),
    ("acacia_sapling", 30), ("acacia_shelf", 223), ("acacia_sign", 257),
    ("acacia_slab", 657), ("acacia_stairs", 569), ("acacia_trapdoor", 369),
    ("acacia_wall_hanging_sign", 296), ("acacia_wall_sign", 272), ("acacia_wood", 79),
    ("activator_rail", 535), ("air", 0), ("allium", 205),
    ("amethyst_block", 1068), ("amethyst_cluster", 1070), ("ancient_debris", 1006),
    ("andesite", 6), ("andesite_slab", 910), ("andesite_stairs", 897),
    ("andesite_wall", 922), ("anvil", 520), ("attached_melon_stem", 413),
    ("attached_pumpkin_stem", 412), ("azalea", 1228), ("azalea_leaves", 106),
    ("azure_bluet", 206), ("bamboo", 882), ("bamboo_block", 63),
    ("bamboo_button", 505), ("bamboo_door", 711), ("bamboo_fence", 701),
    ("bamboo_fence_gate", 691), ("bamboo_hanging_sign", 292), ("bamboo_mosaic", 25),
    ("bamboo_mosaic_slab", 664), ("bamboo_mosaic_stairs", 576), ("bamboo_planks", 24),
    ("bamboo_pressure_plate", 319), ("bamboo_sapling", 881), ("bamboo_shelf", 224),
    ("bamboo_sign", 264), ("bamboo_slab", 663), ("bamboo_stairs", 575),
    ("bamboo_trapdoor", 375), ("bamboo_wall_hanging_sign", 305), ("bamboo_wall_sign", 279),
    ("barrel", 929), ("barrier", 578), ("basalt", 337),
    ("beacon", 459), ("bedrock", 36), ("bee_nest", 1001),
    ("beehive", 1002), ("beetroots", 723), ("bell", 938),
    ("big_dripleaf", 1235), ("big_dripleaf_stem", 1236), ("birch_button", 497),
    ("birch_door", 703), ("birch_fence", 693), ("birch_fence_gate", 683),
    ("birch_hanging_sign", 282), ("birch_leaves", 96), ("birch_log", 53),
    ("birch_planks", 15), ("birch_pressure_plate", 311), ("birch_sapling", 28),
    ("birch_shelf", 225), ("birch_sign", 256), ("birch_slab", 655),
    ("birch_stairs", 456), ("birch_trapdoor", 367), ("birch_wall_hanging_sign", 295),
    ("birch_wall_sign", 271), ("birch_wood", 77), ("black_banner", 632),
    ("black_bed", 134), ("black_candle", 1050), ("black_candle_cake", 1067),
    ("black_carpet", 607), ("black_concrete", 783), ("black_concrete_powder", 831),
    ("black_concrete_slab", 815), ("black_concrete_stairs", 799), ("black_glazed_terracotta", 767),
    ("black_shulker_box", 751), ("black_stained_glass", 364), ("black_stained_glass_pane", 568),
    ("black_terracotta", 552), ("black_wall_banner", 648), ("black_wool", 166),
    ("black_wool_slab", 198), ("black_wool_stairs", 182), ("blackstone", 1014),
    ("blackstone_slab", 1017), ("blackstone_stairs", 1015), ("blackstone_wall", 1016),
    ("blast_furnace", 931), ("blue_banner", 628), ("blue_bed", 130),
    ("blue_candle", 1046), ("blue_candle_cake", 1063), ("blue_carpet", 603),
    ("blue_concrete", 779), ("blue_concrete_powder", 827), ("blue_concrete_slab", 811),
    ("blue_concrete_stairs", 795), ("blue_glazed_terracotta", 763), ("blue_ice", 879),
    ("blue_orchid", 204), ("blue_shulker_box", 747), ("blue_stained_glass", 360),
    ("blue_stained_glass_pane", 564), ("blue_terracotta", 548), ("blue_wall_banner", 644),
    ("blue_wool", 162), ("blue_wool_slab", 194), ("blue_wool_stairs", 178),
    ("bone_block", 732), ("bookshelf", 221), ("brain_coral", 854),
    ("brain_coral_block", 844), ("brain_coral_fan", 864), ("brain_coral_wall_fan", 874),
    ("brewing_stand", 436), ("brick_slab", 670), ("brick_stairs", 420),
    ("brick_wall", 914), ("bricks", 219), ("brown_banner", 629),
    ("brown_bed", 131), ("brown_candle", 1047), ("brown_candle_cake", 1064),
    ("brown_carpet", 604), ("brown_concrete", 780), ("brown_concrete_powder", 828),
    ("brown_concrete_slab", 812), ("brown_concrete_stairs", 796), ("brown_glazed_terracotta", 764),
    ("brown_mushroom", 215), ("brown_mushroom_block", 388), ("brown_shulker_box", 748),
    ("brown_stained_glass", 361), ("brown_stained_glass_pane", 565), ("brown_terracotta", 549),
    ("brown_wall_banner", 645), ("brown_wool", 163), ("brown_wool_slab", 195),
    ("brown_wool_stairs", 179), ("bubble_column", 886), ("bubble_coral", 855),
    ("bubble_coral_block", 845), ("bubble_coral_fan", 865), ("bubble_coral_wall_fan", 875),
    ("budding_amethyst", 1069), ("bush", 143), ("cactus", 328),
    ("cactus_flower", 329), ("cake", 347), ("calcite", 1115),
    ("calibrated_sculk_sensor", 1119), ("campfire", 949), ("candle", 1034),
    ("candle_cake", 1051), ("carrots", 493), ("cartography_table", 932),
    ("carved_pumpkin", 345), ("cauldron", 437), ("cave_air", 885),
    ("cave_vines", 1225), ("cave_vines_plant", 1226), ("chain_command_block", 727),
    ("cherry_button", 500), ("cherry_door", 706), ("cherry_fence", 696),
    ("cherry_fence_gate", 686), ("cherry_hanging_sign", 284), ("cherry_leaves", 99),
    ("cherry_log", 56), ("cherry_planks", 18), ("cherry_pressure_plate", 314),
    ("cherry_sapling", 31), ("cherry_shelf", 226), ("cherry_sign", 258),
    ("cherry_slab", 658), ("cherry_stairs", 570), ("cherry_trapdoor", 370),
    ("cherry_wall_hanging_sign", 297), ("cherry_wall_sign", 273), ("cherry_wood", 80),
    ("chest", 245), ("chipped_anvil", 521), ("chiseled_bookshelf", 222),
    ("chiseled_cinnabar", 1114), ("chiseled_copper", 1142), ("chiseled_deepslate", 1258),
    ("chiseled_nether_bricks", 1031), ("chiseled_polished_blackstone", 1021), ("chiseled_quartz_block", 532),
    ("chiseled_red_sandstone", 650), ("chiseled_resin_bricks", 430), ("chiseled_sandstone", 116),
    ("chiseled_stone_bricks", 379), ("chiseled_sulfur", 1101), ("chiseled_tuff", 1082),
    ("chiseled_tuff_bricks", 1087), ("chorus_flower", 714), ("chorus_plant", 713),
    ("cinnabar", 1102), ("cinnabar_brick_slab", 1111), ("cinnabar_brick_stairs", 1112),
    ("cinnabar_brick_wall", 1113), ("cinnabar_bricks", 1110), ("cinnabar_slab", 1103),
    ("cinnabar_stairs", 1104), ("cinnabar_wall", 1105), ("clay", 330),
    ("closed_eyeblossom", 1282), ("coal_block", 609), ("coal_ore", 48),
    ("coarse_dirt", 10), ("cobbled_deepslate", 1242), ("cobbled_deepslate_slab", 1244),
    ("cobbled_deepslate_stairs", 1243), ("cobbled_deepslate_wall", 1245), ("cobblestone", 12),
    ("cobblestone_slab", 669), ("cobblestone_stairs", 268), ("cobblestone_wall", 460),
    ("cobweb", 139), ("cocoa", 446), ("command_block", 458),
    ("comparator", 526), ("composter", 999), ("conduit", 880),
    ("copper_bars", 392), ("copper_block", 1124), ("copper_bulb", 1190),
    ("copper_chain", 401), ("copper_chest", 1198), ("copper_door", 1166),
    ("copper_golem_statue", 1206), ("copper_grate", 1182), ("copper_lantern", 941),
    ("copper_ore", 1132), ("copper_torch", 341), ("copper_trapdoor", 1174),
    ("copper_wall_torch", 342), ("cornflower", 212), ("cracked_deepslate_bricks", 1259),
    ("cracked_deepslate_tiles", 1260), ("cracked_nether_bricks", 1032), ("cracked_polished_blackstone_bricks", 1020),
    ("cracked_stone_bricks", 378), ("crafter", 1274), ("crafting_table", 250),
    ("creaking_heart", 243), ("creeper_head", 514), ("creeper_wall_head", 515),
    ("crimson_button", 987), ("crimson_door", 989), ("crimson_fence", 979),
    ("crimson_fence_gate", 983), ("crimson_fungus", 966), ("crimson_hanging_sign", 288),
    ("crimson_hyphae", 963), ("crimson_nylium", 965), ("crimson_planks", 973),
    ("crimson_pressure_plate", 977), ("crimson_roots", 972), ("crimson_shelf", 227),
    ("crimson_sign", 991), ("crimson_slab", 975), ("crimson_stairs", 985),
    ("crimson_stem", 961), ("crimson_trapdoor", 981), ("crimson_wall_hanging_sign", 303),
    ("crimson_wall_sign", 993), ("crying_obsidian", 1007), ("cut_copper", 1134),
    ("cut_copper_slab", 1158), ("cut_copper_stairs", 1150), ("cut_red_sandstone", 651),
    ("cut_red_sandstone_slab", 676), ("cut_sandstone", 117), ("cut_sandstone_slab", 667),
    ("cyan_banner", 626), ("cyan_bed", 128), ("cyan_candle", 1044),
    ("cyan_candle_cake", 1061), ("cyan_carpet", 601), ("cyan_concrete", 777),
    ("cyan_concrete_powder", 825), ("cyan_concrete_slab", 809), ("cyan_concrete_stairs", 793),
    ("cyan_glazed_terracotta", 761), ("cyan_shulker_box", 745), ("cyan_stained_glass", 358),
    ("cyan_stained_glass_pane", 562), ("cyan_terracotta", 546), ("cyan_wall_banner", 642),
    ("cyan_wool", 160), ("cyan_wool_slab", 192), ("cyan_wool_stairs", 176),
    ("damaged_anvil", 522), ("dandelion", 200), ("dark_oak_button", 501),
    ("dark_oak_door", 707), ("dark_oak_fence", 697), ("dark_oak_fence_gate", 687),
    ("dark_oak_hanging_sign", 286), ("dark_oak_leaves", 100), ("dark_oak_log", 57),
    ("dark_oak_planks", 19), ("dark_oak_pressure_plate", 315), ("dark_oak_sapling", 32),
    ("dark_oak_shelf", 228), ("dark_oak_sign", 260), ("dark_oak_slab", 659),
    ("dark_oak_stairs", 571), ("dark_oak_trapdoor", 371), ("dark_oak_wall_hanging_sign", 299),
    ("dark_oak_wall_sign", 275), ("dark_oak_wood", 81), ("dark_prismarine", 583),
    ("dark_prismarine_slab", 589), ("dark_prismarine_stairs", 586), ("daylight_detector", 527),
    ("dead_brain_coral", 849), ("dead_brain_coral_block", 839), ("dead_brain_coral_fan", 859),
    ("dead_brain_coral_wall_fan", 869), ("dead_bubble_coral", 850), ("dead_bubble_coral_block", 840),
    ("dead_bubble_coral_fan", 860), ("dead_bubble_coral_wall_fan", 870), ("dead_bush", 142),
    ("dead_fire_coral", 851), ("dead_fire_coral_block", 841), ("dead_fire_coral_fan", 861),
    ("dead_fire_coral_wall_fan", 871), ("dead_horn_coral", 852), ("dead_horn_coral_block", 842),
    ("dead_horn_coral_fan", 862), ("dead_horn_coral_wall_fan", 872), ("dead_tube_coral", 848),
    ("dead_tube_coral_block", 838), ("dead_tube_coral_fan", 858), ("dead_tube_coral_wall_fan", 868),
    ("decorated_pot", 1273), ("deepslate", 1241), ("deepslate_brick_slab", 1256),
    ("deepslate_brick_stairs", 1255), ("deepslate_brick_wall", 1257), ("deepslate_bricks", 1254),
    ("deepslate_coal_ore", 49), ("deepslate_copper_ore", 1133), ("deepslate_diamond_ore", 248),
    ("deepslate_emerald_ore", 450), ("deepslate_gold_ore", 45), ("deepslate_iron_ore", 47),
    ("deepslate_lapis_ore", 112), ("deepslate_redstone_ore", 321), ("deepslate_tile_slab", 1252),
    ("deepslate_tile_stairs", 1251), ("deepslate_tile_wall", 1253), ("deepslate_tiles", 1250),
    ("detector_rail", 137), ("diamond_block", 249), ("diamond_ore", 247),
    ("diorite", 4), ("diorite_slab", 913), ("diorite_stairs", 900),
    ("diorite_wall", 926), ("dirt", 9), ("dirt_path", 724),
    ("dispenser", 114), ("dragon_egg", 444), ("dragon_head", 516),
    ("dragon_wall_head", 517), ("dried_ghast", 837), ("dried_kelp_block", 834),
    ("dripstone_block", 1222), ("dropper", 536), ("emerald_block", 454),
    ("emerald_ore", 449), ("enchanting_table", 435), ("end_gateway", 725),
    ("end_portal", 441), ("end_portal_frame", 442), ("end_rod", 712),
    ("end_stone", 443), ("end_stone_brick_slab", 906), ("end_stone_brick_stairs", 892),
    ("end_stone_brick_wall", 925), ("end_stone_bricks", 719), ("ender_chest", 451),
    ("exposed_chiseled_copper", 1143), ("exposed_copper", 1125), ("exposed_copper_bars", 393),
    ("exposed_copper_bulb", 1191), ("exposed_copper_chain", 402), ("exposed_copper_chest", 1199),
    ("exposed_copper_door", 1167), ("exposed_copper_golem_statue", 1207), ("exposed_copper_grate", 1183),
    ("exposed_copper_lantern", 942), ("exposed_copper_trapdoor", 1175), ("exposed_cut_copper", 1135),
    ("exposed_cut_copper_slab", 1159), ("exposed_cut_copper_stairs", 1151), ("exposed_lightning_rod", 1215),
    ("farmland", 252), ("fern", 141), ("fire", 240),
    ("fire_coral", 856), ("fire_coral_block", 846), ("fire_coral_fan", 866),
    ("fire_coral_wall_fan", 876), ("firefly_bush", 1285), ("fletching_table", 933),
    ("flower_pot", 462), ("flowering_azalea", 1229), ("flowering_azalea_leaves", 107),
    ("frogspawn", 1271), ("frosted_ice", 728), ("furnace", 253),
    ("gilded_blackstone", 1025), ("glass", 110), ("glass_pane", 409),
    ("glow_lichen", 417), ("glowstone", 343), ("gold_block", 217),
    ("gold_ore", 44), ("golden_dandelion", 201), ("granite", 2),
    ("granite_slab", 909), ("granite_stairs", 896), ("granite_wall", 918),
    ("grass_block", 8), ("gravel", 42), ("gray_banner", 624),
    ("gray_bed", 126), ("gray_candle", 1042), ("gray_candle_cake", 1059),
    ("gray_carpet", 599), ("gray_concrete", 775), ("gray_concrete_powder", 823),
    ("gray_concrete_slab", 807), ("gray_concrete_stairs", 791), ("gray_glazed_terracotta", 759),
    ("gray_shulker_box", 743), ("gray_stained_glass", 356), ("gray_stained_glass_pane", 560),
    ("gray_terracotta", 544), ("gray_wall_banner", 640), ("gray_wool", 158),
    ("gray_wool_slab", 190), ("gray_wool_stairs", 174), ("green_banner", 630),
    ("green_bed", 132), ("green_candle", 1048), ("green_candle_cake", 1065),
    ("green_carpet", 605), ("green_concrete", 781), ("green_concrete_powder", 829),
    ("green_concrete_slab", 813), ("green_concrete_stairs", 797), ("green_glazed_terracotta", 765),
    ("green_shulker_box", 749), ("green_stained_glass", 362), ("green_stained_glass_pane", 566),
    ("green_terracotta", 550), ("green_wall_banner", 646), ("green_wool", 164),
    ("green_wool_slab", 196), ("green_wool_stairs", 180), ("grindstone", 934),
    ("hanging_roots", 1238), ("hay_block", 591), ("heavy_core", 1277),
    ("heavy_weighted_pressure_plate", 525), ("honey_block", 1003), ("honeycomb_block", 1004),
    ("hopper", 530), ("horn_coral", 857), ("horn_coral_block", 847),
    ("horn_coral_fan", 867), ("horn_coral_wall_fan", 877), ("ice", 326),
    ("infested_chiseled_stone_bricks", 387), ("infested_cobblestone", 383), ("infested_cracked_stone_bricks", 386),
    ("infested_deepslate", 1261), ("infested_mossy_stone_bricks", 385), ("infested_stone", 382),
    ("infested_stone_bricks", 384), ("iron_bars", 391), ("iron_block", 218),
    ("iron_chain", 400), ("iron_door", 308), ("iron_ore", 46),
    ("iron_trapdoor", 580), ("jack_o_lantern", 346), ("jigsaw", 996),
    ("jukebox", 332), ("jungle_button", 498), ("jungle_door", 704),
    ("jungle_fence", 694), ("jungle_fence_gate", 684), ("jungle_hanging_sign", 285),
    ("jungle_leaves", 97), ("jungle_log", 54), ("jungle_planks", 16),
    ("jungle_pressure_plate", 312), ("jungle_sapling", 29), ("jungle_shelf", 229),
    ("jungle_sign", 259), ("jungle_slab", 656), ("jungle_stairs", 457),
    ("jungle_trapdoor", 368), ("jungle_wall_hanging_sign", 298), ("jungle_wall_sign", 274),
    ("jungle_wood", 78), ("kelp", 832), ("kelp_plant", 833),
    ("ladder", 266), ("lantern", 939), ("lapis_block", 113),
    ("lapis_ore", 111), ("large_amethyst_bud", 1071), ("large_fern", 616),
    ("lava", 38), ("lava_cauldron", 439), ("leaf_litter", 1233),
    ("lectern", 935), ("lever", 306), ("light", 579),
    ("light_blue_banner", 620), ("light_blue_bed", 122), ("light_blue_candle", 1038),
    ("light_blue_candle_cake", 1055), ("light_blue_carpet", 595), ("light_blue_concrete", 771),
    ("light_blue_concrete_powder", 819), ("light_blue_concrete_slab", 803), ("light_blue_concrete_stairs", 787),
    ("light_blue_glazed_terracotta", 755), ("light_blue_shulker_box", 739), ("light_blue_stained_glass", 352),
    ("light_blue_stained_glass_pane", 556), ("light_blue_terracotta", 540), ("light_blue_wall_banner", 636),
    ("light_blue_wool", 154), ("light_blue_wool_slab", 186), ("light_blue_wool_stairs", 170),
    ("light_gray_banner", 625), ("light_gray_bed", 127), ("light_gray_candle", 1043),
    ("light_gray_candle_cake", 1060), ("light_gray_carpet", 600), ("light_gray_concrete", 776),
    ("light_gray_concrete_powder", 824), ("light_gray_concrete_slab", 808), ("light_gray_concrete_stairs", 792),
    ("light_gray_glazed_terracotta", 760), ("light_gray_shulker_box", 744), ("light_gray_stained_glass", 357),
    ("light_gray_stained_glass_pane", 561), ("light_gray_terracotta", 545), ("light_gray_wall_banner", 641),
    ("light_gray_wool", 159), ("light_gray_wool_slab", 191), ("light_gray_wool_stairs", 175),
    ("light_weighted_pressure_plate", 524), ("lightning_rod", 1214), ("lilac", 612),
    ("lily_of_the_valley", 214), ("lily_pad", 424), ("lime_banner", 622),
    ("lime_bed", 124), ("lime_candle", 1040), ("lime_candle_cake", 1057),
    ("lime_carpet", 597), ("lime_concrete", 773), ("lime_concrete_powder", 821),
    ("lime_concrete_slab", 805), ("lime_concrete_stairs", 789), ("lime_glazed_terracotta", 757),
    ("lime_shulker_box", 741), ("lime_stained_glass", 354), ("lime_stained_glass_pane", 558),
    ("lime_terracotta", 542), ("lime_wall_banner", 638), ("lime_wool", 156),
    ("lime_wool_slab", 188), ("lime_wool_stairs", 172), ("lodestone", 1013),
    ("loom", 928), ("magenta_banner", 619), ("magenta_bed", 121),
    ("magenta_candle", 1037), ("magenta_candle_cake", 1054), ("magenta_carpet", 594),
    ("magenta_concrete", 770), ("magenta_concrete_powder", 818), ("magenta_concrete_slab", 802),
    ("magenta_concrete_stairs", 786), ("magenta_glazed_terracotta", 754), ("magenta_shulker_box", 738),
    ("magenta_stained_glass", 351), ("magenta_stained_glass_pane", 555), ("magenta_terracotta", 539),
    ("magenta_wall_banner", 635), ("magenta_wool", 153), ("magenta_wool_slab", 185),
    ("magenta_wool_stairs", 169), ("magma_block", 729), ("mangrove_button", 503),
    ("mangrove_door", 709), ("mangrove_fence", 699), ("mangrove_fence_gate", 689),
    ("mangrove_hanging_sign", 290), ("mangrove_leaves", 102), ("mangrove_log", 59),
    ("mangrove_planks", 22), ("mangrove_pressure_plate", 317), ("mangrove_propagule", 34),
    ("mangrove_roots", 61), ("mangrove_shelf", 230), ("mangrove_sign", 262),
    ("mangrove_slab", 661), ("mangrove_stairs", 573), ("mangrove_trapdoor", 373),
    ("mangrove_wall_hanging_sign", 301), ("mangrove_wall_sign", 277), ("mangrove_wood", 82),
    ("medium_amethyst_bud", 1072), ("melon", 411), ("melon_stem", 415),
    ("moss_block", 1234), ("moss_carpet", 1230), ("mossy_cobblestone", 236),
    ("mossy_cobblestone_slab", 905), ("mossy_cobblestone_stairs", 891), ("mossy_cobblestone_wall", 461),
    ("mossy_stone_brick_slab", 903), ("mossy_stone_brick_stairs", 889), ("mossy_stone_brick_wall", 917),
    ("mossy_stone_bricks", 377), ("moving_piston", 199), ("mud", 1240),
    ("mud_brick_slab", 672), ("mud_brick_stairs", 422), ("mud_brick_wall", 920),
    ("mud_bricks", 381), ("muddy_mangrove_roots", 62), ("mushroom_stem", 390),
    ("mycelium", 423), ("nether_brick_fence", 432), ("nether_brick_slab", 673),
    ("nether_brick_stairs", 433), ("nether_brick_wall", 921), ("nether_bricks", 431),
    ("nether_gold_ore", 50), ("nether_portal", 344), ("nether_quartz_ore", 529),
    ("nether_sprouts", 960), ("nether_wart", 434), ("nether_wart_block", 730),
    ("netherite_block", 1005), ("netherrack", 334), ("note_block", 118),
    ("oak_button", 495), ("oak_door", 265), ("oak_fence", 333),
    ("oak_fence_gate", 419), ("oak_hanging_sign", 280), ("oak_leaves", 94),
    ("oak_log", 51), ("oak_planks", 13), ("oak_pressure_plate", 309),
    ("oak_sapling", 26), ("oak_shelf", 231), ("oak_sign", 254),
    ("oak_slab", 653), ("oak_stairs", 244), ("oak_trapdoor", 365),
    ("oak_wall_hanging_sign", 293), ("oak_wall_sign", 269), ("oak_wood", 75),
    ("observer", 734), ("obsidian", 237), ("ochre_froglight", 1268),
    ("open_eyeblossom", 1281), ("orange_banner", 618), ("orange_bed", 120),
    ("orange_candle", 1036), ("orange_candle_cake", 1053), ("orange_carpet", 593),
    ("orange_concrete", 769), ("orange_concrete_powder", 817), ("orange_concrete_slab", 801),
    ("orange_concrete_stairs", 785), ("orange_glazed_terracotta", 753), ("orange_poplar_leaves", 104),
    ("orange_shulker_box", 737), ("orange_stained_glass", 350), ("orange_stained_glass_pane", 554),
    ("orange_terracotta", 538), ("orange_tulip", 208), ("orange_wall_banner", 634),
    ("orange_wool", 152), ("orange_wool_slab", 184), ("orange_wool_stairs", 168),
    ("oxeye_daisy", 211), ("oxidized_chiseled_copper", 1145), ("oxidized_copper", 1127),
    ("oxidized_copper_bars", 395), ("oxidized_copper_bulb", 1193), ("oxidized_copper_chain", 404),
    ("oxidized_copper_chest", 1201), ("oxidized_copper_door", 1169), ("oxidized_copper_golem_statue", 1209),
    ("oxidized_copper_grate", 1185), ("oxidized_copper_lantern", 944), ("oxidized_copper_trapdoor", 1177),
    ("oxidized_cut_copper", 1137), ("oxidized_cut_copper_slab", 1161), ("oxidized_cut_copper_stairs", 1153),
    ("oxidized_lightning_rod", 1217), ("packed_ice", 610), ("packed_mud", 380),
    ("pale_hanging_moss", 1280), ("pale_moss_block", 1278), ("pale_moss_carpet", 1279),
    ("pale_oak_button", 502), ("pale_oak_door", 708), ("pale_oak_fence", 698),
    ("pale_oak_fence_gate", 688), ("pale_oak_hanging_sign", 287), ("pale_oak_leaves", 101),
    ("pale_oak_log", 58), ("pale_oak_planks", 21), ("pale_oak_pressure_plate", 316),
    ("pale_oak_sapling", 33), ("pale_oak_shelf", 232), ("pale_oak_sign", 261),
    ("pale_oak_slab", 660), ("pale_oak_stairs", 572), ("pale_oak_trapdoor", 372),
    ("pale_oak_wall_hanging_sign", 300), ("pale_oak_wall_sign", 276), ("pale_oak_wood", 20),
    ("pearlescent_froglight", 1270), ("peony", 614), ("petrified_oak_slab", 668),
    ("piglin_head", 518), ("piglin_wall_head", 519), ("pink_banner", 623),
    ("pink_bed", 125), ("pink_candle", 1041), ("pink_candle_cake", 1058),
    ("pink_carpet", 598), ("pink_concrete", 774), ("pink_concrete_powder", 822),
    ("pink_concrete_slab", 806), ("pink_concrete_stairs", 790), ("pink_glazed_terracotta", 758),
    ("pink_petals", 1231), ("pink_shulker_box", 742), ("pink_stained_glass", 355),
    ("pink_stained_glass_pane", 559), ("pink_terracotta", 543), ("pink_tulip", 210),
    ("pink_wall_banner", 639), ("pink_wool", 157), ("pink_wool_slab", 189),
    ("pink_wool_stairs", 173), ("piston", 149), ("piston_head", 150),
    ("pitcher_crop", 721), ("pitcher_plant", 722), ("player_head", 512),
    ("player_wall_head", 513), ("podzol", 11), ("pointed_dripstone", 1223),
    ("polished_andesite", 7), ("polished_andesite_slab", 912), ("polished_andesite_stairs", 899),
    ("polished_basalt", 338), ("polished_blackstone", 1018), ("polished_blackstone_brick_slab", 1022),
    ("polished_blackstone_brick_stairs", 1023), ("polished_blackstone_brick_wall", 1024), ("polished_blackstone_bricks", 1019),
    ("polished_blackstone_button", 1029), ("polished_blackstone_pressure_plate", 1028), ("polished_blackstone_slab", 1027),
    ("polished_blackstone_stairs", 1026), ("polished_blackstone_wall", 1030), ("polished_cinnabar", 1106),
    ("polished_cinnabar_slab", 1107), ("polished_cinnabar_stairs", 1108), ("polished_cinnabar_wall", 1109),
    ("polished_deepslate", 1246), ("polished_deepslate_slab", 1248), ("polished_deepslate_stairs", 1247),
    ("polished_deepslate_wall", 1249), ("polished_diorite", 5), ("polished_diorite_slab", 904),
    ("polished_diorite_stairs", 890), ("polished_granite", 3), ("polished_granite_slab", 901),
    ("polished_granite_stairs", 887), ("polished_sulfur", 1093), ("polished_sulfur_slab", 1094),
    ("polished_sulfur_stairs", 1095), ("polished_sulfur_wall", 1096), ("polished_tuff", 1078),
    ("polished_tuff_slab", 1079), ("polished_tuff_stairs", 1080), ("polished_tuff_wall", 1081),
    ("poplar_button", 504), ("poplar_door", 710), ("poplar_fence", 700),
    ("poplar_fence_gate", 690), ("poplar_hanging_sign", 291), ("poplar_log", 60),
    ("poplar_planks", 23), ("poplar_pressure_plate", 318), ("poplar_sapling", 35),
    ("poplar_shelf", 233), ("poplar_sign", 263), ("poplar_slab", 662),
    ("poplar_stairs", 574), ("poplar_trapdoor", 374), ("poplar_wall_hanging_sign", 302),
    ("poplar_wall_sign", 278), ("poplar_wood", 83), ("poppy", 203),
    ("potatoes", 494), ("potent_sulfur", 1089), ("potted_acacia_sapling", 468),
    ("potted_allium", 479), ("potted_azalea_bush", 1266), ("potted_azure_bluet", 480),
    ("potted_bamboo", 883), ("potted_birch_sapling", 466), ("potted_blue_orchid", 478),
    ("potted_brown_mushroom", 490), ("potted_cactus", 492), ("potted_cherry_sapling", 469),
    ("potted_closed_eyeblossom", 1284), ("potted_cornflower", 486), ("potted_crimson_fungus", 1009),
    ("potted_crimson_roots", 1011), ("potted_dandelion", 475), ("potted_dark_oak_sapling", 470),
    ("potted_dead_bush", 491), ("potted_fern", 474), ("potted_flowering_azalea_bush", 1267),
    ("potted_golden_dandelion", 476), ("potted_jungle_sapling", 467), ("potted_lily_of_the_valley", 487),
    ("potted_mangrove_propagule", 473), ("potted_oak_sapling", 464), ("potted_open_eyeblossom", 1283),
    ("potted_orange_tulip", 482), ("potted_oxeye_daisy", 485), ("potted_pale_oak_sapling", 471),
    ("potted_pink_tulip", 484), ("potted_poplar_sapling", 472), ("potted_poppy", 477),
    ("potted_red_mushroom", 489), ("potted_red_tulip", 481), ("potted_spruce_sapling", 465),
    ("potted_torchflower", 463), ("potted_warped_fungus", 1010), ("potted_warped_roots", 1012),
    ("potted_white_tulip", 483), ("potted_wither_rose", 488), ("powder_snow", 1117),
    ("powder_snow_cauldron", 440), ("powered_rail", 136), ("prismarine", 581),
    ("prismarine_brick_slab", 588), ("prismarine_brick_stairs", 585), ("prismarine_bricks", 582),
    ("prismarine_slab", 587), ("prismarine_stairs", 584), ("prismarine_wall", 915),
    ("pumpkin", 410), ("pumpkin_stem", 414), ("purple_banner", 627),
    ("purple_bed", 129), ("purple_candle", 1045), ("purple_candle_cake", 1062),
    ("purple_carpet", 602), ("purple_concrete", 778), ("purple_concrete_powder", 826),
    ("purple_concrete_slab", 810), ("purple_concrete_stairs", 794), ("purple_glazed_terracotta", 762),
    ("purple_shulker_box", 746), ("purple_stained_glass", 359), ("purple_stained_glass_pane", 563),
    ("purple_terracotta", 547), ("purple_wall_banner", 643), ("purple_wool", 161),
    ("purple_wool_slab", 193), ("purple_wool_stairs", 177), ("purpur_block", 715),
    ("purpur_pillar", 717), ("purpur_slab", 716), ("purpur_stairs", 718),
    ("quartz_block", 531), ("quartz_bricks", 1033), ("quartz_pillar", 533),
    ("quartz_slab", 674), ("quartz_stairs", 534), ("rail", 267),
    ("raw_copper_block", 1264), ("raw_gold_block", 1265), ("raw_iron_block", 1263),
    ("red_banner", 631), ("red_bed", 133), ("red_candle", 1049),
    ("red_candle_cake", 1066), ("red_carpet", 606), ("red_concrete", 782),
    ("red_concrete_powder", 830), ("red_concrete_slab", 814), ("red_concrete_stairs", 798),
    ("red_glazed_terracotta", 766), ("red_mushroom", 216), ("red_mushroom_block", 389),
    ("red_nether_brick_slab", 911), ("red_nether_brick_stairs", 898), ("red_nether_brick_wall", 923),
    ("red_nether_bricks", 731), ("red_poplar_leaves", 103), ("red_sand", 41),
    ("red_sandstone", 649), ("red_sandstone_slab", 675), ("red_sandstone_stairs", 652),
    ("red_sandstone_wall", 916), ("red_shrub", 144), ("red_shulker_box", 750),
    ("red_stained_glass", 363), ("red_stained_glass_pane", 567), ("red_terracotta", 551),
    ("red_tulip", 207), ("red_wall_banner", 647), ("red_wool", 165),
    ("red_wool_slab", 197), ("red_wool_stairs", 181), ("redstone_block", 528),
    ("redstone_lamp", 445), ("redstone_ore", 320), ("redstone_torch", 322),
    ("redstone_wall_torch", 323), ("redstone_wire", 246), ("reinforced_deepslate", 1272),
    ("repeater", 348), ("repeating_command_block", 726), ("resin_block", 425),
    ("resin_brick_slab", 428), ("resin_brick_stairs", 427), ("resin_brick_wall", 429),
    ("resin_bricks", 426), ("resin_clump", 418), ("respawn_anchor", 1008),
    ("rooted_dirt", 1239), ("rose_bush", 613), ("sand", 39),
    ("sandstone", 115), ("sandstone_slab", 666), ("sandstone_stairs", 448),
    ("sandstone_wall", 924), ("scaffolding", 927), ("sculk", 1120),
    ("sculk_catalyst", 1122), ("sculk_sensor", 1118), ("sculk_shrieker", 1123),
    ("sculk_vein", 1121), ("sea_lantern", 590), ("sea_pickle", 878),
    ("seagrass", 147), ("shelf_mushroom", 447), ("short_dry_grass", 145),
    ("short_grass", 140), ("shroomlight", 967), ("shulker_box", 735),
    ("skeleton_skull", 506), ("skeleton_wall_skull", 507), ("slime_block", 577),
    ("small_amethyst_bud", 1073), ("small_dripleaf", 1237), ("smithing_table", 936),
    ("smoker", 930), ("smooth_basalt", 1262), ("smooth_quartz", 680),
    ("smooth_quartz_slab", 908), ("smooth_quartz_stairs", 895), ("smooth_red_sandstone", 681),
    ("smooth_red_sandstone_slab", 902), ("smooth_red_sandstone_stairs", 888), ("smooth_sandstone", 679),
    ("smooth_sandstone_slab", 907), ("smooth_sandstone_stairs", 894), ("smooth_stone", 677),
    ("smooth_stone_slab", 678), ("sniffer_egg", 836), ("snow", 325),
    ("snow_block", 327), ("soul_campfire", 950), ("soul_fire", 241),
    ("soul_lantern", 940), ("soul_sand", 335), ("soul_soil", 336),
    ("soul_torch", 339), ("soul_wall_torch", 340), ("spawner", 242),
    ("sponge", 108), ("spore_blossom", 1227), ("spruce_button", 496),
    ("spruce_door", 702), ("spruce_fence", 692), ("spruce_fence_gate", 682),
    ("spruce_hanging_sign", 281), ("spruce_leaves", 95), ("spruce_log", 52),
    ("spruce_planks", 14), ("spruce_pressure_plate", 310), ("spruce_sapling", 27),
    ("spruce_shelf", 234), ("spruce_sign", 255), ("spruce_slab", 654),
    ("spruce_stairs", 455), ("spruce_trapdoor", 366), ("spruce_wall_hanging_sign", 294),
    ("spruce_wall_sign", 270), ("spruce_wood", 76), ("sticky_piston", 138),
    ("stone", 1), ("stone_brick_slab", 671), ("stone_brick_stairs", 421),
    ("stone_brick_wall", 919), ("stone_bricks", 376), ("stone_button", 324),
    ("stone_pressure_plate", 307), ("stone_slab", 665), ("stone_stairs", 893),
    ("stonecutter", 937), ("straw_bed", 135), ("stripped_acacia_log", 67),
    ("stripped_acacia_wood", 88), ("stripped_bamboo_block", 74), ("stripped_birch_log", 65),
    ("stripped_birch_wood", 86), ("stripped_cherry_log", 68), ("stripped_cherry_wood", 89),
    ("stripped_crimson_hyphae", 964), ("stripped_crimson_stem", 962), ("stripped_dark_oak_log", 69),
    ("stripped_dark_oak_wood", 90), ("stripped_jungle_log", 66), ("stripped_jungle_wood", 87),
    ("stripped_mangrove_log", 72), ("stripped_mangrove_wood", 92), ("stripped_oak_log", 71),
    ("stripped_oak_wood", 84), ("stripped_pale_oak_log", 70), ("stripped_pale_oak_wood", 91),
    ("stripped_poplar_log", 73), ("stripped_poplar_wood", 93), ("stripped_spruce_log", 64),
    ("stripped_spruce_wood", 85), ("stripped_warped_hyphae", 955), ("stripped_warped_stem", 953),
    ("structure_block", 995), ("structure_void", 733), ("sugar_cane", 331),
    ("sulfur", 1088), ("sulfur_brick_slab", 1098), ("sulfur_brick_stairs", 1099),
    ("sulfur_brick_wall", 1100), ("sulfur_bricks", 1097), ("sulfur_slab", 1090),
    ("sulfur_spike", 1224), ("sulfur_stairs", 1091), ("sulfur_wall", 1092),
    ("sunflower", 611), ("suspicious_gravel", 43), ("suspicious_sand", 40),
    ("sweet_berry_bush", 951), ("tall_dry_grass", 146), ("tall_grass", 615),
    ("tall_seagrass", 148), ("target", 1000), ("terracotta", 608),
    ("test_block", 997), ("test_instance_block", 998), ("tinted_glass", 1116),
    ("tnt", 220), ("torch", 238), ("torchflower", 202),
    ("torchflower_crop", 720), ("trapped_chest", 523), ("trial_spawner", 1275),
    ("tripwire", 453), ("tripwire_hook", 452), ("tube_coral", 853),
    ("tube_coral_block", 843), ("tube_coral_fan", 863), ("tube_coral_wall_fan", 873),
    ("tuff", 1074), ("tuff_brick_slab", 1084), ("tuff_brick_stairs", 1085),
    ("tuff_brick_wall", 1086), ("tuff_bricks", 1083), ("tuff_slab", 1075),
    ("tuff_stairs", 1076), ("tuff_wall", 1077), ("turtle_egg", 835),
    ("twisting_vines", 970), ("twisting_vines_plant", 971), ("vault", 1276),
    ("verdant_froglight", 1269), ("vine", 416), ("void_air", 884),
    ("wall_torch", 239), ("warped_button", 988), ("warped_door", 990),
    ("warped_fence", 980), ("warped_fence_gate", 984), ("warped_fungus", 957),
    ("warped_hanging_sign", 289), ("warped_hyphae", 954), ("warped_nylium", 956),
    ("warped_planks", 974), ("warped_pressure_plate", 978), ("warped_roots", 959),
    ("warped_shelf", 235), ("warped_sign", 992), ("warped_slab", 976),
    ("warped_stairs", 986), ("warped_stem", 952), ("warped_trapdoor", 982),
    ("warped_wall_hanging_sign", 304), ("warped_wall_sign", 994), ("warped_wart_block", 958),
    ("water", 37), ("water_cauldron", 438), ("waxed_chiseled_copper", 1146),
    ("waxed_copper_bars", 396), ("waxed_copper_block", 1128), ("waxed_copper_bulb", 1194),
    ("waxed_copper_chain", 405), ("waxed_copper_chest", 1202), ("waxed_copper_door", 1170),
    ("waxed_copper_golem_statue", 1210), ("waxed_copper_grate", 1186), ("waxed_copper_lantern", 945),
    ("waxed_copper_trapdoor", 1178), ("waxed_cut_copper", 1138), ("waxed_cut_copper_slab", 1162),
    ("waxed_cut_copper_stairs", 1154), ("waxed_exposed_chiseled_copper", 1147), ("waxed_exposed_copper", 1129),
    ("waxed_exposed_copper_bars", 397), ("waxed_exposed_copper_bulb", 1195), ("waxed_exposed_copper_chain", 406),
    ("waxed_exposed_copper_chest", 1203), ("waxed_exposed_copper_door", 1171), ("waxed_exposed_copper_golem_statue", 1211),
    ("waxed_exposed_copper_grate", 1187), ("waxed_exposed_copper_lantern", 946), ("waxed_exposed_copper_trapdoor", 1179),
    ("waxed_exposed_cut_copper", 1139), ("waxed_exposed_cut_copper_slab", 1163), ("waxed_exposed_cut_copper_stairs", 1155),
    ("waxed_exposed_lightning_rod", 1219), ("waxed_lightning_rod", 1218), ("waxed_oxidized_chiseled_copper", 1149),
    ("waxed_oxidized_copper", 1131), ("waxed_oxidized_copper_bars", 399), ("waxed_oxidized_copper_bulb", 1197),
    ("waxed_oxidized_copper_chain", 408), ("waxed_oxidized_copper_chest", 1205), ("waxed_oxidized_copper_door", 1173),
    ("waxed_oxidized_copper_golem_statue", 1213), ("waxed_oxidized_copper_grate", 1189), ("waxed_oxidized_copper_lantern", 948),
    ("waxed_oxidized_copper_trapdoor", 1181), ("waxed_oxidized_cut_copper", 1141), ("waxed_oxidized_cut_copper_slab", 1165),
    ("waxed_oxidized_cut_copper_stairs", 1157), ("waxed_oxidized_lightning_rod", 1221), ("waxed_weathered_chiseled_copper", 1148),
    ("waxed_weathered_copper", 1130), ("waxed_weathered_copper_bars", 398), ("waxed_weathered_copper_bulb", 1196),
    ("waxed_weathered_copper_chain", 407), ("waxed_weathered_copper_chest", 1204), ("waxed_weathered_copper_door", 1172),
    ("waxed_weathered_copper_golem_statue", 1212), ("waxed_weathered_copper_grate", 1188), ("waxed_weathered_copper_lantern", 947),
    ("waxed_weathered_copper_trapdoor", 1180), ("waxed_weathered_cut_copper", 1140), ("waxed_weathered_cut_copper_slab", 1164),
    ("waxed_weathered_cut_copper_stairs", 1156), ("waxed_weathered_lightning_rod", 1220), ("weathered_chiseled_copper", 1144),
    ("weathered_copper", 1126), ("weathered_copper_bars", 394), ("weathered_copper_bulb", 1192),
    ("weathered_copper_chain", 403), ("weathered_copper_chest", 1200), ("weathered_copper_door", 1168),
    ("weathered_copper_golem_statue", 1208), ("weathered_copper_grate", 1184), ("weathered_copper_lantern", 943),
    ("weathered_copper_trapdoor", 1176), ("weathered_cut_copper", 1136), ("weathered_cut_copper_slab", 1160),
    ("weathered_cut_copper_stairs", 1152), ("weathered_lightning_rod", 1216), ("weeping_vines", 968),
    ("weeping_vines_plant", 969), ("wet_sponge", 109), ("wheat", 251),
    ("white_banner", 617), ("white_bed", 119), ("white_candle", 1035),
    ("white_candle_cake", 1052), ("white_carpet", 592), ("white_concrete", 768),
    ("white_concrete_powder", 816), ("white_concrete_slab", 800), ("white_concrete_stairs", 784),
    ("white_glazed_terracotta", 752), ("white_shulker_box", 736), ("white_stained_glass", 349),
    ("white_stained_glass_pane", 553), ("white_terracotta", 537), ("white_tulip", 209),
    ("white_wall_banner", 633), ("white_wool", 151), ("white_wool_slab", 183),
    ("white_wool_stairs", 167), ("wildflowers", 1232), ("wither_rose", 213),
    ("wither_skeleton_skull", 508), ("wither_skeleton_wall_skull", 509), ("yellow_banner", 621),
    ("yellow_bed", 123), ("yellow_candle", 1039), ("yellow_candle_cake", 1056),
    ("yellow_carpet", 596), ("yellow_concrete", 772), ("yellow_concrete_powder", 820),
    ("yellow_concrete_slab", 804), ("yellow_concrete_stairs", 788), ("yellow_glazed_terracotta", 756),
    ("yellow_poplar_leaves", 105), ("yellow_shulker_box", 740), ("yellow_stained_glass", 353),
    ("yellow_stained_glass_pane", 557), ("yellow_terracotta", 541), ("yellow_wall_banner", 637),
    ("yellow_wool", 155), ("yellow_wool_slab", 187), ("yellow_wool_stairs", 171),
    ("zombie_head", 510), ("zombie_wall_head", 511),
];

/// `(bare_block_path_767, start_state_id_767, state_count)` sorted by `bare_block_path_767`.
const BLOCK_STATE_INFO_767: &[(&str, u32, u32)] = &[
    ("acacia_button", 8707, 24), ("acacia_door", 12014, 64),
    ("acacia_fence", 11662, 32), ("acacia_fence_gate", 11406, 32),
    ("acacia_hanging_sign", 5026, 64), ("acacia_leaves", 349, 28),
    ("acacia_log", 142, 3), ("acacia_planks", 19, 1),
    ("acacia_pressure_plate", 5724, 2), ("acacia_sapling", 33, 2),
    ("acacia_sign", 4398, 32), ("acacia_slab", 11186, 6),
    ("acacia_stairs", 9884, 80), ("acacia_trapdoor", 6217, 64),
    ("acacia_wall_hanging_sign", 5562, 8), ("acacia_wall_sign", 4786, 8),
    ("acacia_wood", 201, 3), ("activator_rail", 9320, 24),
    ("air", 0, 1), ("allium", 2079, 1),
    ("amethyst_block", 21031, 1), ("amethyst_cluster", 21033, 12),
    ("ancient_debris", 19448, 1), ("andesite", 6, 1),
    ("andesite_slab", 14136, 6), ("andesite_stairs", 13762, 80),
    ("andesite_wall", 16752, 324), ("anvil", 9107, 4),
    ("attached_melon_stem", 6817, 4), ("attached_pumpkin_stem", 6813, 4),
    ("azalea", 24824, 1), ("azalea_leaves", 461, 28),
    ("azure_bluet", 2080, 1), ("bamboo", 12945, 12),
    ("bamboo_block", 159, 3), ("bamboo_button", 8803, 24),
    ("bamboo_door", 12270, 64), ("bamboo_fence", 11790, 32),
    ("bamboo_fence_gate", 11534, 32), ("bamboo_hanging_sign", 5474, 64),
    ("bamboo_mosaic", 24, 1), ("bamboo_mosaic_slab", 11216, 6),
    ("bamboo_mosaic_stairs", 10284, 80), ("bamboo_planks", 23, 1),
    ("bamboo_pressure_plate", 5732, 2), ("bamboo_sapling", 12944, 1),
    ("bamboo_sign", 4558, 32), ("bamboo_slab", 11210, 6),
    ("bamboo_stairs", 10204, 80), ("bamboo_trapdoor", 6473, 64),
    ("bamboo_wall_hanging_sign", 5618, 8), ("bamboo_wall_sign", 4826, 8),
    ("barrel", 18408, 12), ("barrier", 10365, 2),
    ("basalt", 5852, 3), ("beacon", 7918, 1),
    ("bedrock", 79, 1), ("bee_nest", 19397, 24),
    ("beehive", 19421, 24), ("beetroots", 12509, 4),
    ("bell", 18471, 32), ("big_dripleaf", 24844, 32),
    ("big_dripleaf_stem", 24876, 8), ("birch_button", 8659, 24),
    ("birch_door", 11886, 64), ("birch_fence", 11598, 32),
    ("birch_fence_gate", 11342, 32), ("birch_hanging_sign", 4962, 64),
    ("birch_leaves", 293, 28), ("birch_log", 136, 3),
    ("birch_planks", 17, 1), ("birch_pressure_plate", 5720, 2),
    ("birch_sapling", 29, 2), ("birch_sign", 4366, 32),
    ("birch_slab", 11174, 6), ("birch_stairs", 7746, 80),
    ("birch_trapdoor", 6089, 64), ("birch_wall_hanging_sign", 5554, 8),
    ("birch_wall_sign", 4778, 8), ("birch_wood", 195, 3),
    ("black_banner", 10999, 16), ("black_bed", 1928, 16),
    ("black_candle", 20981, 16), ("black_candle_cake", 21029, 2),
    ("black_carpet", 10743, 1), ("black_concrete", 12743, 1),
    ("black_concrete_powder", 12759, 1), ("black_glazed_terracotta", 12724, 4),
    ("black_shulker_box", 12658, 6), ("black_stained_glass", 5960, 1),
    ("black_stained_glass_pane", 9852, 32), ("black_terracotta", 9371, 1),
    ("black_wall_banner", 11075, 4), ("black_wool", 2062, 1),
    ("blackstone", 19460, 1), ("blackstone_slab", 19865, 6),
    ("blackstone_stairs", 19461, 80), ("blackstone_wall", 19541, 324),
    ("blast_furnace", 18428, 8), ("blue_banner", 10935, 16),
    ("blue_bed", 1864, 16), ("blue_candle", 20917, 16),
    ("blue_candle_cake", 21021, 2), ("blue_carpet", 10739, 1),
    ("blue_concrete", 12739, 1), ("blue_concrete_powder", 12755, 1),
    ("blue_glazed_terracotta", 12708, 4), ("blue_ice", 12941, 1),
    ("blue_orchid", 2078, 1), ("blue_shulker_box", 12634, 6),
    ("blue_stained_glass", 5956, 1), ("blue_stained_glass_pane", 9724, 32),
    ("blue_terracotta", 9367, 1), ("blue_wall_banner", 11059, 4),
    ("blue_wool", 2058, 1), ("bone_block", 12546, 3),
    ("bookshelf", 2096, 1), ("brain_coral", 12825, 2),
    ("brain_coral_block", 12809, 1), ("brain_coral_fan", 12845, 2),
    ("brain_coral_wall_fan", 12901, 8), ("brewing_stand", 7390, 8),
    ("brick_slab", 11258, 6), ("brick_stairs", 7029, 80),
    ("brick_wall", 14160, 324), ("bricks", 2093, 1),
    ("brown_banner", 10951, 16), ("brown_bed", 1880, 16),
    ("brown_candle", 20933, 16), ("brown_candle_cake", 21023, 2),
    ("brown_carpet", 10740, 1), ("brown_concrete", 12740, 1),
    ("brown_concrete_powder", 12756, 1), ("brown_glazed_terracotta", 12712, 4),
    ("brown_mushroom", 2089, 1), ("brown_mushroom_block", 6549, 64),
    ("brown_shulker_box", 12640, 6), ("brown_stained_glass", 5957, 1),
    ("brown_stained_glass_pane", 9756, 32), ("brown_terracotta", 9368, 1),
    ("brown_wall_banner", 11063, 4), ("brown_wool", 2059, 1),
    ("bubble_column", 12960, 2), ("bubble_coral", 12827, 2),
    ("bubble_coral_block", 12810, 1), ("bubble_coral_fan", 12847, 2),
    ("bubble_coral_wall_fan", 12909, 8), ("budding_amethyst", 21032, 1),
    ("cactus", 5782, 16), ("cake", 5874, 7),
    ("calcite", 22316, 1), ("calibrated_sculk_sensor", 22415, 384),
    ("campfire", 18511, 32), ("candle", 20725, 16),
    ("candle_cake", 20997, 2), ("carrots", 8595, 8),
    ("cartography_table", 18436, 1), ("carved_pumpkin", 5866, 4),
    ("cauldron", 7398, 1), ("cave_air", 12959, 1),
    ("cave_vines", 24769, 52), ("cave_vines_plant", 24821, 2),
    ("chain", 6773, 6), ("chain_command_block", 12527, 12),
    ("cherry_button", 8731, 24), ("cherry_door", 12078, 64),
    ("cherry_fence", 11694, 32), ("cherry_fence_gate", 11438, 32),
    ("cherry_hanging_sign", 5090, 64), ("cherry_leaves", 377, 28),
    ("cherry_log", 145, 3), ("cherry_planks", 20, 1),
    ("cherry_pressure_plate", 5726, 2), ("cherry_sapling", 35, 2),
    ("cherry_sign", 4430, 32), ("cherry_slab", 11192, 6),
    ("cherry_stairs", 9964, 80), ("cherry_trapdoor", 6281, 64),
    ("cherry_wall_hanging_sign", 5570, 8), ("cherry_wall_sign", 4794, 8),
    ("cherry_wood", 204, 3), ("chest", 2954, 24),
    ("chipped_anvil", 9111, 4), ("chiseled_bookshelf", 2097, 256),
    ("chiseled_copper", 22951, 1), ("chiseled_deepslate", 26551, 1),
    ("chiseled_nether_bricks", 20722, 1), ("chiseled_polished_blackstone", 19874, 1),
    ("chiseled_quartz_block", 9236, 1), ("chiseled_red_sandstone", 11080, 1),
    ("chiseled_sandstone", 536, 1), ("chiseled_stone_bricks", 6540, 1),
    ("chiseled_tuff", 21903, 1), ("chiseled_tuff_bricks", 22315, 1),
    ("chorus_flower", 12404, 6), ("chorus_plant", 12340, 64),
    ("clay", 5798, 1), ("coal_block", 10745, 1),
    ("coal_ore", 127, 1), ("coarse_dirt", 11, 1),
    ("cobbled_deepslate", 24907, 1), ("cobbled_deepslate_slab", 24988, 6),
    ("cobbled_deepslate_stairs", 24908, 80), ("cobbled_deepslate_wall", 24994, 324),
    ("cobblestone", 14, 1), ("cobblestone_slab", 11252, 6),
    ("cobblestone_stairs", 4682, 80), ("cobblestone_wall", 7919, 324),
    ("cobweb", 2004, 1), ("cocoa", 7419, 12),
    ("command_block", 7906, 12), ("comparator", 9175, 16),
    ("composter", 19372, 9), ("conduit", 12942, 2),
    ("copper_block", 22938, 1), ("copper_bulb", 24692, 4),
    ("copper_door", 23652, 64), ("copper_grate", 24676, 2),
    ("copper_ore", 22942, 1), ("copper_trapdoor", 24164, 64),
    ("cornflower", 2086, 1), ("cracked_deepslate_bricks", 26552, 1),
    ("cracked_deepslate_tiles", 26553, 1), ("cracked_nether_bricks", 20723, 1),
    ("cracked_polished_blackstone_bricks", 19873, 1), ("cracked_stone_bricks", 6539, 1),
    ("crafter", 26590, 48), ("crafting_table", 4277, 1),
    ("creeper_head", 8987, 32), ("creeper_wall_head", 9019, 8),
    ("crimson_button", 19100, 24), ("crimson_door", 19148, 64),
    ("crimson_fence", 18684, 32), ("crimson_fence_gate", 18876, 32),
    ("crimson_fungus", 18609, 1), ("crimson_hanging_sign", 5282, 64),
    ("crimson_hyphae", 18602, 3), ("crimson_nylium", 18608, 1),
    ("crimson_planks", 18666, 1), ("crimson_pressure_plate", 18680, 2),
    ("crimson_roots", 18665, 1), ("crimson_sign", 19276, 32),
    ("crimson_slab", 18668, 6), ("crimson_stairs", 18940, 80),
    ("crimson_stem", 18596, 3), ("crimson_trapdoor", 18748, 64),
    ("crimson_wall_hanging_sign", 5602, 8), ("crimson_wall_sign", 19340, 8),
    ("crying_obsidian", 19449, 1), ("cut_copper", 22947, 1),
    ("cut_copper_slab", 23294, 6), ("cut_copper_stairs", 23196, 80),
    ("cut_red_sandstone", 11081, 1), ("cut_red_sandstone_slab", 11294, 6),
    ("cut_sandstone", 537, 1), ("cut_sandstone_slab", 11240, 6),
    ("cyan_banner", 10903, 16), ("cyan_bed", 1832, 16),
    ("cyan_candle", 20885, 16), ("cyan_candle_cake", 21017, 2),
    ("cyan_carpet", 10737, 1), ("cyan_concrete", 12737, 1),
    ("cyan_concrete_powder", 12753, 1), ("cyan_glazed_terracotta", 12700, 4),
    ("cyan_shulker_box", 12622, 6), ("cyan_stained_glass", 5954, 1),
    ("cyan_stained_glass_pane", 9660, 32), ("cyan_terracotta", 9365, 1),
    ("cyan_wall_banner", 11051, 4), ("cyan_wool", 2056, 1),
    ("damaged_anvil", 9115, 4), ("dandelion", 2075, 1),
    ("dark_oak_button", 8755, 24), ("dark_oak_door", 12142, 64),
    ("dark_oak_fence", 11726, 32), ("dark_oak_fence_gate", 11470, 32),
    ("dark_oak_hanging_sign", 5218, 64), ("dark_oak_leaves", 405, 28),
    ("dark_oak_log", 148, 3), ("dark_oak_planks", 21, 1),
    ("dark_oak_pressure_plate", 5728, 2), ("dark_oak_sapling", 37, 2),
    ("dark_oak_sign", 4494, 32), ("dark_oak_slab", 11198, 6),
    ("dark_oak_stairs", 10044, 80), ("dark_oak_trapdoor", 6345, 64),
    ("dark_oak_wall_hanging_sign", 5586, 8), ("dark_oak_wall_sign", 4810, 8),
    ("dark_oak_wood", 207, 3), ("dark_prismarine", 10465, 1),
    ("dark_prismarine_slab", 10718, 6), ("dark_prismarine_stairs", 10626, 80),
    ("daylight_detector", 9191, 32), ("dead_brain_coral", 12815, 2),
    ("dead_brain_coral_block", 12804, 1), ("dead_brain_coral_fan", 12835, 2),
    ("dead_brain_coral_wall_fan", 12861, 8), ("dead_bubble_coral", 12817, 2),
    ("dead_bubble_coral_block", 12805, 1), ("dead_bubble_coral_fan", 12837, 2),
    ("dead_bubble_coral_wall_fan", 12869, 8), ("dead_bush", 2007, 1),
    ("dead_fire_coral", 12819, 2), ("dead_fire_coral_block", 12806, 1),
    ("dead_fire_coral_fan", 12839, 2), ("dead_fire_coral_wall_fan", 12877, 8),
    ("dead_horn_coral", 12821, 2), ("dead_horn_coral_block", 12807, 1),
    ("dead_horn_coral_fan", 12841, 2), ("dead_horn_coral_wall_fan", 12885, 8),
    ("dead_tube_coral", 12813, 2), ("dead_tube_coral_block", 12803, 1),
    ("dead_tube_coral_fan", 12833, 2), ("dead_tube_coral_wall_fan", 12853, 8),
    ("decorated_pot", 26574, 16), ("deepslate", 24904, 3),
    ("deepslate_brick_slab", 26221, 6), ("deepslate_brick_stairs", 26141, 80),
    ("deepslate_brick_wall", 26227, 324), ("deepslate_bricks", 26140, 1),
    ("deepslate_coal_ore", 128, 1), ("deepslate_copper_ore", 22943, 1),
    ("deepslate_diamond_ore", 4275, 1), ("deepslate_emerald_ore", 7512, 1),
    ("deepslate_gold_ore", 124, 1), ("deepslate_iron_ore", 126, 1),
    ("deepslate_lapis_ore", 521, 1), ("deepslate_redstone_ore", 5736, 2),
    ("deepslate_tile_slab", 25810, 6), ("deepslate_tile_stairs", 25730, 80),
    ("deepslate_tile_wall", 25816, 324), ("deepslate_tiles", 25729, 1),
    ("detector_rail", 1968, 24), ("diamond_block", 4276, 1),
    ("diamond_ore", 4274, 1), ("diorite", 4, 1),
    ("diorite_slab", 14154, 6), ("diorite_stairs", 14002, 80),
    ("diorite_wall", 18048, 324), ("dirt", 10, 1),
    ("dirt_path", 12513, 1), ("dispenser", 523, 12),
    ("dragon_egg", 7416, 1), ("dragon_head", 9027, 32),
    ("dragon_wall_head", 9059, 8), ("dried_kelp_block", 12787, 1),
    ("dripstone_block", 24768, 1), ("dropper", 9344, 12),
    ("emerald_block", 7665, 1), ("emerald_ore", 7511, 1),
    ("enchanting_table", 7389, 1), ("end_gateway", 12514, 1),
    ("end_portal", 7406, 1), ("end_portal_frame", 7407, 8),
    ("end_rod", 12334, 6), ("end_stone", 7415, 1),
    ("end_stone_brick_slab", 14112, 6), ("end_stone_brick_stairs", 13362, 80),
    ("end_stone_brick_wall", 17724, 324), ("end_stone_bricks", 12494, 1),
    ("ender_chest", 7513, 8), ("exposed_chiseled_copper", 22950, 1),
    ("exposed_copper", 22939, 1), ("exposed_copper_bulb", 24696, 4),
    ("exposed_copper_door", 23716, 64), ("exposed_copper_grate", 24678, 2),
    ("exposed_copper_trapdoor", 24228, 64), ("exposed_cut_copper", 22946, 1),
    ("exposed_cut_copper_slab", 23288, 6), ("exposed_cut_copper_stairs", 23116, 80),
    ("farmland", 4286, 8), ("fern", 2006, 1),
    ("fire", 2360, 512), ("fire_coral", 12829, 2),
    ("fire_coral_block", 12811, 1), ("fire_coral_fan", 12849, 2),
    ("fire_coral_wall_fan", 12917, 8), ("fletching_table", 18437, 1),
    ("flower_pot", 8567, 1), ("flowering_azalea", 24825, 1),
    ("flowering_azalea_leaves", 489, 28), ("frogspawn", 26572, 1),
    ("frosted_ice", 12539, 4), ("furnace", 4294, 8),
    ("gilded_blackstone", 20285, 1), ("glass", 519, 1),
    ("glass_pane", 6779, 32), ("glow_lichen", 6869, 128),
    ("glowstone", 5863, 1), ("gold_block", 2091, 1),
    ("gold_ore", 123, 1), ("granite", 2, 1),
    ("granite_slab", 14130, 6), ("granite_stairs", 13682, 80),
    ("granite_wall", 15456, 324), ("grass_block", 8, 2),
    ("gravel", 118, 1), ("gray_banner", 10871, 16),
    ("gray_bed", 1800, 16), ("gray_candle", 20853, 16),
    ("gray_candle_cake", 21013, 2), ("gray_carpet", 10735, 1),
    ("gray_concrete", 12735, 1), ("gray_concrete_powder", 12751, 1),
    ("gray_glazed_terracotta", 12692, 4), ("gray_shulker_box", 12610, 6),
    ("gray_stained_glass", 5952, 1), ("gray_stained_glass_pane", 9596, 32),
    ("gray_terracotta", 9363, 1), ("gray_wall_banner", 11043, 4),
    ("gray_wool", 2054, 1), ("green_banner", 10967, 16),
    ("green_bed", 1896, 16), ("green_candle", 20949, 16),
    ("green_candle_cake", 21025, 2), ("green_carpet", 10741, 1),
    ("green_concrete", 12741, 1), ("green_concrete_powder", 12757, 1),
    ("green_glazed_terracotta", 12716, 4), ("green_shulker_box", 12646, 6),
    ("green_stained_glass", 5958, 1), ("green_stained_glass_pane", 9788, 32),
    ("green_terracotta", 9369, 1), ("green_wall_banner", 11067, 4),
    ("green_wool", 2060, 1), ("grindstone", 18438, 12),
    ("hanging_roots", 24900, 2), ("hay_block", 10725, 3),
    ("heavy_core", 26682, 2), ("heavy_weighted_pressure_plate", 9159, 16),
    ("honey_block", 19445, 1), ("honeycomb_block", 19446, 1),
    ("hopper", 9225, 10), ("horn_coral", 12831, 2),
    ("horn_coral_block", 12812, 1), ("horn_coral_fan", 12851, 2),
    ("horn_coral_wall_fan", 12925, 8), ("ice", 5780, 1),
    ("infested_chiseled_stone_bricks", 6548, 1), ("infested_cobblestone", 6544, 1),
    ("infested_cracked_stone_bricks", 6547, 1), ("infested_deepslate", 26554, 3),
    ("infested_mossy_stone_bricks", 6546, 1), ("infested_stone", 6543, 1),
    ("infested_stone_bricks", 6545, 1), ("iron_bars", 6741, 32),
    ("iron_block", 2092, 1), ("iron_door", 5652, 64),
    ("iron_ore", 125, 1), ("iron_trapdoor", 10399, 64),
    ("jack_o_lantern", 5870, 4), ("jigsaw", 19360, 12),
    ("jukebox", 5815, 2), ("jungle_button", 8683, 24),
    ("jungle_door", 11950, 64), ("jungle_fence", 11630, 32),
    ("jungle_fence_gate", 11374, 32), ("jungle_hanging_sign", 5154, 64),
    ("jungle_leaves", 321, 28), ("jungle_log", 139, 3),
    ("jungle_planks", 18, 1), ("jungle_pressure_plate", 5722, 2),
    ("jungle_sapling", 31, 2), ("jungle_sign", 4462, 32),
    ("jungle_slab", 11180, 6), ("jungle_stairs", 7826, 80),
    ("jungle_trapdoor", 6153, 64), ("jungle_wall_hanging_sign", 5578, 8),
    ("jungle_wall_sign", 4802, 8), ("jungle_wood", 198, 3),
    ("kelp", 12760, 26), ("kelp_plant", 12786, 1),
    ("ladder", 4654, 8), ("lantern", 18503, 4),
    ("lapis_block", 522, 1), ("lapis_ore", 520, 1),
    ("large_amethyst_bud", 21045, 12), ("large_fern", 10757, 2),
    ("lava", 96, 16), ("lava_cauldron", 7402, 1),
    ("lectern", 18450, 16), ("lever", 5626, 24),
    ("light", 10367, 32), ("light_blue_banner", 10807, 16),
    ("light_blue_bed", 1736, 16), ("light_blue_candle", 20789, 16),
    ("light_blue_candle_cake", 21005, 2), ("light_blue_carpet", 10731, 1),
    ("light_blue_concrete", 12731, 1), ("light_blue_concrete_powder", 12747, 1),
    ("light_blue_glazed_terracotta", 12676, 4), ("light_blue_shulker_box", 12586, 6),
    ("light_blue_stained_glass", 5948, 1), ("light_blue_stained_glass_pane", 9468, 32),
    ("light_blue_terracotta", 9359, 1), ("light_blue_wall_banner", 11027, 4),
    ("light_blue_wool", 2050, 1), ("light_gray_banner", 10887, 16),
    ("light_gray_bed", 1816, 16), ("light_gray_candle", 20869, 16),
    ("light_gray_candle_cake", 21015, 2), ("light_gray_carpet", 10736, 1),
    ("light_gray_concrete", 12736, 1), ("light_gray_concrete_powder", 12752, 1),
    ("light_gray_glazed_terracotta", 12696, 4), ("light_gray_shulker_box", 12616, 6),
    ("light_gray_stained_glass", 5953, 1), ("light_gray_stained_glass_pane", 9628, 32),
    ("light_gray_terracotta", 9364, 1), ("light_gray_wall_banner", 11047, 4),
    ("light_gray_wool", 2055, 1), ("light_weighted_pressure_plate", 9143, 16),
    ("lightning_rod", 24724, 24), ("lilac", 10749, 2),
    ("lily_of_the_valley", 2088, 1), ("lily_pad", 7271, 1),
    ("lime_banner", 10839, 16), ("lime_bed", 1768, 16),
    ("lime_candle", 20821, 16), ("lime_candle_cake", 21009, 2),
    ("lime_carpet", 10733, 1), ("lime_concrete", 12733, 1),
    ("lime_concrete_powder", 12749, 1), ("lime_glazed_terracotta", 12684, 4),
    ("lime_shulker_box", 12598, 6), ("lime_stained_glass", 5950, 1),
    ("lime_stained_glass_pane", 9532, 32), ("lime_terracotta", 9361, 1),
    ("lime_wall_banner", 11035, 4), ("lime_wool", 2052, 1),
    ("lodestone", 19459, 1), ("loom", 18404, 4),
    ("magenta_banner", 10791, 16), ("magenta_bed", 1720, 16),
    ("magenta_candle", 20773, 16), ("magenta_candle_cake", 21003, 2),
    ("magenta_carpet", 10730, 1), ("magenta_concrete", 12730, 1),
    ("magenta_concrete_powder", 12746, 1), ("magenta_glazed_terracotta", 12672, 4),
    ("magenta_shulker_box", 12580, 6), ("magenta_stained_glass", 5947, 1),
    ("magenta_stained_glass_pane", 9436, 32), ("magenta_terracotta", 9358, 1),
    ("magenta_wall_banner", 11023, 4), ("magenta_wool", 2049, 1),
    ("magma_block", 12543, 1), ("mangrove_button", 8779, 24),
    ("mangrove_door", 12206, 64), ("mangrove_fence", 11758, 32),
    ("mangrove_fence_gate", 11502, 32), ("mangrove_hanging_sign", 5410, 64),
    ("mangrove_leaves", 433, 28), ("mangrove_log", 151, 3),
    ("mangrove_planks", 22, 1), ("mangrove_pressure_plate", 5730, 2),
    ("mangrove_propagule", 39, 40), ("mangrove_roots", 154, 2),
    ("mangrove_sign", 4526, 32), ("mangrove_slab", 11204, 6),
    ("mangrove_stairs", 10124, 80), ("mangrove_trapdoor", 6409, 64),
    ("mangrove_wall_hanging_sign", 5594, 8), ("mangrove_wall_sign", 4818, 8),
    ("mangrove_wood", 210, 3), ("medium_amethyst_bud", 21057, 12),
    ("melon", 6812, 1), ("melon_stem", 6829, 8),
    ("moss_block", 24843, 1), ("moss_carpet", 24826, 1),
    ("mossy_cobblestone", 2353, 1), ("mossy_cobblestone_slab", 14106, 6),
    ("mossy_cobblestone_stairs", 13282, 80), ("mossy_cobblestone_wall", 8243, 324),
    ("mossy_stone_brick_slab", 14094, 6), ("mossy_stone_brick_stairs", 13122, 80),
    ("mossy_stone_brick_wall", 15132, 324), ("mossy_stone_bricks", 6538, 1),
    ("moving_piston", 2063, 12), ("mud", 24903, 1),
    ("mud_brick_slab", 11270, 6), ("mud_brick_stairs", 7189, 80),
    ("mud_brick_wall", 16104, 324), ("mud_bricks", 6542, 1),
    ("muddy_mangrove_roots", 156, 3), ("mushroom_stem", 6677, 64),
    ("mycelium", 7269, 2), ("nether_brick_fence", 7273, 32),
    ("nether_brick_slab", 11276, 6), ("nether_brick_stairs", 7305, 80),
    ("nether_brick_wall", 16428, 324), ("nether_bricks", 7272, 1),
    ("nether_gold_ore", 129, 1), ("nether_portal", 5864, 2),
    ("nether_quartz_ore", 9224, 1), ("nether_sprouts", 18595, 1),
    ("nether_wart", 7385, 4), ("nether_wart_block", 12544, 1),
    ("netherite_block", 19447, 1), ("netherrack", 5849, 1),
    ("note_block", 538, 1150), ("oak_button", 8611, 24),
    ("oak_door", 4590, 64), ("oak_fence", 5817, 32),
    ("oak_fence_gate", 6997, 32), ("oak_hanging_sign", 4834, 64),
    ("oak_leaves", 237, 28), ("oak_log", 130, 3),
    ("oak_planks", 15, 1), ("oak_pressure_plate", 5716, 2),
    ("oak_sapling", 25, 2), ("oak_sign", 4302, 32),
    ("oak_slab", 11162, 6), ("oak_stairs", 2874, 80),
    ("oak_trapdoor", 5961, 64), ("oak_wall_hanging_sign", 5538, 8),
    ("oak_wall_sign", 4762, 8), ("oak_wood", 189, 3),
    ("observer", 12550, 12), ("obsidian", 2354, 1),
    ("ochre_froglight", 26563, 3), ("orange_banner", 10775, 16),
    ("orange_bed", 1704, 16), ("orange_candle", 20757, 16),
    ("orange_candle_cake", 21001, 2), ("orange_carpet", 10729, 1),
    ("orange_concrete", 12729, 1), ("orange_concrete_powder", 12745, 1),
    ("orange_glazed_terracotta", 12668, 4), ("orange_shulker_box", 12574, 6),
    ("orange_stained_glass", 5946, 1), ("orange_stained_glass_pane", 9404, 32),
    ("orange_terracotta", 9357, 1), ("orange_tulip", 2082, 1),
    ("orange_wall_banner", 11019, 4), ("orange_wool", 2048, 1),
    ("oxeye_daisy", 2085, 1), ("oxidized_chiseled_copper", 22948, 1),
    ("oxidized_copper", 22941, 1), ("oxidized_copper_bulb", 24704, 4),
    ("oxidized_copper_door", 23780, 64), ("oxidized_copper_grate", 24682, 2),
    ("oxidized_copper_trapdoor", 24292, 64), ("oxidized_cut_copper", 22944, 1),
    ("oxidized_cut_copper_slab", 23276, 6), ("oxidized_cut_copper_stairs", 22956, 80),
    ("packed_ice", 10746, 1), ("packed_mud", 6541, 1),
    ("pearlescent_froglight", 26569, 3), ("peony", 10753, 2),
    ("petrified_oak_slab", 11246, 6), ("piglin_head", 9067, 32),
    ("piglin_wall_head", 9099, 8), ("pink_banner", 10855, 16),
    ("pink_bed", 1784, 16), ("pink_candle", 20837, 16),
    ("pink_candle_cake", 21011, 2), ("pink_carpet", 10734, 1),
    ("pink_concrete", 12734, 1), ("pink_concrete_powder", 12750, 1),
    ("pink_glazed_terracotta", 12688, 4), ("pink_petals", 24827, 16),
    ("pink_shulker_box", 12604, 6), ("pink_stained_glass", 5951, 1),
    ("pink_stained_glass_pane", 9564, 32), ("pink_terracotta", 9362, 1),
    ("pink_tulip", 2084, 1), ("pink_wall_banner", 11039, 4),
    ("pink_wool", 2053, 1), ("piston", 2011, 12),
    ("piston_head", 2023, 24), ("pitcher_crop", 12497, 10),
    ("pitcher_plant", 12507, 2), ("player_head", 8947, 32),
    ("player_wall_head", 8979, 8), ("podzol", 12, 2),
    ("pointed_dripstone", 24748, 20), ("polished_andesite", 7, 1),
    ("polished_andesite_slab", 14148, 6), ("polished_andesite_stairs", 13922, 80),
    ("polished_basalt", 5855, 3), ("polished_blackstone", 19871, 1),
    ("polished_blackstone_brick_slab", 19875, 6), ("polished_blackstone_brick_stairs", 19881, 80),
    ("polished_blackstone_brick_wall", 19961, 324), ("polished_blackstone_bricks", 19872, 1),
    ("polished_blackstone_button", 20374, 24), ("polished_blackstone_pressure_plate", 20372, 2),
    ("polished_blackstone_slab", 20366, 6), ("polished_blackstone_stairs", 20286, 80),
    ("polished_blackstone_wall", 20398, 324), ("polished_deepslate", 25318, 1),
    ("polished_deepslate_slab", 25399, 6), ("polished_deepslate_stairs", 25319, 80),
    ("polished_deepslate_wall", 25405, 324), ("polished_diorite", 5, 1),
    ("polished_diorite_slab", 14100, 6), ("polished_diorite_stairs", 13202, 80),
    ("polished_granite", 3, 1), ("polished_granite_slab", 14082, 6),
    ("polished_granite_stairs", 12962, 80), ("polished_tuff", 21492, 1),
    ("polished_tuff_slab", 21493, 6), ("polished_tuff_stairs", 21499, 80),
    ("polished_tuff_wall", 21579, 324), ("poppy", 2077, 1),
    ("potatoes", 8603, 8), ("potted_acacia_sapling", 8573, 1),
    ("potted_allium", 8581, 1), ("potted_azalea_bush", 26561, 1),
    ("potted_azure_bluet", 8582, 1), ("potted_bamboo", 12957, 1),
    ("potted_birch_sapling", 8571, 1), ("potted_blue_orchid", 8580, 1),
    ("potted_brown_mushroom", 8592, 1), ("potted_cactus", 8594, 1),
    ("potted_cherry_sapling", 8574, 1), ("potted_cornflower", 8588, 1),
    ("potted_crimson_fungus", 19455, 1), ("potted_crimson_roots", 19457, 1),
    ("potted_dandelion", 8578, 1), ("potted_dark_oak_sapling", 8575, 1),
    ("potted_dead_bush", 8593, 1), ("potted_fern", 8577, 1),
    ("potted_flowering_azalea_bush", 26562, 1), ("potted_jungle_sapling", 8572, 1),
    ("potted_lily_of_the_valley", 8589, 1), ("potted_mangrove_propagule", 8576, 1),
    ("potted_oak_sapling", 8569, 1), ("potted_orange_tulip", 8584, 1),
    ("potted_oxeye_daisy", 8587, 1), ("potted_pink_tulip", 8586, 1),
    ("potted_poppy", 8579, 1), ("potted_red_mushroom", 8591, 1),
    ("potted_red_tulip", 8583, 1), ("potted_spruce_sapling", 8570, 1),
    ("potted_torchflower", 8568, 1), ("potted_warped_fungus", 19456, 1),
    ("potted_warped_roots", 19458, 1), ("potted_white_tulip", 8585, 1),
    ("potted_wither_rose", 8590, 1), ("powder_snow", 22318, 1),
    ("powder_snow_cauldron", 7403, 3), ("powered_rail", 1944, 24),
    ("prismarine", 10463, 1), ("prismarine_brick_slab", 10712, 6),
    ("prismarine_brick_stairs", 10546, 80), ("prismarine_bricks", 10464, 1),
    ("prismarine_slab", 10706, 6), ("prismarine_stairs", 10466, 80),
    ("prismarine_wall", 14484, 324), ("pumpkin", 6811, 1),
    ("pumpkin_stem", 6821, 8), ("purple_banner", 10919, 16),
    ("purple_bed", 1848, 16), ("purple_candle", 20901, 16),
    ("purple_candle_cake", 21019, 2), ("purple_carpet", 10738, 1),
    ("purple_concrete", 12738, 1), ("purple_concrete_powder", 12754, 1),
    ("purple_glazed_terracotta", 12704, 4), ("purple_shulker_box", 12628, 6),
    ("purple_stained_glass", 5955, 1), ("purple_stained_glass_pane", 9692, 32),
    ("purple_terracotta", 9366, 1), ("purple_wall_banner", 11055, 4),
    ("purple_wool", 2057, 1), ("purpur_block", 12410, 1),
    ("purpur_pillar", 12411, 3), ("purpur_slab", 11300, 6),
    ("purpur_stairs", 12414, 80), ("quartz_block", 9235, 1),
    ("quartz_bricks", 20724, 1), ("quartz_pillar", 9237, 3),
    ("quartz_slab", 11282, 6), ("quartz_stairs", 9240, 80),
    ("rail", 4662, 20), ("raw_copper_block", 26559, 1),
    ("raw_gold_block", 26560, 1), ("raw_iron_block", 26558, 1),
    ("red_banner", 10983, 16), ("red_bed", 1912, 16),
    ("red_candle", 20965, 16), ("red_candle_cake", 21027, 2),
    ("red_carpet", 10742, 1), ("red_concrete", 12742, 1),
    ("red_concrete_powder", 12758, 1), ("red_glazed_terracotta", 12720, 4),
    ("red_mushroom", 2090, 1), ("red_mushroom_block", 6613, 64),
    ("red_nether_brick_slab", 14142, 6), ("red_nether_brick_stairs", 13842, 80),
    ("red_nether_brick_wall", 17076, 324), ("red_nether_bricks", 12545, 1),
    ("red_sand", 117, 1), ("red_sandstone", 11079, 1),
    ("red_sandstone_slab", 11288, 6), ("red_sandstone_stairs", 11082, 80),
    ("red_sandstone_wall", 14808, 324), ("red_shulker_box", 12652, 6),
    ("red_stained_glass", 5959, 1), ("red_stained_glass_pane", 9820, 32),
    ("red_terracotta", 9370, 1), ("red_tulip", 2081, 1),
    ("red_wall_banner", 11071, 4), ("red_wool", 2061, 1),
    ("redstone_block", 9223, 1), ("redstone_lamp", 7417, 2),
    ("redstone_ore", 5734, 2), ("redstone_torch", 5738, 2),
    ("redstone_wall_torch", 5740, 8), ("redstone_wire", 2978, 1296),
    ("reinforced_deepslate", 26573, 1), ("repeater", 5881, 64),
    ("repeating_command_block", 12515, 12), ("respawn_anchor", 19450, 5),
    ("rooted_dirt", 24902, 1), ("rose_bush", 10751, 2),
    ("sand", 112, 1), ("sandstone", 535, 1),
    ("sandstone_slab", 11234, 6), ("sandstone_stairs", 7431, 80),
    ("sandstone_wall", 17400, 324), ("scaffolding", 18372, 32),
    ("sculk", 22799, 1), ("sculk_catalyst", 22928, 2),
    ("sculk_sensor", 22319, 96), ("sculk_shrieker", 22930, 8),
    ("sculk_vein", 22800, 128), ("sea_lantern", 10724, 1),
    ("sea_pickle", 12933, 8), ("seagrass", 2008, 1),
    ("short_grass", 2005, 1), ("shroomlight", 18610, 1),
    ("shulker_box", 12562, 6), ("skeleton_skull", 8827, 32),
    ("skeleton_wall_skull", 8859, 8), ("slime_block", 10364, 1),
    ("small_amethyst_bud", 21069, 12), ("small_dripleaf", 24884, 16),
    ("smithing_table", 18466, 1), ("smoker", 18420, 8),
    ("smooth_basalt", 26557, 1), ("smooth_quartz", 11308, 1),
    ("smooth_quartz_slab", 14124, 6), ("smooth_quartz_stairs", 13602, 80),
    ("smooth_red_sandstone", 11309, 1), ("smooth_red_sandstone_slab", 14088, 6),
    ("smooth_red_sandstone_stairs", 13042, 80), ("smooth_sandstone", 11307, 1),
    ("smooth_sandstone_slab", 14118, 6), ("smooth_sandstone_stairs", 13522, 80),
    ("smooth_stone", 11306, 1), ("smooth_stone_slab", 11228, 6),
    ("sniffer_egg", 12800, 3), ("snow", 5772, 8),
    ("snow_block", 5781, 1), ("soul_campfire", 18543, 32),
    ("soul_fire", 2872, 1), ("soul_lantern", 18507, 4),
    ("soul_sand", 5850, 1), ("soul_soil", 5851, 1),
    ("soul_torch", 5858, 1), ("soul_wall_torch", 5859, 4),
    ("spawner", 2873, 1), ("sponge", 517, 1),
    ("spore_blossom", 24823, 1), ("spruce_button", 8635, 24),
    ("spruce_door", 11822, 64), ("spruce_fence", 11566, 32),
    ("spruce_fence_gate", 11310, 32), ("spruce_hanging_sign", 4898, 64),
    ("spruce_leaves", 265, 28), ("spruce_log", 133, 3),
    ("spruce_planks", 16, 1), ("spruce_pressure_plate", 5718, 2),
    ("spruce_sapling", 27, 2), ("spruce_sign", 4334, 32),
    ("spruce_slab", 11168, 6), ("spruce_stairs", 7666, 80),
    ("spruce_trapdoor", 6025, 64), ("spruce_wall_hanging_sign", 5546, 8),
    ("spruce_wall_sign", 4770, 8), ("spruce_wood", 192, 3),
    ("sticky_piston", 1992, 12), ("stone", 1, 1),
    ("stone_brick_slab", 11264, 6), ("stone_brick_stairs", 7109, 80),
    ("stone_brick_wall", 15780, 324), ("stone_bricks", 6537, 1),
    ("stone_button", 5748, 24), ("stone_pressure_plate", 5650, 2),
    ("stone_slab", 11222, 6), ("stone_stairs", 13442, 80),
    ("stonecutter", 18467, 4), ("stripped_acacia_log", 171, 3),
    ("stripped_acacia_wood", 225, 3), ("stripped_bamboo_block", 186, 3),
    ("stripped_birch_log", 165, 3), ("stripped_birch_wood", 219, 3),
    ("stripped_cherry_log", 174, 3), ("stripped_cherry_wood", 228, 3),
    ("stripped_crimson_hyphae", 18605, 3), ("stripped_crimson_stem", 18599, 3),
    ("stripped_dark_oak_log", 177, 3), ("stripped_dark_oak_wood", 231, 3),
    ("stripped_jungle_log", 168, 3), ("stripped_jungle_wood", 222, 3),
    ("stripped_mangrove_log", 183, 3), ("stripped_mangrove_wood", 234, 3),
    ("stripped_oak_log", 180, 3), ("stripped_oak_wood", 213, 3),
    ("stripped_spruce_log", 162, 3), ("stripped_spruce_wood", 216, 3),
    ("stripped_warped_hyphae", 18588, 3), ("stripped_warped_stem", 18582, 3),
    ("structure_block", 19356, 4), ("structure_void", 12549, 1),
    ("sugar_cane", 5799, 16), ("sunflower", 10747, 2),
    ("suspicious_gravel", 119, 4), ("suspicious_sand", 113, 4),
    ("sweet_berry_bush", 18575, 4), ("tall_grass", 10755, 2),
    ("tall_seagrass", 2009, 2), ("target", 19381, 16),
    ("terracotta", 10744, 1), ("tinted_glass", 22317, 1),
    ("tnt", 2094, 2), ("torch", 2355, 1),
    ("torchflower", 2076, 1), ("torchflower_crop", 12495, 2),
    ("trapped_chest", 9119, 24), ("trial_spawner", 26638, 12),
    ("tripwire", 7537, 128), ("tripwire_hook", 7521, 16),
    ("tube_coral", 12823, 2), ("tube_coral_block", 12808, 1),
    ("tube_coral_fan", 12843, 2), ("tube_coral_wall_fan", 12893, 8),
    ("tuff", 21081, 1), ("tuff_brick_slab", 21905, 6),
    ("tuff_brick_stairs", 21911, 80), ("tuff_brick_wall", 21991, 324),
    ("tuff_bricks", 21904, 1), ("tuff_slab", 21082, 6),
    ("tuff_stairs", 21088, 80), ("tuff_wall", 21168, 324),
    ("turtle_egg", 12788, 12), ("twisting_vines", 18638, 26),
    ("twisting_vines_plant", 18664, 1), ("vault", 26650, 32),
    ("verdant_froglight", 26566, 3), ("vine", 6837, 32),
    ("void_air", 12958, 1), ("wall_torch", 2356, 4),
    ("warped_button", 19124, 24), ("warped_door", 19212, 64),
    ("warped_fence", 18716, 32), ("warped_fence_gate", 18908, 32),
    ("warped_fungus", 18592, 1), ("warped_hanging_sign", 5346, 64),
    ("warped_hyphae", 18585, 3), ("warped_nylium", 18591, 1),
    ("warped_planks", 18667, 1), ("warped_pressure_plate", 18682, 2),
    ("warped_roots", 18594, 1), ("warped_sign", 19308, 32),
    ("warped_slab", 18674, 6), ("warped_stairs", 19020, 80),
    ("warped_stem", 18579, 3), ("warped_trapdoor", 18812, 64),
    ("warped_wall_hanging_sign", 5610, 8), ("warped_wall_sign", 19348, 8),
    ("warped_wart_block", 18593, 1), ("water", 80, 16),
    ("water_cauldron", 7399, 3), ("waxed_chiseled_copper", 22955, 1),
    ("waxed_copper_block", 23300, 1), ("waxed_copper_bulb", 24708, 4),
    ("waxed_copper_door", 23908, 64), ("waxed_copper_grate", 24684, 2),
    ("waxed_copper_trapdoor", 24420, 64), ("waxed_cut_copper", 23307, 1),
    ("waxed_cut_copper_slab", 23646, 6), ("waxed_cut_copper_stairs", 23548, 80),
    ("waxed_exposed_chiseled_copper", 22954, 1), ("waxed_exposed_copper", 23302, 1),
    ("waxed_exposed_copper_bulb", 24712, 4), ("waxed_exposed_copper_door", 23972, 64),
    ("waxed_exposed_copper_grate", 24686, 2), ("waxed_exposed_copper_trapdoor", 24484, 64),
    ("waxed_exposed_cut_copper", 23306, 1), ("waxed_exposed_cut_copper_slab", 23640, 6),
    ("waxed_exposed_cut_copper_stairs", 23468, 80), ("waxed_oxidized_chiseled_copper", 22952, 1),
    ("waxed_oxidized_copper", 23303, 1), ("waxed_oxidized_copper_bulb", 24720, 4),
    ("waxed_oxidized_copper_door", 24036, 64), ("waxed_oxidized_copper_grate", 24690, 2),
    ("waxed_oxidized_copper_trapdoor", 24548, 64), ("waxed_oxidized_cut_copper", 23304, 1),
    ("waxed_oxidized_cut_copper_slab", 23628, 6), ("waxed_oxidized_cut_copper_stairs", 23308, 80),
    ("waxed_weathered_chiseled_copper", 22953, 1), ("waxed_weathered_copper", 23301, 1),
    ("waxed_weathered_copper_bulb", 24716, 4), ("waxed_weathered_copper_door", 24100, 64),
    ("waxed_weathered_copper_grate", 24688, 2), ("waxed_weathered_copper_trapdoor", 24612, 64),
    ("waxed_weathered_cut_copper", 23305, 1), ("waxed_weathered_cut_copper_slab", 23634, 6),
    ("waxed_weathered_cut_copper_stairs", 23388, 80), ("weathered_chiseled_copper", 22949, 1),
    ("weathered_copper", 22940, 1), ("weathered_copper_bulb", 24700, 4),
    ("weathered_copper_door", 23844, 64), ("weathered_copper_grate", 24680, 2),
    ("weathered_copper_trapdoor", 24356, 64), ("weathered_cut_copper", 22945, 1),
    ("weathered_cut_copper_slab", 23282, 6), ("weathered_cut_copper_stairs", 23036, 80),
    ("weeping_vines", 18611, 26), ("weeping_vines_plant", 18637, 1),
    ("wet_sponge", 518, 1), ("wheat", 4278, 8),
    ("white_banner", 10759, 16), ("white_bed", 1688, 16),
    ("white_candle", 20741, 16), ("white_candle_cake", 20999, 2),
    ("white_carpet", 10728, 1), ("white_concrete", 12728, 1),
    ("white_concrete_powder", 12744, 1), ("white_glazed_terracotta", 12664, 4),
    ("white_shulker_box", 12568, 6), ("white_stained_glass", 5945, 1),
    ("white_stained_glass_pane", 9372, 32), ("white_terracotta", 9356, 1),
    ("white_tulip", 2083, 1), ("white_wall_banner", 11015, 4),
    ("white_wool", 2047, 1), ("wither_rose", 2087, 1),
    ("wither_skeleton_skull", 8867, 32), ("wither_skeleton_wall_skull", 8899, 8),
    ("yellow_banner", 10823, 16), ("yellow_bed", 1752, 16),
    ("yellow_candle", 20805, 16), ("yellow_candle_cake", 21007, 2),
    ("yellow_carpet", 10732, 1), ("yellow_concrete", 12732, 1),
    ("yellow_concrete_powder", 12748, 1), ("yellow_glazed_terracotta", 12680, 4),
    ("yellow_shulker_box", 12592, 6), ("yellow_stained_glass", 5949, 1),
    ("yellow_stained_glass_pane", 9500, 32), ("yellow_terracotta", 9360, 1),
    ("yellow_wall_banner", 11031, 4), ("yellow_wool", 2051, 1),
    ("zombie_head", 8907, 32), ("zombie_wall_head", 8939, 8),
];

/// Map a vanilla `1.21.1` (`767`) block registry ID to its Sunrise `26.3` (`777`) block ID.
#[allow(dead_code)]
#[inline]
pub fn map_vanilla_block_767_to_777(block_id: u32) -> Option<u32> {
    let mapped = lookup_run(BLOCK_RUNS_767_TO_777, block_id)? as i32;
    u32::try_from(runtime_remap_static_777("block", mapped)).ok()
}

/// Look up a vanilla Sunrise `26.3` (`777`) block registry ID by name (`minecraft:...` or bare).
/// Handles the `1.21.1` rename `minecraft:chain` -> `minecraft:iron_chain`.
#[allow(dead_code)]
#[inline]
pub fn vanilla_block_name_to_777(name: &str) -> Option<u32> {
    let path = strip_minecraft_prefix(name)?;
    let path = if path == "chain" { "iron_chain" } else { path };
    if let Some(id) = runtime_name_to_777("block", path) {
        return u32::try_from(id).ok();
    }
    let idx = BLOCK_NAME_TO_777.binary_search_by_key(&path, |&(k, _)| k).ok()?;
    Some(BLOCK_NAME_TO_777[idx].1)
}

/// Return `(start_state_id_767, state_count)` for a vanilla `1.21.1` (`767`) block by name.
#[allow(dead_code)]
#[inline]
pub fn vanilla_block_state_info_767(name: &str) -> Option<(u32, u32)> {
    let path = strip_minecraft_prefix(name)?;
    let idx = BLOCK_STATE_INFO_767.binary_search_by_key(&path, |&(k, _, _)| k).ok()?;
    let (_, start, count) = BLOCK_STATE_INFO_767[idx];
    Some((start, count))
}

/// Return the bare vanilla `1.21.1` (`767`) block path owning `state_id` (e.g. `"stone"`).
#[allow(dead_code)]
pub fn vanilla_block_name_from_state_767(state_id: u32) -> Option<&'static str> {
    for &(name, start, count) in BLOCK_STATE_INFO_767 {
        if state_id >= start && state_id < start.saturating_add(count) {
            return Some(name);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Items (`minecraft:item`: 1333 in 767, 1658 in 777)
// ---------------------------------------------------------------------------

const ITEM_RUNS_777_TO_767: &[(u32, u32, u32)] = &[
    (0, 26, 0), (53, 17, 26), (71, 1, 43), (73, 11, 44),
    (85, 1, 55), (87, 34, 56), (121, 3, 93), (124, 4, 112),
    (128, 3, 90), (131, 4, 96), (135, 4, 116), (139, 4, 100),
    (143, 4, 120), (147, 4, 104), (151, 4, 124), (155, 4, 108),
    (159, 10, 128), (170, 2, 138), (173, 12, 140), (186, 1, 152),
    (188, 9, 153), (198, 1, 162), (200, 9, 163), (210, 2, 172),
    (213, 9, 174), (223, 1, 183), (227, 13, 184), (242, 3, 197),
    (248, 18, 200), (298, 1, 218), (302, 17, 219), (320, 9, 236),
    (329, 1, 246), (332, 1, 245), (333, 1, 247), (337, 11, 248),
    (349, 1, 259), (351, 26, 260), (390, 13, 286), (404, 10, 299),
    (415, 9, 309), (425, 1, 318), (427, 13, 319), (441, 24, 332),
    (473, 1, 356), (482, 4, 357), (493, 29, 361), (523, 1, 390),
    (525, 180, 391), (737, 18, 571), (756, 85, 589), (848, 17, 674),
    (866, 1, 691), (868, 14, 692), (883, 1, 706), (885, 11, 707),
    (897, 1, 718), (899, 19, 719), (919, 1, 738), (921, 18, 739),
    (940, 1, 757), (942, 8, 758), (966, 7, 766), (973, 1, 1189),
    (974, 15, 773), (991, 2, 788), (995, 4, 790), (1001, 29, 794),
    (1035, 37, 823), (1076, 33, 860), (1110, 1, 893), (1112, 10, 894),
    (1123, 1, 904), (1125, 15, 905), (1141, 8, 920), (1151, 3, 928),
    (1186, 49, 931), (1236, 3, 980), (1255, 15, 983), (1270, 1, 999),
    (1271, 1, 998), (1272, 8, 1000), (1280, 1, 1019), (1281, 1, 1021),
    (1282, 1, 1049), (1283, 1, 1058), (1284, 1, 1017), (1285, 1, 1024),
    (1286, 1, 1038), (1287, 1, 1044), (1288, 1, 1016), (1289, 1, 1047),
    (1290, 1, 1082), (1291, 1, 1008), (1292, 2, 1011), (1294, 1, 1031),
    (1295, 1, 1035), (1296, 1, 1041), (1297, 2, 1045), (1299, 1, 1053),
    (1300, 1, 1055), (1301, 1, 1010), (1302, 1, 1020), (1303, 1, 1023),
    (1304, 1, 1032), (1305, 1, 1034), (1307, 1, 1054), (1308, 1, 1057),
    (1309, 1, 1067), (1310, 1, 1070), (1311, 2, 1072), (1313, 1, 1009),
    (1314, 1, 1043), (1315, 1, 1064), (1318, 1, 1040), (1319, 1, 1065),
    (1320, 1, 1071), (1321, 1, 1075), (1322, 1, 1077), (1323, 1, 1014),
    (1325, 1, 1025), (1326, 1, 1039), (1328, 2, 1061), (1330, 1, 1068),
    (1331, 2, 1080), (1333, 2, 1084), (1336, 1, 1086), (1337, 1, 1018),
    (1338, 1, 1066), (1339, 1, 1015), (1341, 1, 1022), (1342, 1, 1026),
    (1343, 1, 1036), (1344, 1, 1048), (1345, 1, 1060), (1346, 1, 1063),
    (1347, 2, 1078), (1349, 1, 1030), (1350, 1, 1052), (1351, 1, 1056),
    (1352, 1, 1076), (1353, 1, 1074), (1354, 1, 1013), (1355, 1, 1033),
    (1357, 1, 1037), (1358, 1, 1042), (1359, 2, 1050), (1361, 1, 1069),
    (1362, 1, 1083), (1363, 1, 1087), (1364, 3, 1027), (1367, 1, 1059),
    (1368, 5, 1088), (1373, 1, 1332), (1374, 23, 1093), (1398, 8, 1116),
    (1407, 3, 1124), (1411, 36, 1127), (1454, 3, 1163), (1458, 5, 1166),
    (1464, 4, 1171), (1469, 12, 1175), (1482, 2, 1187), (1484, 1, 1190),
    (1490, 12, 1191), (1504, 13, 1203), (1525, 47, 1216), (1573, 64, 1263),
    (1653, 5, 1327),
];

const ITEM_NAMES_767: &[&str] = &[
    "minecraft:air", "minecraft:stone", "minecraft:granite", "minecraft:polished_granite",
    "minecraft:diorite", "minecraft:polished_diorite", "minecraft:andesite", "minecraft:polished_andesite",
    "minecraft:deepslate", "minecraft:cobbled_deepslate", "minecraft:polished_deepslate", "minecraft:calcite",
    "minecraft:tuff", "minecraft:tuff_slab", "minecraft:tuff_stairs", "minecraft:tuff_wall",
    "minecraft:chiseled_tuff", "minecraft:polished_tuff", "minecraft:polished_tuff_slab", "minecraft:polished_tuff_stairs",
    "minecraft:polished_tuff_wall", "minecraft:tuff_bricks", "minecraft:tuff_brick_slab", "minecraft:tuff_brick_stairs",
    "minecraft:tuff_brick_wall", "minecraft:chiseled_tuff_bricks", "minecraft:dripstone_block", "minecraft:grass_block",
    "minecraft:dirt", "minecraft:coarse_dirt", "minecraft:podzol", "minecraft:rooted_dirt",
    "minecraft:mud", "minecraft:crimson_nylium", "minecraft:warped_nylium", "minecraft:cobblestone",
    "minecraft:oak_planks", "minecraft:spruce_planks", "minecraft:birch_planks", "minecraft:jungle_planks",
    "minecraft:acacia_planks", "minecraft:cherry_planks", "minecraft:dark_oak_planks", "minecraft:mangrove_planks",
    "minecraft:bamboo_planks", "minecraft:crimson_planks", "minecraft:warped_planks", "minecraft:bamboo_mosaic",
    "minecraft:oak_sapling", "minecraft:spruce_sapling", "minecraft:birch_sapling", "minecraft:jungle_sapling",
    "minecraft:acacia_sapling", "minecraft:cherry_sapling", "minecraft:dark_oak_sapling", "minecraft:mangrove_propagule",
    "minecraft:bedrock", "minecraft:sand", "minecraft:suspicious_sand", "minecraft:suspicious_gravel",
    "minecraft:red_sand", "minecraft:gravel", "minecraft:coal_ore", "minecraft:deepslate_coal_ore",
    "minecraft:iron_ore", "minecraft:deepslate_iron_ore", "minecraft:copper_ore", "minecraft:deepslate_copper_ore",
    "minecraft:gold_ore", "minecraft:deepslate_gold_ore", "minecraft:redstone_ore", "minecraft:deepslate_redstone_ore",
    "minecraft:emerald_ore", "minecraft:deepslate_emerald_ore", "minecraft:lapis_ore", "minecraft:deepslate_lapis_ore",
    "minecraft:diamond_ore", "minecraft:deepslate_diamond_ore", "minecraft:nether_gold_ore", "minecraft:nether_quartz_ore",
    "minecraft:ancient_debris", "minecraft:coal_block", "minecraft:raw_iron_block", "minecraft:raw_copper_block",
    "minecraft:raw_gold_block", "minecraft:heavy_core", "minecraft:amethyst_block", "minecraft:budding_amethyst",
    "minecraft:iron_block", "minecraft:copper_block", "minecraft:gold_block", "minecraft:diamond_block",
    "minecraft:netherite_block", "minecraft:exposed_copper", "minecraft:weathered_copper", "minecraft:oxidized_copper",
    "minecraft:chiseled_copper", "minecraft:exposed_chiseled_copper", "minecraft:weathered_chiseled_copper", "minecraft:oxidized_chiseled_copper",
    "minecraft:cut_copper", "minecraft:exposed_cut_copper", "minecraft:weathered_cut_copper", "minecraft:oxidized_cut_copper",
    "minecraft:cut_copper_stairs", "minecraft:exposed_cut_copper_stairs", "minecraft:weathered_cut_copper_stairs", "minecraft:oxidized_cut_copper_stairs",
    "minecraft:cut_copper_slab", "minecraft:exposed_cut_copper_slab", "minecraft:weathered_cut_copper_slab", "minecraft:oxidized_cut_copper_slab",
    "minecraft:waxed_copper_block", "minecraft:waxed_exposed_copper", "minecraft:waxed_weathered_copper", "minecraft:waxed_oxidized_copper",
    "minecraft:waxed_chiseled_copper", "minecraft:waxed_exposed_chiseled_copper", "minecraft:waxed_weathered_chiseled_copper", "minecraft:waxed_oxidized_chiseled_copper",
    "minecraft:waxed_cut_copper", "minecraft:waxed_exposed_cut_copper", "minecraft:waxed_weathered_cut_copper", "minecraft:waxed_oxidized_cut_copper",
    "minecraft:waxed_cut_copper_stairs", "minecraft:waxed_exposed_cut_copper_stairs", "minecraft:waxed_weathered_cut_copper_stairs", "minecraft:waxed_oxidized_cut_copper_stairs",
    "minecraft:waxed_cut_copper_slab", "minecraft:waxed_exposed_cut_copper_slab", "minecraft:waxed_weathered_cut_copper_slab", "minecraft:waxed_oxidized_cut_copper_slab",
    "minecraft:oak_log", "minecraft:spruce_log", "minecraft:birch_log", "minecraft:jungle_log",
    "minecraft:acacia_log", "minecraft:cherry_log", "minecraft:dark_oak_log", "minecraft:mangrove_log",
    "minecraft:mangrove_roots", "minecraft:muddy_mangrove_roots", "minecraft:crimson_stem", "minecraft:warped_stem",
    "minecraft:bamboo_block", "minecraft:stripped_oak_log", "minecraft:stripped_spruce_log", "minecraft:stripped_birch_log",
    "minecraft:stripped_jungle_log", "minecraft:stripped_acacia_log", "minecraft:stripped_cherry_log", "minecraft:stripped_dark_oak_log",
    "minecraft:stripped_mangrove_log", "minecraft:stripped_crimson_stem", "minecraft:stripped_warped_stem", "minecraft:stripped_oak_wood",
    "minecraft:stripped_spruce_wood", "minecraft:stripped_birch_wood", "minecraft:stripped_jungle_wood", "minecraft:stripped_acacia_wood",
    "minecraft:stripped_cherry_wood", "minecraft:stripped_dark_oak_wood", "minecraft:stripped_mangrove_wood", "minecraft:stripped_crimson_hyphae",
    "minecraft:stripped_warped_hyphae", "minecraft:stripped_bamboo_block", "minecraft:oak_wood", "minecraft:spruce_wood",
    "minecraft:birch_wood", "minecraft:jungle_wood", "minecraft:acacia_wood", "minecraft:cherry_wood",
    "minecraft:dark_oak_wood", "minecraft:mangrove_wood", "minecraft:crimson_hyphae", "minecraft:warped_hyphae",
    "minecraft:oak_leaves", "minecraft:spruce_leaves", "minecraft:birch_leaves", "minecraft:jungle_leaves",
    "minecraft:acacia_leaves", "minecraft:cherry_leaves", "minecraft:dark_oak_leaves", "minecraft:mangrove_leaves",
    "minecraft:azalea_leaves", "minecraft:flowering_azalea_leaves", "minecraft:sponge", "minecraft:wet_sponge",
    "minecraft:glass", "minecraft:tinted_glass", "minecraft:lapis_block", "minecraft:sandstone",
    "minecraft:chiseled_sandstone", "minecraft:cut_sandstone", "minecraft:cobweb", "minecraft:short_grass",
    "minecraft:fern", "minecraft:azalea", "minecraft:flowering_azalea", "minecraft:dead_bush",
    "minecraft:seagrass", "minecraft:sea_pickle", "minecraft:white_wool", "minecraft:orange_wool",
    "minecraft:magenta_wool", "minecraft:light_blue_wool", "minecraft:yellow_wool", "minecraft:lime_wool",
    "minecraft:pink_wool", "minecraft:gray_wool", "minecraft:light_gray_wool", "minecraft:cyan_wool",
    "minecraft:purple_wool", "minecraft:blue_wool", "minecraft:brown_wool", "minecraft:green_wool",
    "minecraft:red_wool", "minecraft:black_wool", "minecraft:dandelion", "minecraft:poppy",
    "minecraft:blue_orchid", "minecraft:allium", "minecraft:azure_bluet", "minecraft:red_tulip",
    "minecraft:orange_tulip", "minecraft:white_tulip", "minecraft:pink_tulip", "minecraft:oxeye_daisy",
    "minecraft:cornflower", "minecraft:lily_of_the_valley", "minecraft:wither_rose", "minecraft:torchflower",
    "minecraft:pitcher_plant", "minecraft:spore_blossom", "minecraft:brown_mushroom", "minecraft:red_mushroom",
    "minecraft:crimson_fungus", "minecraft:warped_fungus", "minecraft:crimson_roots", "minecraft:warped_roots",
    "minecraft:nether_sprouts", "minecraft:weeping_vines", "minecraft:twisting_vines", "minecraft:sugar_cane",
    "minecraft:kelp", "minecraft:moss_carpet", "minecraft:pink_petals", "minecraft:moss_block",
    "minecraft:hanging_roots", "minecraft:big_dripleaf", "minecraft:small_dripleaf", "minecraft:bamboo",
    "minecraft:oak_slab", "minecraft:spruce_slab", "minecraft:birch_slab", "minecraft:jungle_slab",
    "minecraft:acacia_slab", "minecraft:cherry_slab", "minecraft:dark_oak_slab", "minecraft:mangrove_slab",
    "minecraft:bamboo_slab", "minecraft:bamboo_mosaic_slab", "minecraft:crimson_slab", "minecraft:warped_slab",
    "minecraft:stone_slab", "minecraft:smooth_stone_slab", "minecraft:sandstone_slab", "minecraft:cut_sandstone_slab",
    "minecraft:petrified_oak_slab", "minecraft:cobblestone_slab", "minecraft:brick_slab", "minecraft:stone_brick_slab",
    "minecraft:mud_brick_slab", "minecraft:nether_brick_slab", "minecraft:quartz_slab", "minecraft:red_sandstone_slab",
    "minecraft:cut_red_sandstone_slab", "minecraft:purpur_slab", "minecraft:prismarine_slab", "minecraft:prismarine_brick_slab",
    "minecraft:dark_prismarine_slab", "minecraft:smooth_quartz", "minecraft:smooth_red_sandstone", "minecraft:smooth_sandstone",
    "minecraft:smooth_stone", "minecraft:bricks", "minecraft:bookshelf", "minecraft:chiseled_bookshelf",
    "minecraft:decorated_pot", "minecraft:mossy_cobblestone", "minecraft:obsidian", "minecraft:torch",
    "minecraft:end_rod", "minecraft:chorus_plant", "minecraft:chorus_flower", "minecraft:purpur_block",
    "minecraft:purpur_pillar", "minecraft:purpur_stairs", "minecraft:spawner", "minecraft:chest",
    "minecraft:crafting_table", "minecraft:farmland", "minecraft:furnace", "minecraft:ladder",
    "minecraft:cobblestone_stairs", "minecraft:snow", "minecraft:ice", "minecraft:snow_block",
    "minecraft:cactus", "minecraft:clay", "minecraft:jukebox", "minecraft:oak_fence",
    "minecraft:spruce_fence", "minecraft:birch_fence", "minecraft:jungle_fence", "minecraft:acacia_fence",
    "minecraft:cherry_fence", "minecraft:dark_oak_fence", "minecraft:mangrove_fence", "minecraft:bamboo_fence",
    "minecraft:crimson_fence", "minecraft:warped_fence", "minecraft:pumpkin", "minecraft:carved_pumpkin",
    "minecraft:jack_o_lantern", "minecraft:netherrack", "minecraft:soul_sand", "minecraft:soul_soil",
    "minecraft:basalt", "minecraft:polished_basalt", "minecraft:smooth_basalt", "minecraft:soul_torch",
    "minecraft:glowstone", "minecraft:infested_stone", "minecraft:infested_cobblestone", "minecraft:infested_stone_bricks",
    "minecraft:infested_mossy_stone_bricks", "minecraft:infested_cracked_stone_bricks", "minecraft:infested_chiseled_stone_bricks", "minecraft:infested_deepslate",
    "minecraft:stone_bricks", "minecraft:mossy_stone_bricks", "minecraft:cracked_stone_bricks", "minecraft:chiseled_stone_bricks",
    "minecraft:packed_mud", "minecraft:mud_bricks", "minecraft:deepslate_bricks", "minecraft:cracked_deepslate_bricks",
    "minecraft:deepslate_tiles", "minecraft:cracked_deepslate_tiles", "minecraft:chiseled_deepslate", "minecraft:reinforced_deepslate",
    "minecraft:brown_mushroom_block", "minecraft:red_mushroom_block", "minecraft:mushroom_stem", "minecraft:iron_bars",
    "minecraft:chain", "minecraft:glass_pane", "minecraft:melon", "minecraft:vine",
    "minecraft:glow_lichen", "minecraft:brick_stairs", "minecraft:stone_brick_stairs", "minecraft:mud_brick_stairs",
    "minecraft:mycelium", "minecraft:lily_pad", "minecraft:nether_bricks", "minecraft:cracked_nether_bricks",
    "minecraft:chiseled_nether_bricks", "minecraft:nether_brick_fence", "minecraft:nether_brick_stairs", "minecraft:sculk",
    "minecraft:sculk_vein", "minecraft:sculk_catalyst", "minecraft:sculk_shrieker", "minecraft:enchanting_table",
    "minecraft:end_portal_frame", "minecraft:end_stone", "minecraft:end_stone_bricks", "minecraft:dragon_egg",
    "minecraft:sandstone_stairs", "minecraft:ender_chest", "minecraft:emerald_block", "minecraft:oak_stairs",
    "minecraft:spruce_stairs", "minecraft:birch_stairs", "minecraft:jungle_stairs", "minecraft:acacia_stairs",
    "minecraft:cherry_stairs", "minecraft:dark_oak_stairs", "minecraft:mangrove_stairs", "minecraft:bamboo_stairs",
    "minecraft:bamboo_mosaic_stairs", "minecraft:crimson_stairs", "minecraft:warped_stairs", "minecraft:command_block",
    "minecraft:beacon", "minecraft:cobblestone_wall", "minecraft:mossy_cobblestone_wall", "minecraft:brick_wall",
    "minecraft:prismarine_wall", "minecraft:red_sandstone_wall", "minecraft:mossy_stone_brick_wall", "minecraft:granite_wall",
    "minecraft:stone_brick_wall", "minecraft:mud_brick_wall", "minecraft:nether_brick_wall", "minecraft:andesite_wall",
    "minecraft:red_nether_brick_wall", "minecraft:sandstone_wall", "minecraft:end_stone_brick_wall", "minecraft:diorite_wall",
    "minecraft:blackstone_wall", "minecraft:polished_blackstone_wall", "minecraft:polished_blackstone_brick_wall", "minecraft:cobbled_deepslate_wall",
    "minecraft:polished_deepslate_wall", "minecraft:deepslate_brick_wall", "minecraft:deepslate_tile_wall", "minecraft:anvil",
    "minecraft:chipped_anvil", "minecraft:damaged_anvil", "minecraft:chiseled_quartz_block", "minecraft:quartz_block",
    "minecraft:quartz_bricks", "minecraft:quartz_pillar", "minecraft:quartz_stairs", "minecraft:white_terracotta",
    "minecraft:orange_terracotta", "minecraft:magenta_terracotta", "minecraft:light_blue_terracotta", "minecraft:yellow_terracotta",
    "minecraft:lime_terracotta", "minecraft:pink_terracotta", "minecraft:gray_terracotta", "minecraft:light_gray_terracotta",
    "minecraft:cyan_terracotta", "minecraft:purple_terracotta", "minecraft:blue_terracotta", "minecraft:brown_terracotta",
    "minecraft:green_terracotta", "minecraft:red_terracotta", "minecraft:black_terracotta", "minecraft:barrier",
    "minecraft:light", "minecraft:hay_block", "minecraft:white_carpet", "minecraft:orange_carpet",
    "minecraft:magenta_carpet", "minecraft:light_blue_carpet", "minecraft:yellow_carpet", "minecraft:lime_carpet",
    "minecraft:pink_carpet", "minecraft:gray_carpet", "minecraft:light_gray_carpet", "minecraft:cyan_carpet",
    "minecraft:purple_carpet", "minecraft:blue_carpet", "minecraft:brown_carpet", "minecraft:green_carpet",
    "minecraft:red_carpet", "minecraft:black_carpet", "minecraft:terracotta", "minecraft:packed_ice",
    "minecraft:dirt_path", "minecraft:sunflower", "minecraft:lilac", "minecraft:rose_bush",
    "minecraft:peony", "minecraft:tall_grass", "minecraft:large_fern", "minecraft:white_stained_glass",
    "minecraft:orange_stained_glass", "minecraft:magenta_stained_glass", "minecraft:light_blue_stained_glass", "minecraft:yellow_stained_glass",
    "minecraft:lime_stained_glass", "minecraft:pink_stained_glass", "minecraft:gray_stained_glass", "minecraft:light_gray_stained_glass",
    "minecraft:cyan_stained_glass", "minecraft:purple_stained_glass", "minecraft:blue_stained_glass", "minecraft:brown_stained_glass",
    "minecraft:green_stained_glass", "minecraft:red_stained_glass", "minecraft:black_stained_glass", "minecraft:white_stained_glass_pane",
    "minecraft:orange_stained_glass_pane", "minecraft:magenta_stained_glass_pane", "minecraft:light_blue_stained_glass_pane", "minecraft:yellow_stained_glass_pane",
    "minecraft:lime_stained_glass_pane", "minecraft:pink_stained_glass_pane", "minecraft:gray_stained_glass_pane", "minecraft:light_gray_stained_glass_pane",
    "minecraft:cyan_stained_glass_pane", "minecraft:purple_stained_glass_pane", "minecraft:blue_stained_glass_pane", "minecraft:brown_stained_glass_pane",
    "minecraft:green_stained_glass_pane", "minecraft:red_stained_glass_pane", "minecraft:black_stained_glass_pane", "minecraft:prismarine",
    "minecraft:prismarine_bricks", "minecraft:dark_prismarine", "minecraft:prismarine_stairs", "minecraft:prismarine_brick_stairs",
    "minecraft:dark_prismarine_stairs", "minecraft:sea_lantern", "minecraft:red_sandstone", "minecraft:chiseled_red_sandstone",
    "minecraft:cut_red_sandstone", "minecraft:red_sandstone_stairs", "minecraft:repeating_command_block", "minecraft:chain_command_block",
    "minecraft:magma_block", "minecraft:nether_wart_block", "minecraft:warped_wart_block", "minecraft:red_nether_bricks",
    "minecraft:bone_block", "minecraft:structure_void", "minecraft:shulker_box", "minecraft:white_shulker_box",
    "minecraft:orange_shulker_box", "minecraft:magenta_shulker_box", "minecraft:light_blue_shulker_box", "minecraft:yellow_shulker_box",
    "minecraft:lime_shulker_box", "minecraft:pink_shulker_box", "minecraft:gray_shulker_box", "minecraft:light_gray_shulker_box",
    "minecraft:cyan_shulker_box", "minecraft:purple_shulker_box", "minecraft:blue_shulker_box", "minecraft:brown_shulker_box",
    "minecraft:green_shulker_box", "minecraft:red_shulker_box", "minecraft:black_shulker_box", "minecraft:white_glazed_terracotta",
    "minecraft:orange_glazed_terracotta", "minecraft:magenta_glazed_terracotta", "minecraft:light_blue_glazed_terracotta", "minecraft:yellow_glazed_terracotta",
    "minecraft:lime_glazed_terracotta", "minecraft:pink_glazed_terracotta", "minecraft:gray_glazed_terracotta", "minecraft:light_gray_glazed_terracotta",
    "minecraft:cyan_glazed_terracotta", "minecraft:purple_glazed_terracotta", "minecraft:blue_glazed_terracotta", "minecraft:brown_glazed_terracotta",
    "minecraft:green_glazed_terracotta", "minecraft:red_glazed_terracotta", "minecraft:black_glazed_terracotta", "minecraft:white_concrete",
    "minecraft:orange_concrete", "minecraft:magenta_concrete", "minecraft:light_blue_concrete", "minecraft:yellow_concrete",
    "minecraft:lime_concrete", "minecraft:pink_concrete", "minecraft:gray_concrete", "minecraft:light_gray_concrete",
    "minecraft:cyan_concrete", "minecraft:purple_concrete", "minecraft:blue_concrete", "minecraft:brown_concrete",
    "minecraft:green_concrete", "minecraft:red_concrete", "minecraft:black_concrete", "minecraft:white_concrete_powder",
    "minecraft:orange_concrete_powder", "minecraft:magenta_concrete_powder", "minecraft:light_blue_concrete_powder", "minecraft:yellow_concrete_powder",
    "minecraft:lime_concrete_powder", "minecraft:pink_concrete_powder", "minecraft:gray_concrete_powder", "minecraft:light_gray_concrete_powder",
    "minecraft:cyan_concrete_powder", "minecraft:purple_concrete_powder", "minecraft:blue_concrete_powder", "minecraft:brown_concrete_powder",
    "minecraft:green_concrete_powder", "minecraft:red_concrete_powder", "minecraft:black_concrete_powder", "minecraft:turtle_egg",
    "minecraft:sniffer_egg", "minecraft:dead_tube_coral_block", "minecraft:dead_brain_coral_block", "minecraft:dead_bubble_coral_block",
    "minecraft:dead_fire_coral_block", "minecraft:dead_horn_coral_block", "minecraft:tube_coral_block", "minecraft:brain_coral_block",
    "minecraft:bubble_coral_block", "minecraft:fire_coral_block", "minecraft:horn_coral_block", "minecraft:tube_coral",
    "minecraft:brain_coral", "minecraft:bubble_coral", "minecraft:fire_coral", "minecraft:horn_coral",
    "minecraft:dead_brain_coral", "minecraft:dead_bubble_coral", "minecraft:dead_fire_coral", "minecraft:dead_horn_coral",
    "minecraft:dead_tube_coral", "minecraft:tube_coral_fan", "minecraft:brain_coral_fan", "minecraft:bubble_coral_fan",
    "minecraft:fire_coral_fan", "minecraft:horn_coral_fan", "minecraft:dead_tube_coral_fan", "minecraft:dead_brain_coral_fan",
    "minecraft:dead_bubble_coral_fan", "minecraft:dead_fire_coral_fan", "minecraft:dead_horn_coral_fan", "minecraft:blue_ice",
    "minecraft:conduit", "minecraft:polished_granite_stairs", "minecraft:smooth_red_sandstone_stairs", "minecraft:mossy_stone_brick_stairs",
    "minecraft:polished_diorite_stairs", "minecraft:mossy_cobblestone_stairs", "minecraft:end_stone_brick_stairs", "minecraft:stone_stairs",
    "minecraft:smooth_sandstone_stairs", "minecraft:smooth_quartz_stairs", "minecraft:granite_stairs", "minecraft:andesite_stairs",
    "minecraft:red_nether_brick_stairs", "minecraft:polished_andesite_stairs", "minecraft:diorite_stairs", "minecraft:cobbled_deepslate_stairs",
    "minecraft:polished_deepslate_stairs", "minecraft:deepslate_brick_stairs", "minecraft:deepslate_tile_stairs", "minecraft:polished_granite_slab",
    "minecraft:smooth_red_sandstone_slab", "minecraft:mossy_stone_brick_slab", "minecraft:polished_diorite_slab", "minecraft:mossy_cobblestone_slab",
    "minecraft:end_stone_brick_slab", "minecraft:smooth_sandstone_slab", "minecraft:smooth_quartz_slab", "minecraft:granite_slab",
    "minecraft:andesite_slab", "minecraft:red_nether_brick_slab", "minecraft:polished_andesite_slab", "minecraft:diorite_slab",
    "minecraft:cobbled_deepslate_slab", "minecraft:polished_deepslate_slab", "minecraft:deepslate_brick_slab", "minecraft:deepslate_tile_slab",
    "minecraft:scaffolding", "minecraft:redstone", "minecraft:redstone_torch", "minecraft:redstone_block",
    "minecraft:repeater", "minecraft:comparator", "minecraft:piston", "minecraft:sticky_piston",
    "minecraft:slime_block", "minecraft:honey_block", "minecraft:observer", "minecraft:hopper",
    "minecraft:dispenser", "minecraft:dropper", "minecraft:lectern", "minecraft:target",
    "minecraft:lever", "minecraft:lightning_rod", "minecraft:daylight_detector", "minecraft:sculk_sensor",
    "minecraft:calibrated_sculk_sensor", "minecraft:tripwire_hook", "minecraft:trapped_chest", "minecraft:tnt",
    "minecraft:redstone_lamp", "minecraft:note_block", "minecraft:stone_button", "minecraft:polished_blackstone_button",
    "minecraft:oak_button", "minecraft:spruce_button", "minecraft:birch_button", "minecraft:jungle_button",
    "minecraft:acacia_button", "minecraft:cherry_button", "minecraft:dark_oak_button", "minecraft:mangrove_button",
    "minecraft:bamboo_button", "minecraft:crimson_button", "minecraft:warped_button", "minecraft:stone_pressure_plate",
    "minecraft:polished_blackstone_pressure_plate", "minecraft:light_weighted_pressure_plate", "minecraft:heavy_weighted_pressure_plate", "minecraft:oak_pressure_plate",
    "minecraft:spruce_pressure_plate", "minecraft:birch_pressure_plate", "minecraft:jungle_pressure_plate", "minecraft:acacia_pressure_plate",
    "minecraft:cherry_pressure_plate", "minecraft:dark_oak_pressure_plate", "minecraft:mangrove_pressure_plate", "minecraft:bamboo_pressure_plate",
    "minecraft:crimson_pressure_plate", "minecraft:warped_pressure_plate", "minecraft:iron_door", "minecraft:oak_door",
    "minecraft:spruce_door", "minecraft:birch_door", "minecraft:jungle_door", "minecraft:acacia_door",
    "minecraft:cherry_door", "minecraft:dark_oak_door", "minecraft:mangrove_door", "minecraft:bamboo_door",
    "minecraft:crimson_door", "minecraft:warped_door", "minecraft:copper_door", "minecraft:exposed_copper_door",
    "minecraft:weathered_copper_door", "minecraft:oxidized_copper_door", "minecraft:waxed_copper_door", "minecraft:waxed_exposed_copper_door",
    "minecraft:waxed_weathered_copper_door", "minecraft:waxed_oxidized_copper_door", "minecraft:iron_trapdoor", "minecraft:oak_trapdoor",
    "minecraft:spruce_trapdoor", "minecraft:birch_trapdoor", "minecraft:jungle_trapdoor", "minecraft:acacia_trapdoor",
    "minecraft:cherry_trapdoor", "minecraft:dark_oak_trapdoor", "minecraft:mangrove_trapdoor", "minecraft:bamboo_trapdoor",
    "minecraft:crimson_trapdoor", "minecraft:warped_trapdoor", "minecraft:copper_trapdoor", "minecraft:exposed_copper_trapdoor",
    "minecraft:weathered_copper_trapdoor", "minecraft:oxidized_copper_trapdoor", "minecraft:waxed_copper_trapdoor", "minecraft:waxed_exposed_copper_trapdoor",
    "minecraft:waxed_weathered_copper_trapdoor", "minecraft:waxed_oxidized_copper_trapdoor", "minecraft:oak_fence_gate", "minecraft:spruce_fence_gate",
    "minecraft:birch_fence_gate", "minecraft:jungle_fence_gate", "minecraft:acacia_fence_gate", "minecraft:cherry_fence_gate",
    "minecraft:dark_oak_fence_gate", "minecraft:mangrove_fence_gate", "minecraft:bamboo_fence_gate", "minecraft:crimson_fence_gate",
    "minecraft:warped_fence_gate", "minecraft:powered_rail", "minecraft:detector_rail", "minecraft:rail",
    "minecraft:activator_rail", "minecraft:saddle", "minecraft:minecart", "minecraft:chest_minecart",
    "minecraft:furnace_minecart", "minecraft:tnt_minecart", "minecraft:hopper_minecart", "minecraft:carrot_on_a_stick",
    "minecraft:warped_fungus_on_a_stick", "minecraft:elytra", "minecraft:oak_boat", "minecraft:oak_chest_boat",
    "minecraft:spruce_boat", "minecraft:spruce_chest_boat", "minecraft:birch_boat", "minecraft:birch_chest_boat",
    "minecraft:jungle_boat", "minecraft:jungle_chest_boat", "minecraft:acacia_boat", "minecraft:acacia_chest_boat",
    "minecraft:cherry_boat", "minecraft:cherry_chest_boat", "minecraft:dark_oak_boat", "minecraft:dark_oak_chest_boat",
    "minecraft:mangrove_boat", "minecraft:mangrove_chest_boat", "minecraft:bamboo_raft", "minecraft:bamboo_chest_raft",
    "minecraft:structure_block", "minecraft:jigsaw", "minecraft:turtle_helmet", "minecraft:turtle_scute",
    "minecraft:armadillo_scute", "minecraft:wolf_armor", "minecraft:flint_and_steel", "minecraft:bowl",
    "minecraft:apple", "minecraft:bow", "minecraft:arrow", "minecraft:coal",
    "minecraft:charcoal", "minecraft:diamond", "minecraft:emerald", "minecraft:lapis_lazuli",
    "minecraft:quartz", "minecraft:amethyst_shard", "minecraft:raw_iron", "minecraft:iron_ingot",
    "minecraft:raw_copper", "minecraft:copper_ingot", "minecraft:raw_gold", "minecraft:gold_ingot",
    "minecraft:netherite_ingot", "minecraft:netherite_scrap", "minecraft:wooden_sword", "minecraft:wooden_shovel",
    "minecraft:wooden_pickaxe", "minecraft:wooden_axe", "minecraft:wooden_hoe", "minecraft:stone_sword",
    "minecraft:stone_shovel", "minecraft:stone_pickaxe", "minecraft:stone_axe", "minecraft:stone_hoe",
    "minecraft:golden_sword", "minecraft:golden_shovel", "minecraft:golden_pickaxe", "minecraft:golden_axe",
    "minecraft:golden_hoe", "minecraft:iron_sword", "minecraft:iron_shovel", "minecraft:iron_pickaxe",
    "minecraft:iron_axe", "minecraft:iron_hoe", "minecraft:diamond_sword", "minecraft:diamond_shovel",
    "minecraft:diamond_pickaxe", "minecraft:diamond_axe", "minecraft:diamond_hoe", "minecraft:netherite_sword",
    "minecraft:netherite_shovel", "minecraft:netherite_pickaxe", "minecraft:netherite_axe", "minecraft:netherite_hoe",
    "minecraft:stick", "minecraft:mushroom_stew", "minecraft:string", "minecraft:feather",
    "minecraft:gunpowder", "minecraft:wheat_seeds", "minecraft:wheat", "minecraft:bread",
    "minecraft:leather_helmet", "minecraft:leather_chestplate", "minecraft:leather_leggings", "minecraft:leather_boots",
    "minecraft:chainmail_helmet", "minecraft:chainmail_chestplate", "minecraft:chainmail_leggings", "minecraft:chainmail_boots",
    "minecraft:iron_helmet", "minecraft:iron_chestplate", "minecraft:iron_leggings", "minecraft:iron_boots",
    "minecraft:diamond_helmet", "minecraft:diamond_chestplate", "minecraft:diamond_leggings", "minecraft:diamond_boots",
    "minecraft:golden_helmet", "minecraft:golden_chestplate", "minecraft:golden_leggings", "minecraft:golden_boots",
    "minecraft:netherite_helmet", "minecraft:netherite_chestplate", "minecraft:netherite_leggings", "minecraft:netherite_boots",
    "minecraft:flint", "minecraft:porkchop", "minecraft:cooked_porkchop", "minecraft:painting",
    "minecraft:golden_apple", "minecraft:enchanted_golden_apple", "minecraft:oak_sign", "minecraft:spruce_sign",
    "minecraft:birch_sign", "minecraft:jungle_sign", "minecraft:acacia_sign", "minecraft:cherry_sign",
    "minecraft:dark_oak_sign", "minecraft:mangrove_sign", "minecraft:bamboo_sign", "minecraft:crimson_sign",
    "minecraft:warped_sign", "minecraft:oak_hanging_sign", "minecraft:spruce_hanging_sign", "minecraft:birch_hanging_sign",
    "minecraft:jungle_hanging_sign", "minecraft:acacia_hanging_sign", "minecraft:cherry_hanging_sign", "minecraft:dark_oak_hanging_sign",
    "minecraft:mangrove_hanging_sign", "minecraft:bamboo_hanging_sign", "minecraft:crimson_hanging_sign", "minecraft:warped_hanging_sign",
    "minecraft:bucket", "minecraft:water_bucket", "minecraft:lava_bucket", "minecraft:powder_snow_bucket",
    "minecraft:snowball", "minecraft:leather", "minecraft:milk_bucket", "minecraft:pufferfish_bucket",
    "minecraft:salmon_bucket", "minecraft:cod_bucket", "minecraft:tropical_fish_bucket", "minecraft:axolotl_bucket",
    "minecraft:tadpole_bucket", "minecraft:brick", "minecraft:clay_ball", "minecraft:dried_kelp_block",
    "minecraft:paper", "minecraft:book", "minecraft:slime_ball", "minecraft:egg",
    "minecraft:compass", "minecraft:recovery_compass", "minecraft:bundle", "minecraft:fishing_rod",
    "minecraft:clock", "minecraft:spyglass", "minecraft:glowstone_dust", "minecraft:cod",
    "minecraft:salmon", "minecraft:tropical_fish", "minecraft:pufferfish", "minecraft:cooked_cod",
    "minecraft:cooked_salmon", "minecraft:ink_sac", "minecraft:glow_ink_sac", "minecraft:cocoa_beans",
    "minecraft:white_dye", "minecraft:orange_dye", "minecraft:magenta_dye", "minecraft:light_blue_dye",
    "minecraft:yellow_dye", "minecraft:lime_dye", "minecraft:pink_dye", "minecraft:gray_dye",
    "minecraft:light_gray_dye", "minecraft:cyan_dye", "minecraft:purple_dye", "minecraft:blue_dye",
    "minecraft:brown_dye", "minecraft:green_dye", "minecraft:red_dye", "minecraft:black_dye",
    "minecraft:bone_meal", "minecraft:bone", "minecraft:sugar", "minecraft:cake",
    "minecraft:white_bed", "minecraft:orange_bed", "minecraft:magenta_bed", "minecraft:light_blue_bed",
    "minecraft:yellow_bed", "minecraft:lime_bed", "minecraft:pink_bed", "minecraft:gray_bed",
    "minecraft:light_gray_bed", "minecraft:cyan_bed", "minecraft:purple_bed", "minecraft:blue_bed",
    "minecraft:brown_bed", "minecraft:green_bed", "minecraft:red_bed", "minecraft:black_bed",
    "minecraft:cookie", "minecraft:crafter", "minecraft:filled_map", "minecraft:shears",
    "minecraft:melon_slice", "minecraft:dried_kelp", "minecraft:pumpkin_seeds", "minecraft:melon_seeds",
    "minecraft:beef", "minecraft:cooked_beef", "minecraft:chicken", "minecraft:cooked_chicken",
    "minecraft:rotten_flesh", "minecraft:ender_pearl", "minecraft:blaze_rod", "minecraft:ghast_tear",
    "minecraft:gold_nugget", "minecraft:nether_wart", "minecraft:potion", "minecraft:glass_bottle",
    "minecraft:spider_eye", "minecraft:fermented_spider_eye", "minecraft:blaze_powder", "minecraft:magma_cream",
    "minecraft:brewing_stand", "minecraft:cauldron", "minecraft:ender_eye", "minecraft:glistering_melon_slice",
    "minecraft:armadillo_spawn_egg", "minecraft:allay_spawn_egg", "minecraft:axolotl_spawn_egg", "minecraft:bat_spawn_egg",
    "minecraft:bee_spawn_egg", "minecraft:blaze_spawn_egg", "minecraft:bogged_spawn_egg", "minecraft:breeze_spawn_egg",
    "minecraft:cat_spawn_egg", "minecraft:camel_spawn_egg", "minecraft:cave_spider_spawn_egg", "minecraft:chicken_spawn_egg",
    "minecraft:cod_spawn_egg", "minecraft:cow_spawn_egg", "minecraft:creeper_spawn_egg", "minecraft:dolphin_spawn_egg",
    "minecraft:donkey_spawn_egg", "minecraft:drowned_spawn_egg", "minecraft:elder_guardian_spawn_egg", "minecraft:ender_dragon_spawn_egg",
    "minecraft:enderman_spawn_egg", "minecraft:endermite_spawn_egg", "minecraft:evoker_spawn_egg", "minecraft:fox_spawn_egg",
    "minecraft:frog_spawn_egg", "minecraft:ghast_spawn_egg", "minecraft:glow_squid_spawn_egg", "minecraft:goat_spawn_egg",
    "minecraft:guardian_spawn_egg", "minecraft:hoglin_spawn_egg", "minecraft:horse_spawn_egg", "minecraft:husk_spawn_egg",
    "minecraft:iron_golem_spawn_egg", "minecraft:llama_spawn_egg", "minecraft:magma_cube_spawn_egg", "minecraft:mooshroom_spawn_egg",
    "minecraft:mule_spawn_egg", "minecraft:ocelot_spawn_egg", "minecraft:panda_spawn_egg", "minecraft:parrot_spawn_egg",
    "minecraft:phantom_spawn_egg", "minecraft:pig_spawn_egg", "minecraft:piglin_spawn_egg", "minecraft:piglin_brute_spawn_egg",
    "minecraft:pillager_spawn_egg", "minecraft:polar_bear_spawn_egg", "minecraft:pufferfish_spawn_egg", "minecraft:rabbit_spawn_egg",
    "minecraft:ravager_spawn_egg", "minecraft:salmon_spawn_egg", "minecraft:sheep_spawn_egg", "minecraft:shulker_spawn_egg",
    "minecraft:silverfish_spawn_egg", "minecraft:skeleton_spawn_egg", "minecraft:skeleton_horse_spawn_egg", "minecraft:slime_spawn_egg",
    "minecraft:sniffer_spawn_egg", "minecraft:snow_golem_spawn_egg", "minecraft:spider_spawn_egg", "minecraft:squid_spawn_egg",
    "minecraft:stray_spawn_egg", "minecraft:strider_spawn_egg", "minecraft:tadpole_spawn_egg", "minecraft:trader_llama_spawn_egg",
    "minecraft:tropical_fish_spawn_egg", "minecraft:turtle_spawn_egg", "minecraft:vex_spawn_egg", "minecraft:villager_spawn_egg",
    "minecraft:vindicator_spawn_egg", "minecraft:wandering_trader_spawn_egg", "minecraft:warden_spawn_egg", "minecraft:witch_spawn_egg",
    "minecraft:wither_spawn_egg", "minecraft:wither_skeleton_spawn_egg", "minecraft:wolf_spawn_egg", "minecraft:zoglin_spawn_egg",
    "minecraft:zombie_spawn_egg", "minecraft:zombie_horse_spawn_egg", "minecraft:zombie_villager_spawn_egg", "minecraft:zombified_piglin_spawn_egg",
    "minecraft:experience_bottle", "minecraft:fire_charge", "minecraft:wind_charge", "minecraft:writable_book",
    "minecraft:written_book", "minecraft:mace", "minecraft:item_frame", "minecraft:glow_item_frame",
    "minecraft:flower_pot", "minecraft:carrot", "minecraft:potato", "minecraft:baked_potato",
    "minecraft:poisonous_potato", "minecraft:map", "minecraft:golden_carrot", "minecraft:skeleton_skull",
    "minecraft:wither_skeleton_skull", "minecraft:player_head", "minecraft:zombie_head", "minecraft:creeper_head",
    "minecraft:dragon_head", "minecraft:piglin_head", "minecraft:nether_star", "minecraft:pumpkin_pie",
    "minecraft:firework_rocket", "minecraft:firework_star", "minecraft:enchanted_book", "minecraft:nether_brick",
    "minecraft:prismarine_shard", "minecraft:prismarine_crystals", "minecraft:rabbit", "minecraft:cooked_rabbit",
    "minecraft:rabbit_stew", "minecraft:rabbit_foot", "minecraft:rabbit_hide", "minecraft:armor_stand",
    "minecraft:iron_horse_armor", "minecraft:golden_horse_armor", "minecraft:diamond_horse_armor", "minecraft:leather_horse_armor",
    "minecraft:lead", "minecraft:name_tag", "minecraft:command_block_minecart", "minecraft:mutton",
    "minecraft:cooked_mutton", "minecraft:white_banner", "minecraft:orange_banner", "minecraft:magenta_banner",
    "minecraft:light_blue_banner", "minecraft:yellow_banner", "minecraft:lime_banner", "minecraft:pink_banner",
    "minecraft:gray_banner", "minecraft:light_gray_banner", "minecraft:cyan_banner", "minecraft:purple_banner",
    "minecraft:blue_banner", "minecraft:brown_banner", "minecraft:green_banner", "minecraft:red_banner",
    "minecraft:black_banner", "minecraft:end_crystal", "minecraft:chorus_fruit", "minecraft:popped_chorus_fruit",
    "minecraft:torchflower_seeds", "minecraft:pitcher_pod", "minecraft:beetroot", "minecraft:beetroot_seeds",
    "minecraft:beetroot_soup", "minecraft:dragon_breath", "minecraft:splash_potion", "minecraft:spectral_arrow",
    "minecraft:tipped_arrow", "minecraft:lingering_potion", "minecraft:shield", "minecraft:totem_of_undying",
    "minecraft:shulker_shell", "minecraft:iron_nugget", "minecraft:knowledge_book", "minecraft:debug_stick",
    "minecraft:music_disc_13", "minecraft:music_disc_cat", "minecraft:music_disc_blocks", "minecraft:music_disc_chirp",
    "minecraft:music_disc_creator", "minecraft:music_disc_creator_music_box", "minecraft:music_disc_far", "minecraft:music_disc_mall",
    "minecraft:music_disc_mellohi", "minecraft:music_disc_stal", "minecraft:music_disc_strad", "minecraft:music_disc_ward",
    "minecraft:music_disc_11", "minecraft:music_disc_wait", "minecraft:music_disc_otherside", "minecraft:music_disc_relic",
    "minecraft:music_disc_5", "minecraft:music_disc_pigstep", "minecraft:music_disc_precipice", "minecraft:disc_fragment_5",
    "minecraft:trident", "minecraft:phantom_membrane", "minecraft:nautilus_shell", "minecraft:heart_of_the_sea",
    "minecraft:crossbow", "minecraft:suspicious_stew", "minecraft:loom", "minecraft:flower_banner_pattern",
    "minecraft:creeper_banner_pattern", "minecraft:skull_banner_pattern", "minecraft:mojang_banner_pattern", "minecraft:globe_banner_pattern",
    "minecraft:piglin_banner_pattern", "minecraft:flow_banner_pattern", "minecraft:guster_banner_pattern", "minecraft:goat_horn",
    "minecraft:composter", "minecraft:barrel", "minecraft:smoker", "minecraft:blast_furnace",
    "minecraft:cartography_table", "minecraft:fletching_table", "minecraft:grindstone", "minecraft:smithing_table",
    "minecraft:stonecutter", "minecraft:bell", "minecraft:lantern", "minecraft:soul_lantern",
    "minecraft:sweet_berries", "minecraft:glow_berries", "minecraft:campfire", "minecraft:soul_campfire",
    "minecraft:shroomlight", "minecraft:honeycomb", "minecraft:bee_nest", "minecraft:beehive",
    "minecraft:honey_bottle", "minecraft:honeycomb_block", "minecraft:lodestone", "minecraft:crying_obsidian",
    "minecraft:blackstone", "minecraft:blackstone_slab", "minecraft:blackstone_stairs", "minecraft:gilded_blackstone",
    "minecraft:polished_blackstone", "minecraft:polished_blackstone_slab", "minecraft:polished_blackstone_stairs", "minecraft:chiseled_polished_blackstone",
    "minecraft:polished_blackstone_bricks", "minecraft:polished_blackstone_brick_slab", "minecraft:polished_blackstone_brick_stairs", "minecraft:cracked_polished_blackstone_bricks",
    "minecraft:respawn_anchor", "minecraft:candle", "minecraft:white_candle", "minecraft:orange_candle",
    "minecraft:magenta_candle", "minecraft:light_blue_candle", "minecraft:yellow_candle", "minecraft:lime_candle",
    "minecraft:pink_candle", "minecraft:gray_candle", "minecraft:light_gray_candle", "minecraft:cyan_candle",
    "minecraft:purple_candle", "minecraft:blue_candle", "minecraft:brown_candle", "minecraft:green_candle",
    "minecraft:red_candle", "minecraft:black_candle", "minecraft:small_amethyst_bud", "minecraft:medium_amethyst_bud",
    "minecraft:large_amethyst_bud", "minecraft:amethyst_cluster", "minecraft:pointed_dripstone", "minecraft:ochre_froglight",
    "minecraft:verdant_froglight", "minecraft:pearlescent_froglight", "minecraft:frogspawn", "minecraft:echo_shard",
    "minecraft:brush", "minecraft:netherite_upgrade_smithing_template", "minecraft:sentry_armor_trim_smithing_template", "minecraft:dune_armor_trim_smithing_template",
    "minecraft:coast_armor_trim_smithing_template", "minecraft:wild_armor_trim_smithing_template", "minecraft:ward_armor_trim_smithing_template", "minecraft:eye_armor_trim_smithing_template",
    "minecraft:vex_armor_trim_smithing_template", "minecraft:tide_armor_trim_smithing_template", "minecraft:snout_armor_trim_smithing_template", "minecraft:rib_armor_trim_smithing_template",
    "minecraft:spire_armor_trim_smithing_template", "minecraft:wayfinder_armor_trim_smithing_template", "minecraft:shaper_armor_trim_smithing_template", "minecraft:silence_armor_trim_smithing_template",
    "minecraft:raiser_armor_trim_smithing_template", "minecraft:host_armor_trim_smithing_template", "minecraft:flow_armor_trim_smithing_template", "minecraft:bolt_armor_trim_smithing_template",
    "minecraft:angler_pottery_sherd", "minecraft:archer_pottery_sherd", "minecraft:arms_up_pottery_sherd", "minecraft:blade_pottery_sherd",
    "minecraft:brewer_pottery_sherd", "minecraft:burn_pottery_sherd", "minecraft:danger_pottery_sherd", "minecraft:explorer_pottery_sherd",
    "minecraft:flow_pottery_sherd", "minecraft:friend_pottery_sherd", "minecraft:guster_pottery_sherd", "minecraft:heart_pottery_sherd",
    "minecraft:heartbreak_pottery_sherd", "minecraft:howl_pottery_sherd", "minecraft:miner_pottery_sherd", "minecraft:mourner_pottery_sherd",
    "minecraft:plenty_pottery_sherd", "minecraft:prize_pottery_sherd", "minecraft:scrape_pottery_sherd", "minecraft:sheaf_pottery_sherd",
    "minecraft:shelter_pottery_sherd", "minecraft:skull_pottery_sherd", "minecraft:snort_pottery_sherd", "minecraft:copper_grate",
    "minecraft:exposed_copper_grate", "minecraft:weathered_copper_grate", "minecraft:oxidized_copper_grate", "minecraft:waxed_copper_grate",
    "minecraft:waxed_exposed_copper_grate", "minecraft:waxed_weathered_copper_grate", "minecraft:waxed_oxidized_copper_grate", "minecraft:copper_bulb",
    "minecraft:exposed_copper_bulb", "minecraft:weathered_copper_bulb", "minecraft:oxidized_copper_bulb", "minecraft:waxed_copper_bulb",
    "minecraft:waxed_exposed_copper_bulb", "minecraft:waxed_weathered_copper_bulb", "minecraft:waxed_oxidized_copper_bulb", "minecraft:trial_spawner",
    "minecraft:trial_key", "minecraft:ominous_trial_key", "minecraft:vault", "minecraft:ominous_bottle",
    "minecraft:breeze_rod",
];

const ITEM_NAME_TO_777: &[(&str, i32)] = &[
    ("abandoned_camp_map", 1253), ("acacia_boat", 983), ("acacia_button", 862),
    ("acacia_chest_boat", 984), ("acacia_door", 893), ("acacia_fence", 421),
    ("acacia_fence_gate", 936), ("acacia_hanging_sign", 1119), ("acacia_leaves", 219),
    ("acacia_log", 167), ("acacia_planks", 67), ("acacia_pressure_plate", 879),
    ("acacia_sapling", 81), ("acacia_shelf", 377), ("acacia_sign", 1106),
    ("acacia_slab", 345), ("acacia_stairs", 519), ("acacia_trapdoor", 915),
    ("acacia_wood", 207), ("activator_rail", 948), ("air", 0),
    ("allay_spawn_egg", 1313), ("allium", 304), ("amethyst_block", 117),
    ("amethyst_cluster", 1570), ("amethyst_shard", 1016), ("ancient_debris", 111),
    ("andesite", 6), ("andesite_slab", 815), ("andesite_stairs", 798),
    ("andesite_wall", 541), ("angler_pottery_sherd", 1598), ("anvil", 553),
    ("apple", 1007), ("archer_pottery_sherd", 1599), ("armadillo_scute", 1003),
    ("armadillo_spawn_egg", 1291), ("armor_stand", 1405), ("arms_up_pottery_sherd", 1600),
    ("arrow", 1009), ("axolotl_bucket", 1139), ("axolotl_spawn_egg", 1301),
    ("azalea", 242), ("azalea_leaves", 227), ("azure_bluet", 305),
    ("baked_potato", 1380), ("bamboo", 340), ("bamboo_block", 177),
    ("bamboo_button", 868), ("bamboo_chest_raft", 996), ("bamboo_door", 899),
    ("bamboo_fence", 427), ("bamboo_fence_gate", 942), ("bamboo_hanging_sign", 1125),
    ("bamboo_mosaic", 76), ("bamboo_mosaic_slab", 352), ("bamboo_mosaic_stairs", 526),
    ("bamboo_planks", 73), ("bamboo_pressure_plate", 885), ("bamboo_raft", 995),
    ("bamboo_shelf", 378), ("bamboo_sign", 1112), ("bamboo_slab", 351),
    ("bamboo_stairs", 525), ("bamboo_trapdoor", 921), ("barrel", 1506),
    ("barrier", 577), ("basalt", 436), ("bat_spawn_egg", 1292),
    ("beacon", 530), ("bedrock", 87), ("bee_nest", 1531),
    ("bee_spawn_egg", 1293), ("beef", 1260), ("beehive", 1532),
    ("beetroot", 1438), ("beetroot_seeds", 1439), ("beetroot_soup", 1440),
    ("bell", 1514), ("big_dripleaf", 338), ("birch_boat", 979),
    ("birch_button", 860), ("birch_chest_boat", 980), ("birch_door", 891),
    ("birch_fence", 419), ("birch_fence_gate", 934), ("birch_hanging_sign", 1117),
    ("birch_leaves", 217), ("birch_log", 165), ("birch_planks", 65),
    ("birch_pressure_plate", 877), ("birch_sapling", 79), ("birch_shelf", 379),
    ("birch_sign", 1104), ("birch_slab", 343), ("birch_stairs", 517),
    ("birch_trapdoor", 913), ("birch_wood", 205), ("black_banner", 1432),
    ("black_bed", 1234), ("black_bundle", 1169), ("black_candle", 1566),
    ("black_carpet", 595), ("black_concrete", 704), ("black_concrete_powder", 752),
    ("black_concrete_slab", 736), ("black_concrete_stairs", 720), ("black_cushion", 1185),
    ("black_dye", 1214), ("black_glazed_terracotta", 688), ("black_harness", 965),
    ("black_shulker_box", 672), ("black_stained_glass", 620), ("black_stained_glass_pane", 636),
    ("black_terracotta", 576), ("black_wool", 265), ("black_wool_slab", 297),
    ("black_wool_stairs", 281), ("blackstone", 1537), ("blackstone_slab", 1538),
    ("blackstone_stairs", 1539), ("blackstone_wall", 546), ("blade_pottery_sherd", 1601),
    ("blast_furnace", 1508), ("blaze_powder", 1274), ("blaze_rod", 1266),
    ("blaze_spawn_egg", 1354), ("blue_banner", 1428), ("blue_bed", 1230),
    ("blue_bundle", 1165), ("blue_candle", 1562), ("blue_carpet", 591),
    ("blue_concrete", 700), ("blue_concrete_powder", 748), ("blue_concrete_slab", 732),
    ("blue_concrete_stairs", 716), ("blue_cushion", 1181), ("blue_dye", 1210),
    ("blue_egg", 1149), ("blue_glazed_terracotta", 684), ("blue_harness", 961),
    ("blue_ice", 786), ("blue_orchid", 303), ("blue_shulker_box", 668),
    ("blue_stained_glass", 616), ("blue_stained_glass_pane", 632), ("blue_terracotta", 572),
    ("blue_wool", 261), ("blue_wool_slab", 293), ("blue_wool_stairs", 277),
    ("bogged_spawn_egg", 1323), ("bolt_armor_trim_smithing_template", 1597), ("bone", 1216),
    ("bone_block", 654), ("bone_meal", 1215), ("book", 1146),
    ("bookshelf", 390), ("bordure_indented_banner_pattern", 1503), ("bow", 1008),
    ("bowl", 1006), ("brain_coral", 767), ("brain_coral_block", 762),
    ("brain_coral_fan", 777), ("bread", 1067), ("breeze_rod", 1373),
    ("breeze_spawn_egg", 1339), ("brewer_pottery_sherd", 1602), ("brewing_stand", 1276),
    ("brick", 1142), ("brick_slab", 361), ("brick_stairs", 493),
    ("brick_wall", 533), ("bricks", 376), ("brown_banner", 1429),
    ("brown_bed", 1231), ("brown_bundle", 1166), ("brown_candle", 1563),
    ("brown_carpet", 592), ("brown_concrete", 701), ("brown_concrete_powder", 749),
    ("brown_concrete_slab", 733), ("brown_concrete_stairs", 717), ("brown_cushion", 1182),
    ("brown_dye", 1211), ("brown_egg", 1150), ("brown_glazed_terracotta", 685),
    ("brown_harness", 962), ("brown_mushroom", 317), ("brown_mushroom_block", 461),
    ("brown_shulker_box", 669), ("brown_stained_glass", 617), ("brown_stained_glass_pane", 633),
    ("brown_terracotta", 573), ("brown_wool", 262), ("brown_wool_slab", 294),
    ("brown_wool_stairs", 278), ("brush", 1578), ("bubble_coral", 768),
    ("bubble_coral_block", 763), ("bubble_coral_fan", 778), ("bucket", 1128),
    ("budding_amethyst", 118), ("bundle", 1153), ("buried_ancient_city_map", 1250),
    ("buried_mineshaft_map", 1251), ("buried_treasure_map", 1249), ("buried_trial_chambers_map", 1241),
    ("burn_pottery_sherd", 1603), ("bush", 240), ("cactus", 413),
    ("cactus_flower", 414), ("cake", 1218), ("calcite", 11),
    ("calibrated_sculk_sensor", 850), ("camel_husk_spawn_egg", 1324), ("camel_spawn_egg", 1284),
    ("campfire", 1527), ("candle", 1550), ("carrot", 1378),
    ("carrot_on_a_stick", 971), ("cartography_table", 1509), ("carved_pumpkin", 431),
    ("cat_spawn_egg", 1288), ("cauldron", 1277), ("cave_spider_spawn_egg", 1337),
    ("chain_command_block", 649), ("chainmail_boots", 1079), ("chainmail_chestplate", 1077),
    ("chainmail_helmet", 1076), ("chainmail_leggings", 1078), ("charcoal", 1011),
    ("cherry_boat", 985), ("cherry_button", 863), ("cherry_chest_boat", 986),
    ("cherry_door", 894), ("cherry_fence", 422), ("cherry_fence_gate", 937),
    ("cherry_hanging_sign", 1120), ("cherry_leaves", 220), ("cherry_log", 168),
    ("cherry_planks", 68), ("cherry_pressure_plate", 880), ("cherry_sapling", 82),
    ("cherry_shelf", 380), ("cherry_sign", 1107), ("cherry_slab", 346),
    ("cherry_stairs", 520), ("cherry_trapdoor", 916), ("cherry_wood", 208),
    ("chest", 404), ("chest_minecart", 967), ("chicken", 1262),
    ("chicken_spawn_egg", 1280), ("chipped_anvil", 554), ("chiseled_bookshelf", 391),
    ("chiseled_cinnabar", 52), ("chiseled_copper", 131), ("chiseled_deepslate", 459),
    ("chiseled_nether_bricks", 500), ("chiseled_polished_blackstone", 1544), ("chiseled_quartz_block", 556),
    ("chiseled_red_sandstone", 645), ("chiseled_resin_bricks", 492), ("chiseled_sandstone", 235),
    ("chiseled_stone_bricks", 452), ("chiseled_sulfur", 39), ("chiseled_tuff", 16),
    ("chiseled_tuff_bricks", 25), ("chorus_flower", 398), ("chorus_fruit", 1434),
    ("chorus_plant", 397), ("cinnabar", 40), ("cinnabar_brick_slab", 49),
    ("cinnabar_brick_stairs", 50), ("cinnabar_brick_wall", 51), ("cinnabar_bricks", 48),
    ("cinnabar_slab", 41), ("cinnabar_stairs", 42), ("cinnabar_wall", 43),
    ("clay", 415), ("clay_ball", 1143), ("clock", 1187),
    ("closed_eyeblossom", 301), ("coal", 1010), ("coal_block", 112),
    ("coal_ore", 93), ("coarse_dirt", 56), ("coast_armor_trim_smithing_template", 1582),
    ("cobbled_deepslate", 9), ("cobbled_deepslate_slab", 819), ("cobbled_deepslate_stairs", 802),
    ("cobbled_deepslate_wall", 549), ("cobblestone", 62), ("cobblestone_slab", 360),
    ("cobblestone_stairs", 409), ("cobblestone_wall", 531), ("cobweb", 237),
    ("cocoa_beans", 1198), ("cod", 1190), ("cod_bucket", 1137),
    ("cod_spawn_egg", 1302), ("command_block", 529), ("command_block_minecart", 1414),
    ("comparator", 828), ("compass", 1151), ("composter", 1505),
    ("conduit", 787), ("cooked_beef", 1261), ("cooked_chicken", 1263),
    ("cooked_cod", 1194), ("cooked_mutton", 1416), ("cooked_porkchop", 1098),
    ("cooked_rabbit", 1401), ("cooked_salmon", 1195), ("cookie", 1236),
    ("copper_axe", 1033), ("copper_bars", 465), ("copper_block", 120),
    ("copper_boots", 1075), ("copper_bulb", 1629), ("copper_chain", 474),
    ("copper_chest", 1637), ("copper_chestplate", 1073), ("copper_door", 902),
    ("copper_golem_spawn_egg", 1317), ("copper_golem_statue", 1645), ("copper_grate", 1621),
    ("copper_helmet", 1072), ("copper_hoe", 1034), ("copper_horse_armor", 1406),
    ("copper_ingot", 1020), ("copper_lantern", 1517), ("copper_leggings", 1074),
    ("copper_nautilus_armor", 1489), ("copper_nugget", 1457), ("copper_ore", 97),
    ("copper_pickaxe", 1032), ("copper_shovel", 1031), ("copper_spear", 1449),
    ("copper_sword", 1030), ("copper_torch", 440), ("copper_trapdoor", 924),
    ("cornflower", 311), ("cow_spawn_egg", 1281), ("cracked_deepslate_bricks", 456),
    ("cracked_deepslate_tiles", 458), ("cracked_nether_bricks", 499), ("cracked_polished_blackstone_bricks", 1548),
    ("cracked_stone_bricks", 451), ("crafter", 1237), ("crafting_table", 405),
    ("creaking_heart", 403), ("creaking_spawn_egg", 1340), ("creeper_banner_pattern", 1495),
    ("creeper_head", 1388), ("creeper_spawn_egg", 1341), ("crimson_button", 869),
    ("crimson_door", 900), ("crimson_fence", 428), ("crimson_fence_gate", 943),
    ("crimson_fungus", 320), ("crimson_hanging_sign", 1126), ("crimson_hyphae", 213),
    ("crimson_nylium", 60), ("crimson_planks", 74), ("crimson_pressure_plate", 886),
    ("crimson_roots", 322), ("crimson_shelf", 381), ("crimson_sign", 1113),
    ("crimson_slab", 353), ("crimson_stairs", 527), ("crimson_stem", 175),
    ("crimson_trapdoor", 922), ("crossbow", 1491), ("crying_obsidian", 1536),
    ("cut_copper", 139), ("cut_copper_slab", 155), ("cut_copper_stairs", 147),
    ("cut_red_sandstone", 646), ("cut_red_sandstone_slab", 367), ("cut_sandstone", 236),
    ("cut_sandstone_slab", 358), ("cyan_banner", 1426), ("cyan_bed", 1228),
    ("cyan_bundle", 1163), ("cyan_candle", 1560), ("cyan_carpet", 589),
    ("cyan_concrete", 698), ("cyan_concrete_powder", 746), ("cyan_concrete_slab", 730),
    ("cyan_concrete_stairs", 714), ("cyan_cushion", 1179), ("cyan_dye", 1208),
    ("cyan_glazed_terracotta", 682), ("cyan_harness", 959), ("cyan_shulker_box", 666),
    ("cyan_stained_glass", 614), ("cyan_stained_glass_pane", 630), ("cyan_terracotta", 570),
    ("cyan_wool", 259), ("cyan_wool_slab", 291), ("cyan_wool_stairs", 275),
    ("damaged_anvil", 555), ("dandelion", 298), ("danger_pottery_sherd", 1604),
    ("dark_oak_boat", 987), ("dark_oak_button", 864), ("dark_oak_chest_boat", 988),
    ("dark_oak_door", 895), ("dark_oak_fence", 423), ("dark_oak_fence_gate", 938),
    ("dark_oak_hanging_sign", 1121), ("dark_oak_leaves", 221), ("dark_oak_log", 170),
    ("dark_oak_planks", 69), ("dark_oak_pressure_plate", 881), ("dark_oak_sapling", 83),
    ("dark_oak_shelf", 382), ("dark_oak_sign", 1108), ("dark_oak_slab", 347),
    ("dark_oak_stairs", 521), ("dark_oak_trapdoor", 917), ("dark_oak_wood", 210),
    ("dark_prismarine", 639), ("dark_prismarine_slab", 371), ("dark_prismarine_stairs", 642),
    ("daylight_detector", 848), ("dead_brain_coral", 771), ("dead_brain_coral_block", 757),
    ("dead_brain_coral_fan", 782), ("dead_bubble_coral", 772), ("dead_bubble_coral_block", 758),
    ("dead_bubble_coral_fan", 783), ("dead_bush", 244), ("dead_fire_coral", 773),
    ("dead_fire_coral_block", 759), ("dead_fire_coral_fan", 784), ("dead_horn_coral", 774),
    ("dead_horn_coral_block", 760), ("dead_horn_coral_fan", 785), ("dead_tube_coral", 775),
    ("dead_tube_coral_block", 756), ("dead_tube_coral_fan", 781), ("debug_stick", 1459),
    ("decorated_pot", 392), ("deepslate", 8), ("deepslate_brick_slab", 821),
    ("deepslate_brick_stairs", 804), ("deepslate_brick_wall", 551), ("deepslate_bricks", 455),
    ("deepslate_coal_ore", 94), ("deepslate_copper_ore", 98), ("deepslate_diamond_ore", 108),
    ("deepslate_emerald_ore", 104), ("deepslate_gold_ore", 100), ("deepslate_iron_ore", 96),
    ("deepslate_lapis_ore", 106), ("deepslate_redstone_ore", 102), ("deepslate_tile_slab", 822),
    ("deepslate_tile_stairs", 805), ("deepslate_tile_wall", 552), ("deepslate_tiles", 457),
    ("desert_pyramid_map", 1252), ("desert_village_map", 1244), ("detector_rail", 946),
    ("diamond", 1012), ("diamond_axe", 1053), ("diamond_block", 129),
    ("diamond_boots", 1087), ("diamond_chestplate", 1085), ("diamond_helmet", 1084),
    ("diamond_hoe", 1054), ("diamond_horse_armor", 1409), ("diamond_leggings", 1086),
    ("diamond_nautilus_armor", 1487), ("diamond_ore", 107), ("diamond_pickaxe", 1052),
    ("diamond_shovel", 1051), ("diamond_spear", 1452), ("diamond_sword", 1050),
    ("diorite", 4), ("diorite_slab", 818), ("diorite_stairs", 801),
    ("diorite_wall", 545), ("dirt", 55), ("dirt_path", 598),
    ("disc_fragment_5", 1482), ("dispenser", 835), ("dolphin_spawn_egg", 1303),
    ("donkey_spawn_egg", 1285), ("dragon_breath", 1441), ("dragon_egg", 511),
    ("dragon_head", 1389), ("dried_ghast", 755), ("dried_kelp", 1257),
    ("dried_kelp_block", 1144), ("dripstone_block", 53), ("dropper", 836),
    ("drowned_spawn_egg", 1325), ("dune_armor_trim_smithing_template", 1581), ("echo_shard", 1577),
    ("egg", 1148), ("elder_guardian_spawn_egg", 1342), ("elytra", 974),
    ("emerald", 1013), ("emerald_block", 514), ("emerald_ore", 103),
    ("enchanted_book", 1395), ("enchanted_golden_apple", 1101), ("enchanting_table", 507),
    ("end_crystal", 1433), ("end_portal_frame", 508), ("end_rod", 396),
    ("end_stone", 509), ("end_stone_brick_slab", 811), ("end_stone_brick_stairs", 793),
    ("end_stone_brick_wall", 544), ("end_stone_bricks", 510), ("ender_chest", 513),
    ("ender_dragon_spawn_egg", 1364), ("ender_eye", 1278), ("ender_pearl", 1265),
    ("enderman_spawn_egg", 1365), ("endermite_spawn_egg", 1366), ("evoker_spawn_egg", 1349),
    ("experience_bottle", 1368), ("explorer_pottery_sherd", 1605), ("exposed_chiseled_copper", 132),
    ("exposed_copper", 121), ("exposed_copper_bars", 466), ("exposed_copper_bulb", 1630),
    ("exposed_copper_chain", 475), ("exposed_copper_chest", 1638), ("exposed_copper_door", 903),
    ("exposed_copper_golem_statue", 1646), ("exposed_copper_grate", 1622), ("exposed_copper_lantern", 1518),
    ("exposed_copper_trapdoor", 925), ("exposed_cut_copper", 140), ("exposed_cut_copper_slab", 156),
    ("exposed_cut_copper_stairs", 148), ("exposed_lightning_rod", 841), ("eye_armor_trim_smithing_template", 1585),
    ("farmland", 406), ("feather", 1063), ("fermented_spider_eye", 1273),
    ("fern", 239), ("field_masoned_banner_pattern", 1502), ("filled_map", 1238),
    ("fire_charge", 1369), ("fire_coral", 769), ("fire_coral_block", 764),
    ("fire_coral_fan", 779), ("firefly_bush", 245), ("firework_rocket", 1393),
    ("firework_star", 1394), ("fishing_rod", 1186), ("fletching_table", 1510),
    ("flint", 1096), ("flint_and_steel", 1005), ("flow_armor_trim_smithing_template", 1596),
    ("flow_banner_pattern", 1500), ("flow_pottery_sherd", 1606), ("flower_banner_pattern", 1494),
    ("flower_pot", 1377), ("flowering_azalea", 243), ("flowering_azalea_leaves", 228),
    ("fox_spawn_egg", 1294), ("friend_pottery_sherd", 1607), ("frog_spawn_egg", 1304),
    ("frogspawn", 1576), ("furnace", 407), ("furnace_minecart", 968),
    ("ghast_spawn_egg", 1355), ("ghast_tear", 1267), ("gilded_blackstone", 1540),
    ("glass", 231), ("glass_bottle", 1270), ("glass_pane", 482),
    ("glistering_melon_slice", 1279), ("globe_banner_pattern", 1498), ("glow_berries", 1526),
    ("glow_ink_sac", 1197), ("glow_item_frame", 1376), ("glow_lichen", 485),
    ("glow_squid_spawn_egg", 1305), ("glowstone", 441), ("glowstone_dust", 1189),
    ("goat_horn", 1504), ("goat_spawn_egg", 1295), ("gold_block", 128),
    ("gold_ingot", 1022), ("gold_nugget", 1268), ("gold_ore", 99),
    ("golden_apple", 1100), ("golden_axe", 1043), ("golden_boots", 1091),
    ("golden_carrot", 1383), ("golden_chestplate", 1089), ("golden_dandelion", 299),
    ("golden_helmet", 1088), ("golden_hoe", 1044), ("golden_horse_armor", 1408),
    ("golden_leggings", 1090), ("golden_nautilus_armor", 1486), ("golden_pickaxe", 1042),
    ("golden_shovel", 1041), ("golden_spear", 1451), ("golden_sword", 1040),
    ("granite", 2), ("granite_slab", 814), ("granite_stairs", 797),
    ("granite_wall", 537), ("grass_block", 54), ("gravel", 92),
    ("gray_banner", 1424), ("gray_bed", 1226), ("gray_bundle", 1161),
    ("gray_candle", 1558), ("gray_carpet", 587), ("gray_concrete", 696),
    ("gray_concrete_powder", 744), ("gray_concrete_slab", 728), ("gray_concrete_stairs", 712),
    ("gray_cushion", 1177), ("gray_dye", 1206), ("gray_glazed_terracotta", 680),
    ("gray_harness", 957), ("gray_shulker_box", 664), ("gray_stained_glass", 612),
    ("gray_stained_glass_pane", 628), ("gray_terracotta", 568), ("gray_wool", 257),
    ("gray_wool_slab", 289), ("gray_wool_stairs", 273), ("green_banner", 1430),
    ("green_bed", 1232), ("green_bundle", 1167), ("green_candle", 1564),
    ("green_carpet", 593), ("green_concrete", 702), ("green_concrete_powder", 750),
    ("green_concrete_slab", 734), ("green_concrete_stairs", 718), ("green_cushion", 1183),
    ("green_dye", 1212), ("green_glazed_terracotta", 686), ("green_harness", 963),
    ("green_shulker_box", 670), ("green_stained_glass", 618), ("green_stained_glass_pane", 634),
    ("green_terracotta", 574), ("green_wool", 263), ("green_wool_slab", 295),
    ("green_wool_stairs", 279), ("grindstone", 1511), ("guardian_spawn_egg", 1343),
    ("gunpowder", 1064), ("guster_banner_pattern", 1501), ("guster_pottery_sherd", 1608),
    ("hanging_roots", 337), ("happy_ghast_spawn_egg", 1356), ("hay_block", 579),
    ("heart_of_the_sea", 1490), ("heart_pottery_sherd", 1609), ("heartbreak_pottery_sherd", 1610),
    ("heavy_core", 116), ("heavy_weighted_pressure_plate", 874), ("hoglin_spawn_egg", 1357),
    ("honey_block", 832), ("honey_bottle", 1533), ("honeycomb", 1530),
    ("honeycomb_block", 1534), ("hopper", 834), ("hopper_minecart", 970),
    ("horn_coral", 770), ("horn_coral_block", 765), ("horn_coral_fan", 780),
    ("horse_spawn_egg", 1286), ("host_armor_trim_smithing_template", 1595), ("howl_pottery_sherd", 1611),
    ("husk_spawn_egg", 1326), ("ice", 411), ("infested_chiseled_stone_bricks", 447),
    ("infested_cobblestone", 443), ("infested_cracked_stone_bricks", 446), ("infested_deepslate", 448),
    ("infested_mossy_stone_bricks", 445), ("infested_stone", 442), ("infested_stone_bricks", 444),
    ("ink_sac", 1196), ("iron_axe", 1048), ("iron_bars", 464),
    ("iron_block", 119), ("iron_boots", 1083), ("iron_chain", 473),
    ("iron_chestplate", 1081), ("iron_door", 888), ("iron_golem_spawn_egg", 1318),
    ("iron_helmet", 1080), ("iron_hoe", 1049), ("iron_horse_armor", 1407),
    ("iron_ingot", 1018), ("iron_leggings", 1082), ("iron_nautilus_armor", 1485),
    ("iron_nugget", 1456), ("iron_ore", 95), ("iron_pickaxe", 1047),
    ("iron_shovel", 1046), ("iron_spear", 1450), ("iron_sword", 1045),
    ("iron_trapdoor", 910), ("item_frame", 1375), ("jack_o_lantern", 432),
    ("jigsaw", 998), ("jukebox", 416), ("jungle_boat", 981),
    ("jungle_button", 861), ("jungle_chest_boat", 982), ("jungle_door", 892),
    ("jungle_fence", 420), ("jungle_fence_gate", 935), ("jungle_hanging_sign", 1118),
    ("jungle_leaves", 218), ("jungle_log", 166), ("jungle_planks", 66),
    ("jungle_pressure_plate", 878), ("jungle_pyramid_map", 1242), ("jungle_sapling", 80),
    ("jungle_shelf", 383), ("jungle_sign", 1105), ("jungle_slab", 344),
    ("jungle_stairs", 518), ("jungle_trapdoor", 914), ("jungle_wood", 206),
    ("kelp", 328), ("knowledge_book", 1458), ("ladder", 408),
    ("lantern", 1515), ("lapis_block", 233), ("lapis_lazuli", 1014),
    ("lapis_ore", 105), ("large_amethyst_bud", 1569), ("large_fern", 604),
    ("lava_bucket", 1130), ("lead", 1412), ("leaf_litter", 331),
    ("leather", 1133), ("leather_boots", 1071), ("leather_chestplate", 1069),
    ("leather_helmet", 1068), ("leather_horse_armor", 1411), ("leather_leggings", 1070),
    ("lectern", 837), ("lever", 839), ("light", 578),
    ("light_blue_banner", 1420), ("light_blue_bed", 1222), ("light_blue_bundle", 1157),
    ("light_blue_candle", 1554), ("light_blue_carpet", 583), ("light_blue_concrete", 692),
    ("light_blue_concrete_powder", 740), ("light_blue_concrete_slab", 724), ("light_blue_concrete_stairs", 708),
    ("light_blue_cushion", 1173), ("light_blue_dye", 1202), ("light_blue_glazed_terracotta", 676),
    ("light_blue_harness", 953), ("light_blue_shulker_box", 660), ("light_blue_stained_glass", 608),
    ("light_blue_stained_glass_pane", 624), ("light_blue_terracotta", 564), ("light_blue_wool", 253),
    ("light_blue_wool_slab", 285), ("light_blue_wool_stairs", 269), ("light_gray_banner", 1425),
    ("light_gray_bed", 1227), ("light_gray_bundle", 1162), ("light_gray_candle", 1559),
    ("light_gray_carpet", 588), ("light_gray_concrete", 697), ("light_gray_concrete_powder", 745),
    ("light_gray_concrete_slab", 729), ("light_gray_concrete_stairs", 713), ("light_gray_cushion", 1178),
    ("light_gray_dye", 1207), ("light_gray_glazed_terracotta", 681), ("light_gray_harness", 958),
    ("light_gray_shulker_box", 665), ("light_gray_stained_glass", 613), ("light_gray_stained_glass_pane", 629),
    ("light_gray_terracotta", 569), ("light_gray_wool", 258), ("light_gray_wool_slab", 290),
    ("light_gray_wool_stairs", 274), ("light_weighted_pressure_plate", 873), ("lightning_rod", 840),
    ("lilac", 600), ("lily_of_the_valley", 312), ("lily_pad", 497),
    ("lime_banner", 1422), ("lime_bed", 1224), ("lime_bundle", 1159),
    ("lime_candle", 1556), ("lime_carpet", 585), ("lime_concrete", 694),
    ("lime_concrete_powder", 742), ("lime_concrete_slab", 726), ("lime_concrete_stairs", 710),
    ("lime_cushion", 1175), ("lime_dye", 1204), ("lime_glazed_terracotta", 678),
    ("lime_harness", 955), ("lime_shulker_box", 662), ("lime_stained_glass", 610),
    ("lime_stained_glass_pane", 626), ("lime_terracotta", 566), ("lime_wool", 255),
    ("lime_wool_slab", 287), ("lime_wool_stairs", 271), ("lingering_potion", 1445),
    ("llama_spawn_egg", 1296), ("lodestone", 1535), ("loom", 1493),
    ("mace", 1374), ("magenta_banner", 1419), ("magenta_bed", 1221),
    ("magenta_bundle", 1156), ("magenta_candle", 1553), ("magenta_carpet", 582),
    ("magenta_concrete", 691), ("magenta_concrete_powder", 739), ("magenta_concrete_slab", 723),
    ("magenta_concrete_stairs", 707), ("magenta_cushion", 1172), ("magenta_dye", 1201),
    ("magenta_glazed_terracotta", 675), ("magenta_harness", 952), ("magenta_shulker_box", 659),
    ("magenta_stained_glass", 607), ("magenta_stained_glass_pane", 623), ("magenta_terracotta", 563),
    ("magenta_wool", 252), ("magenta_wool_slab", 284), ("magenta_wool_stairs", 268),
    ("magma_block", 650), ("magma_cream", 1275), ("magma_cube_spawn_egg", 1358),
    ("mangrove_boat", 991), ("mangrove_button", 866), ("mangrove_chest_boat", 992),
    ("mangrove_door", 897), ("mangrove_fence", 425), ("mangrove_fence_gate", 940),
    ("mangrove_hanging_sign", 1123), ("mangrove_leaves", 223), ("mangrove_log", 171),
    ("mangrove_planks", 71), ("mangrove_pressure_plate", 883), ("mangrove_propagule", 85),
    ("mangrove_roots", 173), ("mangrove_shelf", 384), ("mangrove_sign", 1110),
    ("mangrove_slab", 349), ("mangrove_stairs", 523), ("mangrove_trapdoor", 919),
    ("mangrove_wood", 211), ("map", 1382), ("medium_amethyst_bud", 1568),
    ("melon", 483), ("melon_seeds", 1259), ("melon_slice", 1256),
    ("milk_bucket", 1134), ("minecart", 966), ("miner_pottery_sherd", 1612),
    ("mojang_banner_pattern", 1497), ("mooshroom_spawn_egg", 1314), ("moss_block", 333),
    ("moss_carpet", 332), ("mossy_cobblestone", 393), ("mossy_cobblestone_slab", 810),
    ("mossy_cobblestone_stairs", 792), ("mossy_cobblestone_wall", 532), ("mossy_stone_brick_slab", 808),
    ("mossy_stone_brick_stairs", 790), ("mossy_stone_brick_wall", 536), ("mossy_stone_bricks", 450),
    ("mourner_pottery_sherd", 1613), ("mud", 59), ("mud_brick_slab", 363),
    ("mud_brick_stairs", 495), ("mud_brick_wall", 539), ("mud_bricks", 454),
    ("muddy_mangrove_roots", 174), ("mule_spawn_egg", 1287), ("mushroom_stem", 463),
    ("mushroom_stew", 1061), ("music_disc_11", 1474), ("music_disc_13", 1460),
    ("music_disc_5", 1478), ("music_disc_blocks", 1462), ("music_disc_bounce", 1463),
    ("music_disc_cat", 1461), ("music_disc_chirp", 1464), ("music_disc_creator", 1465),
    ("music_disc_creator_music_box", 1466), ("music_disc_far", 1467), ("music_disc_lava_chicken", 1468),
    ("music_disc_mall", 1469), ("music_disc_mellohi", 1470), ("music_disc_otherside", 1476),
    ("music_disc_pigstep", 1479), ("music_disc_precipice", 1480), ("music_disc_relic", 1477),
    ("music_disc_stal", 1471), ("music_disc_strad", 1472), ("music_disc_tears", 1481),
    ("music_disc_wait", 1475), ("music_disc_ward", 1473), ("mutton", 1415),
    ("mycelium", 496), ("name_tag", 1413), ("nautilus_shell", 1484),
    ("nautilus_spawn_egg", 1306), ("nether_brick", 1396), ("nether_brick_fence", 501),
    ("nether_brick_slab", 364), ("nether_brick_stairs", 502), ("nether_brick_wall", 540),
    ("nether_bricks", 498), ("nether_gold_ore", 109), ("nether_quartz_ore", 110),
    ("nether_sprouts", 324), ("nether_star", 1391), ("nether_wart", 1269),
    ("nether_wart_block", 651), ("netherite_axe", 1058), ("netherite_block", 130),
    ("netherite_boots", 1095), ("netherite_chestplate", 1093), ("netherite_helmet", 1092),
    ("netherite_hoe", 1059), ("netherite_horse_armor", 1410), ("netherite_ingot", 1023),
    ("netherite_leggings", 1094), ("netherite_nautilus_armor", 1488), ("netherite_pickaxe", 1057),
    ("netherite_scrap", 1024), ("netherite_shovel", 1056), ("netherite_spear", 1453),
    ("netherite_sword", 1055), ("netherite_upgrade_smithing_template", 1579), ("netherrack", 433),
    ("note_block", 855), ("oak_boat", 975), ("oak_button", 858),
    ("oak_chest_boat", 976), ("oak_door", 889), ("oak_fence", 417),
    ("oak_fence_gate", 932), ("oak_hanging_sign", 1115), ("oak_leaves", 215),
    ("oak_log", 163), ("oak_planks", 63), ("oak_pressure_plate", 875),
    ("oak_sapling", 77), ("oak_shelf", 386), ("oak_sign", 1102),
    ("oak_slab", 341), ("oak_stairs", 515), ("oak_trapdoor", 911),
    ("oak_wood", 203), ("observer", 833), ("obsidian", 394),
    ("ocean_monument_map", 1239), ("ocelot_spawn_egg", 1297), ("ochre_froglight", 1573),
    ("ominous_bottle", 1657), ("ominous_trial_key", 1655), ("open_eyeblossom", 300),
    ("orange_banner", 1418), ("orange_bed", 1220), ("orange_bundle", 1155),
    ("orange_candle", 1552), ("orange_carpet", 581), ("orange_concrete", 690),
    ("orange_concrete_powder", 738), ("orange_concrete_slab", 722), ("orange_concrete_stairs", 706),
    ("orange_cushion", 1171), ("orange_dye", 1200), ("orange_glazed_terracotta", 674),
    ("orange_harness", 951), ("orange_poplar_leaves", 225), ("orange_shulker_box", 658),
    ("orange_stained_glass", 606), ("orange_stained_glass_pane", 622), ("orange_terracotta", 562),
    ("orange_tulip", 307), ("orange_wool", 251), ("orange_wool_slab", 283),
    ("orange_wool_stairs", 267), ("oxeye_daisy", 310), ("oxidized_chiseled_copper", 134),
    ("oxidized_copper", 123), ("oxidized_copper_bars", 468), ("oxidized_copper_bulb", 1632),
    ("oxidized_copper_chain", 477), ("oxidized_copper_chest", 1640), ("oxidized_copper_door", 905),
    ("oxidized_copper_golem_statue", 1648), ("oxidized_copper_grate", 1624), ("oxidized_copper_lantern", 1520),
    ("oxidized_copper_trapdoor", 927), ("oxidized_cut_copper", 142), ("oxidized_cut_copper_slab", 158),
    ("oxidized_cut_copper_stairs", 150), ("oxidized_lightning_rod", 843), ("packed_ice", 597),
    ("packed_mud", 453), ("painting", 1099), ("pale_hanging_moss", 335),
    ("pale_moss_block", 336), ("pale_moss_carpet", 334), ("pale_oak_boat", 989),
    ("pale_oak_button", 865), ("pale_oak_chest_boat", 990), ("pale_oak_door", 896),
    ("pale_oak_fence", 424), ("pale_oak_fence_gate", 939), ("pale_oak_hanging_sign", 1122),
    ("pale_oak_leaves", 222), ("pale_oak_log", 169), ("pale_oak_planks", 70),
    ("pale_oak_pressure_plate", 882), ("pale_oak_sapling", 84), ("pale_oak_shelf", 387),
    ("pale_oak_sign", 1109), ("pale_oak_slab", 348), ("pale_oak_stairs", 522),
    ("pale_oak_trapdoor", 918), ("pale_oak_wood", 209), ("panda_spawn_egg", 1298),
    ("paper", 1145), ("parched_spawn_egg", 1327), ("parrot_spawn_egg", 1289),
    ("pearlescent_froglight", 1575), ("peony", 602), ("petrified_oak_slab", 359),
    ("phantom_membrane", 973), ("phantom_spawn_egg", 1344), ("pig_spawn_egg", 1282),
    ("piglin_banner_pattern", 1499), ("piglin_brute_spawn_egg", 1360), ("piglin_head", 1390),
    ("piglin_spawn_egg", 1359), ("pillager_spawn_egg", 1350), ("pink_banner", 1423),
    ("pink_bed", 1225), ("pink_bundle", 1160), ("pink_candle", 1557),
    ("pink_carpet", 586), ("pink_concrete", 695), ("pink_concrete_powder", 743),
    ("pink_concrete_slab", 727), ("pink_concrete_stairs", 711), ("pink_cushion", 1176),
    ("pink_dye", 1205), ("pink_glazed_terracotta", 679), ("pink_harness", 956),
    ("pink_petals", 329), ("pink_shulker_box", 663), ("pink_stained_glass", 611),
    ("pink_stained_glass_pane", 627), ("pink_terracotta", 567), ("pink_tulip", 309),
    ("pink_wool", 256), ("pink_wool_slab", 288), ("pink_wool_stairs", 272),
    ("piston", 829), ("pitcher_plant", 315), ("pitcher_pod", 1437),
    ("plains_village_map", 1245), ("player_head", 1386), ("plenty_pottery_sherd", 1614),
    ("podzol", 57), ("pointed_dripstone", 1571), ("poisonous_potato", 1381),
    ("polar_bear_spawn_egg", 1299), ("polished_andesite", 7), ("polished_andesite_slab", 817),
    ("polished_andesite_stairs", 800), ("polished_basalt", 437), ("polished_blackstone", 1541),
    ("polished_blackstone_brick_slab", 1546), ("polished_blackstone_brick_stairs", 1547), ("polished_blackstone_brick_wall", 548),
    ("polished_blackstone_bricks", 1545), ("polished_blackstone_button", 857), ("polished_blackstone_pressure_plate", 872),
    ("polished_blackstone_slab", 1542), ("polished_blackstone_stairs", 1543), ("polished_blackstone_wall", 547),
    ("polished_cinnabar", 44), ("polished_cinnabar_slab", 45), ("polished_cinnabar_stairs", 46),
    ("polished_cinnabar_wall", 47), ("polished_deepslate", 10), ("polished_deepslate_slab", 820),
    ("polished_deepslate_stairs", 803), ("polished_deepslate_wall", 550), ("polished_diorite", 5),
    ("polished_diorite_slab", 809), ("polished_diorite_stairs", 791), ("polished_granite", 3),
    ("polished_granite_slab", 806), ("polished_granite_stairs", 788), ("polished_sulfur", 31),
    ("polished_sulfur_slab", 32), ("polished_sulfur_stairs", 33), ("polished_sulfur_wall", 34),
    ("polished_tuff", 17), ("polished_tuff_slab", 18), ("polished_tuff_stairs", 19),
    ("polished_tuff_wall", 20), ("poplar_boat", 993), ("poplar_button", 867),
    ("poplar_chest_boat", 994), ("poplar_door", 898), ("poplar_fence", 426),
    ("poplar_fence_gate", 941), ("poplar_hanging_sign", 1124), ("poplar_log", 172),
    ("poplar_planks", 72), ("poplar_pressure_plate", 884), ("poplar_sapling", 86),
    ("poplar_shelf", 385), ("poplar_sign", 1111), ("poplar_slab", 350),
    ("poplar_stairs", 524), ("poplar_trapdoor", 920), ("poplar_wood", 212),
    ("popped_chorus_fruit", 1435), ("poppy", 302), ("porkchop", 1097),
    ("potato", 1379), ("potent_sulfur", 27), ("potion", 1271),
    ("powder_snow_bucket", 1131), ("powered_rail", 945), ("prismarine", 637),
    ("prismarine_brick_slab", 370), ("prismarine_brick_stairs", 641), ("prismarine_bricks", 638),
    ("prismarine_crystals", 1399), ("prismarine_shard", 1398), ("prismarine_slab", 369),
    ("prismarine_stairs", 640), ("prismarine_wall", 534), ("prize_pottery_sherd", 1615),
    ("pufferfish", 1193), ("pufferfish_bucket", 1135), ("pufferfish_spawn_egg", 1307),
    ("pumpkin", 430), ("pumpkin_pie", 1392), ("pumpkin_seeds", 1258),
    ("purple_banner", 1427), ("purple_bed", 1229), ("purple_bundle", 1164),
    ("purple_candle", 1561), ("purple_carpet", 590), ("purple_concrete", 699),
    ("purple_concrete_powder", 747), ("purple_concrete_slab", 731), ("purple_concrete_stairs", 715),
    ("purple_cushion", 1180), ("purple_dye", 1209), ("purple_glazed_terracotta", 683),
    ("purple_harness", 960), ("purple_shulker_box", 667), ("purple_stained_glass", 615),
    ("purple_stained_glass_pane", 631), ("purple_terracotta", 571), ("purple_wool", 260),
    ("purple_wool_slab", 292), ("purple_wool_stairs", 276), ("purpur_block", 399),
    ("purpur_pillar", 400), ("purpur_slab", 368), ("purpur_stairs", 401),
    ("quartz", 1015), ("quartz_block", 557), ("quartz_bricks", 558),
    ("quartz_pillar", 559), ("quartz_slab", 365), ("quartz_stairs", 560),
    ("rabbit", 1400), ("rabbit_foot", 1403), ("rabbit_hide", 1404),
    ("rabbit_spawn_egg", 1300), ("rabbit_stew", 1402), ("rail", 947),
    ("raiser_armor_trim_smithing_template", 1594), ("ravager_spawn_egg", 1351), ("raw_copper", 1019),
    ("raw_copper_block", 114), ("raw_gold", 1021), ("raw_gold_block", 115),
    ("raw_iron", 1017), ("raw_iron_block", 113), ("recovery_compass", 1152),
    ("red_banner", 1431), ("red_bed", 1233), ("red_bundle", 1168),
    ("red_candle", 1565), ("red_carpet", 594), ("red_concrete", 703),
    ("red_concrete_powder", 751), ("red_concrete_slab", 735), ("red_concrete_stairs", 719),
    ("red_cushion", 1184), ("red_dye", 1213), ("red_glazed_terracotta", 687),
    ("red_harness", 964), ("red_mushroom", 318), ("red_mushroom_block", 462),
    ("red_nether_brick_slab", 816), ("red_nether_brick_stairs", 799), ("red_nether_brick_wall", 542),
    ("red_nether_bricks", 653), ("red_poplar_leaves", 224), ("red_sand", 91),
    ("red_sandstone", 644), ("red_sandstone_slab", 366), ("red_sandstone_stairs", 647),
    ("red_sandstone_wall", 535), ("red_shrub", 241), ("red_shulker_box", 671),
    ("red_stained_glass", 619), ("red_stained_glass_pane", 635), ("red_terracotta", 575),
    ("red_tulip", 306), ("red_wool", 264), ("red_wool_slab", 296),
    ("red_wool_stairs", 280), ("redstone", 824), ("redstone_block", 826),
    ("redstone_lamp", 854), ("redstone_ore", 101), ("redstone_torch", 825),
    ("reinforced_deepslate", 460), ("repeater", 827), ("repeating_command_block", 648),
    ("resin_block", 487), ("resin_brick", 1397), ("resin_brick_slab", 490),
    ("resin_brick_stairs", 489), ("resin_brick_wall", 491), ("resin_bricks", 488),
    ("resin_clump", 486), ("respawn_anchor", 1549), ("rib_armor_trim_smithing_template", 1589),
    ("rooted_dirt", 58), ("rose_bush", 601), ("rotten_flesh", 1264),
    ("saddle", 949), ("salmon", 1191), ("salmon_bucket", 1136),
    ("salmon_spawn_egg", 1308), ("sand", 88), ("sandstone", 234),
    ("sandstone_slab", 357), ("sandstone_stairs", 512), ("sandstone_wall", 543),
    ("savanna_village_map", 1246), ("scaffolding", 823), ("scrape_pottery_sherd", 1616),
    ("sculk", 503), ("sculk_catalyst", 505), ("sculk_sensor", 849),
    ("sculk_shrieker", 506), ("sculk_vein", 504), ("sea_lantern", 643),
    ("sea_pickle", 249), ("seagrass", 248), ("sentry_armor_trim_smithing_template", 1580),
    ("shaper_armor_trim_smithing_template", 1592), ("sheaf_pottery_sherd", 1617), ("shears", 1255),
    ("sheep_spawn_egg", 1283), ("shelf_mushroom", 319), ("shelter_pottery_sherd", 1618),
    ("shield", 1446), ("short_dry_grass", 246), ("short_grass", 238),
    ("shroomlight", 1529), ("shulker_box", 656), ("shulker_shell", 1455),
    ("shulker_spawn_egg", 1367), ("silence_armor_trim_smithing_template", 1593), ("silverfish_spawn_egg", 1345),
    ("skeleton_horse_spawn_egg", 1329), ("skeleton_skull", 1384), ("skeleton_spawn_egg", 1328),
    ("skull_banner_pattern", 1496), ("skull_pottery_sherd", 1619), ("slime_ball", 1147),
    ("slime_block", 831), ("slime_spawn_egg", 1346), ("small_amethyst_bud", 1567),
    ("small_dripleaf", 339), ("smithing_table", 1512), ("smoker", 1507),
    ("smooth_basalt", 438), ("smooth_quartz", 372), ("smooth_quartz_slab", 813),
    ("smooth_quartz_stairs", 796), ("smooth_red_sandstone", 373), ("smooth_red_sandstone_slab", 807),
    ("smooth_red_sandstone_stairs", 789), ("smooth_sandstone", 374), ("smooth_sandstone_slab", 812),
    ("smooth_sandstone_stairs", 795), ("smooth_stone", 375), ("smooth_stone_slab", 356),
    ("sniffer_egg", 754), ("sniffer_spawn_egg", 1315), ("snort_pottery_sherd", 1620),
    ("snout_armor_trim_smithing_template", 1588), ("snow", 410), ("snow_block", 412),
    ("snow_golem_spawn_egg", 1319), ("snowball", 1132), ("snowy_village_map", 1247),
    ("soul_campfire", 1528), ("soul_lantern", 1516), ("soul_sand", 434),
    ("soul_soil", 435), ("soul_torch", 439), ("spawner", 402),
    ("spectral_arrow", 1443), ("spider_eye", 1272), ("spider_spawn_egg", 1338),
    ("spire_armor_trim_smithing_template", 1590), ("splash_potion", 1442), ("sponge", 229),
    ("spore_blossom", 316), ("spruce_boat", 977), ("spruce_button", 859),
    ("spruce_chest_boat", 978), ("spruce_door", 890), ("spruce_fence", 418),
    ("spruce_fence_gate", 933), ("spruce_hanging_sign", 1116), ("spruce_leaves", 216),
    ("spruce_log", 164), ("spruce_planks", 64), ("spruce_pressure_plate", 876),
    ("spruce_sapling", 78), ("spruce_shelf", 388), ("spruce_sign", 1103),
    ("spruce_slab", 342), ("spruce_stairs", 516), ("spruce_trapdoor", 912),
    ("spruce_wood", 204), ("spyglass", 1188), ("squid_spawn_egg", 1309),
    ("stick", 1060), ("sticky_piston", 830), ("stone", 1),
    ("stone_axe", 1038), ("stone_brick_slab", 362), ("stone_brick_stairs", 494),
    ("stone_brick_wall", 538), ("stone_bricks", 449), ("stone_button", 856),
    ("stone_hoe", 1039), ("stone_pickaxe", 1037), ("stone_pressure_plate", 871),
    ("stone_shovel", 1036), ("stone_slab", 355), ("stone_spear", 1448),
    ("stone_stairs", 794), ("stone_sword", 1035), ("stonecutter", 1513),
    ("straw_bed", 1235), ("stray_spawn_egg", 1330), ("strider_spawn_egg", 1361),
    ("string", 1062), ("stripped_acacia_log", 182), ("stripped_acacia_wood", 194),
    ("stripped_bamboo_block", 202), ("stripped_birch_log", 180), ("stripped_birch_wood", 192),
    ("stripped_cherry_log", 183), ("stripped_cherry_wood", 195), ("stripped_crimson_hyphae", 200),
    ("stripped_crimson_stem", 188), ("stripped_dark_oak_log", 184), ("stripped_dark_oak_wood", 196),
    ("stripped_jungle_log", 181), ("stripped_jungle_wood", 193), ("stripped_mangrove_log", 186),
    ("stripped_mangrove_wood", 198), ("stripped_oak_log", 178), ("stripped_oak_wood", 190),
    ("stripped_pale_oak_log", 185), ("stripped_pale_oak_wood", 197), ("stripped_poplar_log", 187),
    ("stripped_poplar_wood", 199), ("stripped_spruce_log", 179), ("stripped_spruce_wood", 191),
    ("stripped_warped_hyphae", 201), ("stripped_warped_stem", 189), ("structure_block", 997),
    ("structure_void", 655), ("sugar", 1217), ("sugar_cane", 327),
    ("sulfur", 26), ("sulfur_brick_slab", 36), ("sulfur_brick_stairs", 37),
    ("sulfur_brick_wall", 38), ("sulfur_bricks", 35), ("sulfur_cube_bucket", 1140),
    ("sulfur_cube_spawn_egg", 1316), ("sulfur_slab", 28), ("sulfur_spike", 1572),
    ("sulfur_stairs", 29), ("sulfur_wall", 30), ("sunflower", 599),
    ("suspicious_gravel", 90), ("suspicious_sand", 89), ("suspicious_stew", 1492),
    ("swamp_hut_map", 1243), ("sweet_berries", 1525), ("tadpole_bucket", 1141),
    ("tadpole_spawn_egg", 1310), ("taiga_village_map", 1248), ("tall_dry_grass", 247),
    ("tall_grass", 603), ("target", 838), ("terracotta", 596),
    ("test_block", 999), ("test_instance_block", 1000), ("tide_armor_trim_smithing_template", 1587),
    ("tinted_glass", 232), ("tipped_arrow", 1444), ("tnt", 853),
    ("tnt_minecart", 969), ("torch", 395), ("torchflower", 314),
    ("torchflower_seeds", 1436), ("totem_of_undying", 1454), ("trader_llama_spawn_egg", 1320),
    ("trapped_chest", 852), ("trial_key", 1654), ("trial_spawner", 1653),
    ("trident", 1483), ("tripwire_hook", 851), ("tropical_fish", 1192),
    ("tropical_fish_bucket", 1138), ("tropical_fish_spawn_egg", 1311), ("tube_coral", 766),
    ("tube_coral_block", 761), ("tube_coral_fan", 776), ("tuff", 12),
    ("tuff_brick_slab", 22), ("tuff_brick_stairs", 23), ("tuff_brick_wall", 24),
    ("tuff_bricks", 21), ("tuff_slab", 13), ("tuff_stairs", 14),
    ("tuff_wall", 15), ("turtle_egg", 753), ("turtle_helmet", 1001),
    ("turtle_scute", 1002), ("turtle_spawn_egg", 1312), ("twisting_vines", 326),
    ("vault", 1656), ("verdant_froglight", 1574), ("vex_armor_trim_smithing_template", 1586),
    ("vex_spawn_egg", 1353), ("villager_spawn_egg", 1321), ("vindicator_spawn_egg", 1352),
    ("vine", 484), ("wandering_trader_spawn_egg", 1322), ("ward_armor_trim_smithing_template", 1584),
    ("warden_spawn_egg", 1347), ("warm_ocean_ruins_map", 1254), ("warped_button", 870),
    ("warped_door", 901), ("warped_fence", 429), ("warped_fence_gate", 944),
    ("warped_fungus", 321), ("warped_fungus_on_a_stick", 972), ("warped_hanging_sign", 1127),
    ("warped_hyphae", 214), ("warped_nylium", 61), ("warped_planks", 75),
    ("warped_pressure_plate", 887), ("warped_roots", 323), ("warped_shelf", 389),
    ("warped_sign", 1114), ("warped_slab", 354), ("warped_stairs", 528),
    ("warped_stem", 176), ("warped_trapdoor", 923), ("warped_wart_block", 652),
    ("water_bucket", 1129), ("waxed_chiseled_copper", 135), ("waxed_copper_bars", 469),
    ("waxed_copper_block", 124), ("waxed_copper_bulb", 1633), ("waxed_copper_chain", 478),
    ("waxed_copper_chest", 1641), ("waxed_copper_door", 906), ("waxed_copper_golem_statue", 1649),
    ("waxed_copper_grate", 1625), ("waxed_copper_lantern", 1521), ("waxed_copper_trapdoor", 928),
    ("waxed_cut_copper", 143), ("waxed_cut_copper_slab", 159), ("waxed_cut_copper_stairs", 151),
    ("waxed_exposed_chiseled_copper", 136), ("waxed_exposed_copper", 125), ("waxed_exposed_copper_bars", 470),
    ("waxed_exposed_copper_bulb", 1634), ("waxed_exposed_copper_chain", 479), ("waxed_exposed_copper_chest", 1642),
    ("waxed_exposed_copper_door", 907), ("waxed_exposed_copper_golem_statue", 1650), ("waxed_exposed_copper_grate", 1626),
    ("waxed_exposed_copper_lantern", 1522), ("waxed_exposed_copper_trapdoor", 929), ("waxed_exposed_cut_copper", 144),
    ("waxed_exposed_cut_copper_slab", 160), ("waxed_exposed_cut_copper_stairs", 152), ("waxed_exposed_lightning_rod", 845),
    ("waxed_lightning_rod", 844), ("waxed_oxidized_chiseled_copper", 138), ("waxed_oxidized_copper", 127),
    ("waxed_oxidized_copper_bars", 472), ("waxed_oxidized_copper_bulb", 1636), ("waxed_oxidized_copper_chain", 481),
    ("waxed_oxidized_copper_chest", 1644), ("waxed_oxidized_copper_door", 909), ("waxed_oxidized_copper_golem_statue", 1652),
    ("waxed_oxidized_copper_grate", 1628), ("waxed_oxidized_copper_lantern", 1524), ("waxed_oxidized_copper_trapdoor", 931),
    ("waxed_oxidized_cut_copper", 146), ("waxed_oxidized_cut_copper_slab", 162), ("waxed_oxidized_cut_copper_stairs", 154),
    ("waxed_oxidized_lightning_rod", 847), ("waxed_weathered_chiseled_copper", 137), ("waxed_weathered_copper", 126),
    ("waxed_weathered_copper_bars", 471), ("waxed_weathered_copper_bulb", 1635), ("waxed_weathered_copper_chain", 480),
    ("waxed_weathered_copper_chest", 1643), ("waxed_weathered_copper_door", 908), ("waxed_weathered_copper_golem_statue", 1651),
    ("waxed_weathered_copper_grate", 1627), ("waxed_weathered_copper_lantern", 1523), ("waxed_weathered_copper_trapdoor", 930),
    ("waxed_weathered_cut_copper", 145), ("waxed_weathered_cut_copper_slab", 161), ("waxed_weathered_cut_copper_stairs", 153),
    ("waxed_weathered_lightning_rod", 846), ("wayfinder_armor_trim_smithing_template", 1591), ("weathered_chiseled_copper", 133),
    ("weathered_copper", 122), ("weathered_copper_bars", 467), ("weathered_copper_bulb", 1631),
    ("weathered_copper_chain", 476), ("weathered_copper_chest", 1639), ("weathered_copper_door", 904),
    ("weathered_copper_golem_statue", 1647), ("weathered_copper_grate", 1623), ("weathered_copper_lantern", 1519),
    ("weathered_copper_trapdoor", 926), ("weathered_cut_copper", 141), ("weathered_cut_copper_slab", 157),
    ("weathered_cut_copper_stairs", 149), ("weathered_lightning_rod", 842), ("weeping_vines", 325),
    ("wet_sponge", 230), ("wheat", 1066), ("wheat_seeds", 1065),
    ("white_banner", 1417), ("white_bed", 1219), ("white_bundle", 1154),
    ("white_candle", 1551), ("white_carpet", 580), ("white_concrete", 689),
    ("white_concrete_powder", 737), ("white_concrete_slab", 721), ("white_concrete_stairs", 705),
    ("white_cushion", 1170), ("white_dye", 1199), ("white_glazed_terracotta", 673),
    ("white_harness", 950), ("white_shulker_box", 657), ("white_stained_glass", 605),
    ("white_stained_glass_pane", 621), ("white_terracotta", 561), ("white_tulip", 308),
    ("white_wool", 250), ("white_wool_slab", 282), ("white_wool_stairs", 266),
    ("wild_armor_trim_smithing_template", 1583), ("wildflowers", 330), ("wind_charge", 1370),
    ("witch_spawn_egg", 1348), ("wither_rose", 313), ("wither_skeleton_skull", 1385),
    ("wither_skeleton_spawn_egg", 1332), ("wither_spawn_egg", 1331), ("wolf_armor", 1004),
    ("wolf_spawn_egg", 1290), ("wooden_axe", 1028), ("wooden_hoe", 1029),
    ("wooden_pickaxe", 1027), ("wooden_shovel", 1026), ("wooden_spear", 1447),
    ("wooden_sword", 1025), ("woodland_mansion_map", 1240), ("writable_book", 1371),
    ("written_book", 1372), ("yellow_banner", 1421), ("yellow_bed", 1223),
    ("yellow_bundle", 1158), ("yellow_candle", 1555), ("yellow_carpet", 584),
    ("yellow_concrete", 693), ("yellow_concrete_powder", 741), ("yellow_concrete_slab", 725),
    ("yellow_concrete_stairs", 709), ("yellow_cushion", 1174), ("yellow_dye", 1203),
    ("yellow_glazed_terracotta", 677), ("yellow_harness", 954), ("yellow_poplar_leaves", 226),
    ("yellow_shulker_box", 661), ("yellow_stained_glass", 609), ("yellow_stained_glass_pane", 625),
    ("yellow_terracotta", 565), ("yellow_wool", 254), ("yellow_wool_slab", 286),
    ("yellow_wool_stairs", 270), ("zoglin_spawn_egg", 1362), ("zombie_head", 1387),
    ("zombie_horse_spawn_egg", 1334), ("zombie_nautilus_spawn_egg", 1335), ("zombie_spawn_egg", 1333),
    ("zombie_villager_spawn_egg", 1336), ("zombified_piglin_spawn_egg", 1363),
];

/// Look up a vanilla Sunrise `26.3` (`777`) item ID by name (`minecraft:...` or bare).
/// Handles the `1.21.1` rename `minecraft:chain` -> `minecraft:iron_chain`.
#[allow(dead_code)]
#[inline]
pub fn vanilla_item_name_to_777(name: &str) -> Option<i32> {
    let path = strip_minecraft_prefix(name)?;
    let path = if path == "chain" { "iron_chain" } else { path };
    if let Some(id) = runtime_name_to_777("item", path) {
        return Some(id);
    }
    let idx = ITEM_NAME_TO_777.binary_search_by_key(&path, |&(k, _)| k).ok()?;
    Some(ITEM_NAME_TO_777[idx].1)
}

/// Return the full `minecraft:...` item name for a vanilla `1.21.1` (`767`) item ID.
#[allow(dead_code)]
#[inline]
pub fn vanilla_item_767_name(item_id: i32) -> Option<&'static str> {
    lookup_name_767(ITEM_NAMES_767, item_id)
}

/// Map a vanilla Sunrise `26.3` (`777`) item ID back to its `1.21.1` (`767`) item ID.
/// Returns `None` for items added after `1.21.1` or modded IDs.
#[allow(dead_code)]
#[inline]
pub fn map_vanilla_item_777_to_767(item_id_777: i32) -> Option<i32> {
    if let Some(mapped) = runtime_item_777_to_767(item_id_777) {
        return mapped;
    }
    lookup_run_i32(ITEM_RUNS_777_TO_767, item_id_777)
}

// ---------------------------------------------------------------------------
// Entity types (`minecraft:entity_type`: 130 in 767, 161 in 777)
// ---------------------------------------------------------------------------

/// `minecraft:armor_stand` entity type ID in protocol `767` (`1.21.1`).
#[allow(dead_code)]
pub const ENTITY_767_ARMOR_STAND: i32 = 3;
/// `minecraft:falling_block` entity type ID in protocol `767` (`1.21.1`).
#[allow(dead_code)]
pub const ENTITY_767_FALLING_BLOCK: i32 = 40;
/// `minecraft:player` entity type ID in protocol `767` (`1.21.1`).
#[allow(dead_code)]
pub const ENTITY_767_PLAYER: i32 = 128;
/// `minecraft:experience_orb` entity type ID in protocol `777` (`26.3`).
#[allow(dead_code)]
pub const ENTITY_777_EXPERIENCE_ORB: i32 = 50;

const ENTITY_NAMES_767: &[&str] = &[
    "minecraft:allay", "minecraft:area_effect_cloud", "minecraft:armadillo", "minecraft:armor_stand",
    "minecraft:arrow", "minecraft:axolotl", "minecraft:bat", "minecraft:bee",
    "minecraft:blaze", "minecraft:block_display", "minecraft:boat", "minecraft:bogged",
    "minecraft:breeze", "minecraft:breeze_wind_charge", "minecraft:camel", "minecraft:cat",
    "minecraft:cave_spider", "minecraft:chest_boat", "minecraft:chest_minecart", "minecraft:chicken",
    "minecraft:cod", "minecraft:command_block_minecart", "minecraft:cow", "minecraft:creeper",
    "minecraft:dolphin", "minecraft:donkey", "minecraft:dragon_fireball", "minecraft:drowned",
    "minecraft:egg", "minecraft:elder_guardian", "minecraft:end_crystal", "minecraft:ender_dragon",
    "minecraft:ender_pearl", "minecraft:enderman", "minecraft:endermite", "minecraft:evoker",
    "minecraft:evoker_fangs", "minecraft:experience_bottle", "minecraft:experience_orb", "minecraft:eye_of_ender",
    "minecraft:falling_block", "minecraft:firework_rocket", "minecraft:fox", "minecraft:frog",
    "minecraft:furnace_minecart", "minecraft:ghast", "minecraft:giant", "minecraft:glow_item_frame",
    "minecraft:glow_squid", "minecraft:goat", "minecraft:guardian", "minecraft:hoglin",
    "minecraft:hopper_minecart", "minecraft:horse", "minecraft:husk", "minecraft:illusioner",
    "minecraft:interaction", "minecraft:iron_golem", "minecraft:item", "minecraft:item_display",
    "minecraft:item_frame", "minecraft:ominous_item_spawner", "minecraft:fireball", "minecraft:leash_knot",
    "minecraft:lightning_bolt", "minecraft:llama", "minecraft:llama_spit", "minecraft:magma_cube",
    "minecraft:marker", "minecraft:minecart", "minecraft:mooshroom", "minecraft:mule",
    "minecraft:ocelot", "minecraft:painting", "minecraft:panda", "minecraft:parrot",
    "minecraft:phantom", "minecraft:pig", "minecraft:piglin", "minecraft:piglin_brute",
    "minecraft:pillager", "minecraft:polar_bear", "minecraft:potion", "minecraft:pufferfish",
    "minecraft:rabbit", "minecraft:ravager", "minecraft:salmon", "minecraft:sheep",
    "minecraft:shulker", "minecraft:shulker_bullet", "minecraft:silverfish", "minecraft:skeleton",
    "minecraft:skeleton_horse", "minecraft:slime", "minecraft:small_fireball", "minecraft:sniffer",
    "minecraft:snow_golem", "minecraft:snowball", "minecraft:spawner_minecart", "minecraft:spectral_arrow",
    "minecraft:spider", "minecraft:squid", "minecraft:stray", "minecraft:strider",
    "minecraft:tadpole", "minecraft:text_display", "minecraft:tnt", "minecraft:tnt_minecart",
    "minecraft:trader_llama", "minecraft:trident", "minecraft:tropical_fish", "minecraft:turtle",
    "minecraft:vex", "minecraft:villager", "minecraft:vindicator", "minecraft:wandering_trader",
    "minecraft:warden", "minecraft:wind_charge", "minecraft:witch", "minecraft:wither",
    "minecraft:wither_skeleton", "minecraft:wither_skull", "minecraft:wolf", "minecraft:zoglin",
    "minecraft:zombie", "minecraft:zombie_horse", "minecraft:zombie_villager", "minecraft:zombified_piglin",
    "minecraft:player", "minecraft:fishing_bobber",
];

const ENTITY_NAME_TO_777: &[(&str, i32)] = &[
    ("acacia_boat", 0), ("acacia_chest_boat", 1), ("allay", 2),
    ("area_effect_cloud", 3), ("armadillo", 4), ("armor_stand", 5),
    ("arrow", 6), ("axolotl", 7), ("bamboo_chest_raft", 8),
    ("bamboo_raft", 9), ("bat", 10), ("bee", 11),
    ("birch_boat", 12), ("birch_chest_boat", 13), ("blaze", 14),
    ("block_display", 15), ("bogged", 16), ("breeze", 17),
    ("breeze_wind_charge", 18), ("camel", 19), ("camel_husk", 20),
    ("cat", 21), ("cave_spider", 22), ("cherry_boat", 23),
    ("cherry_chest_boat", 24), ("chest_minecart", 25), ("chicken", 26),
    ("cod", 27), ("command_block_minecart", 29), ("copper_golem", 28),
    ("cow", 30), ("creaking", 31), ("creeper", 32),
    ("cushion", 33), ("dark_oak_boat", 34), ("dark_oak_chest_boat", 35),
    ("dolphin", 36), ("donkey", 37), ("dragon_fireball", 38),
    ("drowned", 39), ("egg", 40), ("elder_guardian", 41),
    ("end_crystal", 46), ("ender_dragon", 44), ("ender_pearl", 45),
    ("enderman", 42), ("endermite", 43), ("evoker", 47),
    ("evoker_fangs", 48), ("experience_bottle", 49), ("experience_orb", 50),
    ("eye_of_ender", 51), ("falling_block", 52), ("fireball", 53),
    ("firework_rocket", 54), ("fishing_bobber", 160), ("fox", 55),
    ("frog", 56), ("furnace_minecart", 57), ("ghast", 58),
    ("giant", 60), ("glow_item_frame", 61), ("glow_squid", 62),
    ("goat", 63), ("guardian", 64), ("happy_ghast", 59),
    ("hoglin", 65), ("hopper_minecart", 66), ("horse", 67),
    ("husk", 68), ("illusioner", 69), ("interaction", 70),
    ("iron_golem", 71), ("item", 72), ("item_display", 73),
    ("item_frame", 74), ("jungle_boat", 75), ("jungle_chest_boat", 76),
    ("leash_knot", 77), ("lightning_bolt", 78), ("lingering_potion", 109),
    ("llama", 79), ("llama_spit", 80), ("magma_cube", 81),
    ("mangrove_boat", 82), ("mangrove_chest_boat", 83), ("mannequin", 84),
    ("marker", 85), ("minecart", 86), ("mooshroom", 87),
    ("mule", 88), ("nautilus", 89), ("oak_boat", 90),
    ("oak_chest_boat", 91), ("ocelot", 92), ("ominous_item_spawner", 93),
    ("painting", 94), ("pale_oak_boat", 95), ("pale_oak_chest_boat", 96),
    ("panda", 97), ("parched", 98), ("parrot", 99),
    ("phantom", 100), ("pig", 101), ("piglin", 102),
    ("piglin_brute", 103), ("pillager", 104), ("player", 159),
    ("polar_bear", 105), ("poplar_boat", 106), ("poplar_chest_boat", 107),
    ("pufferfish", 110), ("rabbit", 111), ("ravager", 112),
    ("salmon", 113), ("sheep", 114), ("shulker", 115),
    ("shulker_bullet", 116), ("silverfish", 117), ("skeleton", 118),
    ("skeleton_horse", 119), ("slime", 120), ("small_fireball", 121),
    ("sniffer", 122), ("snow_golem", 124), ("snowball", 123),
    ("spawner_minecart", 125), ("spectral_arrow", 126), ("spider", 127),
    ("splash_potion", 108), ("spruce_boat", 128), ("spruce_chest_boat", 129),
    ("squid", 130), ("stray", 131), ("strider", 132),
    ("sulfur_cube", 133), ("tadpole", 134), ("text_display", 135),
    ("tnt", 136), ("tnt_minecart", 137), ("trader_llama", 138),
    ("trident", 139), ("tropical_fish", 140), ("turtle", 141),
    ("vex", 142), ("villager", 143), ("vindicator", 144),
    ("wandering_trader", 145), ("warden", 146), ("wind_charge", 147),
    ("witch", 148), ("wither", 149), ("wither_skeleton", 150),
    ("wither_skull", 151), ("wolf", 152), ("zoglin", 153),
    ("zombie", 154), ("zombie_horse", 155), ("zombie_nautilus", 156),
    ("zombie_villager", 157), ("zombified_piglin", 158),
];

/// Look up a vanilla Sunrise `26.3` (`777`) entity type ID by name (`minecraft:...` or bare).
/// Handles the `1.21.1` renames `boat` -> `oak_boat`, `chest_boat` -> `oak_chest_boat`,
/// and `potion` -> `splash_potion`.
#[allow(dead_code)]
#[inline]
pub fn vanilla_entity_name_to_777(name: &str) -> Option<i32> {
    let path = strip_minecraft_prefix(name)?;
    let path = match path {
        "boat" => "oak_boat",
        "chest_boat" => "oak_chest_boat",
        "potion" => "splash_potion",
        other => other,
    };
    if let Some(id) = runtime_name_to_777("entity_type", path) {
        return Some(id);
    }
    let idx = ENTITY_NAME_TO_777.binary_search_by_key(&path, |&(k, _)| k).ok()?;
    Some(ENTITY_NAME_TO_777[idx].1)
}

/// Return the full `minecraft:...` entity type name for a vanilla `1.21.1` (`767`) entity ID.
#[allow(dead_code)]
#[inline]
pub fn vanilla_entity_767_name(entity_id: i32) -> Option<&'static str> {
    lookup_name_767(ENTITY_NAMES_767, entity_id)
}

/// Return whether `entity_type_767` is a subclass of `AgeableMob` in Minecraft `1.21.1` (`767`).
///
/// Cross-verified against Sunrise `26.3` `classes_generated.rs`, excluding the five entities
/// reclassified into `AgeableMob` after `1.21.1`: `dolphin`, `squid`, `glow_squid` (`1.21.2`,
/// `AgeableWaterCreature`) and `slime`, `magma_cube` (`26.x`, `AbstractCubeMob`).
#[allow(dead_code)]
#[inline]
pub fn is_ageable_mob_767(entity_type_767: i32) -> bool {
    matches!(
        entity_type_767,
        2 | 5 | 7 | 14 | 15 | 19 | 22 | 25 | 42 | 43 | 49 | 51 | 53 | 65 | 70 | 71 | 72 | 74 | 75 | 77 | 81 | 84 | 87 | 92 | 95 | 103 | 108 | 111 | 113 | 115 | 122 | 125
    )
}

// ---------------------------------------------------------------------------
// Fluids (`minecraft:fluid`: 5 in 767, 5 in 777)
// ---------------------------------------------------------------------------

const FLUID_RUNS_767_TO_777: &[(u32, u32, u32)] = &[
    (0, 5, 0),
];

const FLUID_NAME_TO_777: &[(&str, i32)] = &[
    ("empty", 0), ("flowing_lava", 3), ("flowing_water", 1),
    ("lava", 4), ("water", 2),
];

#[allow(dead_code)]
#[inline]
pub fn map_vanilla_fluid_767_to_777(fluid_id: i32) -> Option<i32> {
    let mapped = lookup_run_i32(FLUID_RUNS_767_TO_777, fluid_id)?;
    Some(runtime_remap_static_777("fluid", mapped))
}

#[allow(dead_code)]
#[inline]
pub fn vanilla_fluid_name_to_777(name: &str) -> Option<i32> {
    let path = strip_minecraft_prefix(name)?;
    if let Some(id) = runtime_name_to_777("fluid", path) {
        return Some(id);
    }
    lookup_name_i32(FLUID_NAME_TO_777, name)
}

// ---------------------------------------------------------------------------
// Menus (`minecraft:menu`: 25 in 767, 25 in 777)
// ---------------------------------------------------------------------------

const MENU_RUNS_767_TO_777: &[(u32, u32, u32)] = &[
    (0, 25, 0),
];

const MENU_NAME_TO_777: &[(&str, i32)] = &[
    ("anvil", 8), ("beacon", 9), ("blast_furnace", 10),
    ("brewing_stand", 11), ("cartography_table", 23), ("crafter_3x3", 7),
    ("crafting", 12), ("enchantment", 13), ("furnace", 14),
    ("generic_3x3", 6), ("generic_9x1", 0), ("generic_9x2", 1),
    ("generic_9x3", 2), ("generic_9x4", 3), ("generic_9x5", 4),
    ("generic_9x6", 5), ("grindstone", 15), ("hopper", 16),
    ("lectern", 17), ("loom", 18), ("merchant", 19),
    ("shulker_box", 20), ("smithing", 21), ("smoker", 22),
    ("stonecutter", 24),
];

#[allow(dead_code)]
#[inline]
pub fn map_vanilla_menu_767_to_777(menu_id: i32) -> Option<i32> {
    let mapped = lookup_run_i32(MENU_RUNS_767_TO_777, menu_id)?;
    Some(runtime_remap_static_777("menu", mapped))
}

#[allow(dead_code)]
#[inline]
pub fn vanilla_menu_name_to_777(name: &str) -> Option<i32> {
    let path = strip_minecraft_prefix(name)?;
    if let Some(id) = runtime_name_to_777("menu", path) {
        return Some(id);
    }
    lookup_name_i32(MENU_NAME_TO_777, name)
}

// ---------------------------------------------------------------------------
// Mob effects (`minecraft:mob_effect`: 39 in 767, 40 in 777)
// ---------------------------------------------------------------------------

const MOB_EFFECT_RUNS_767_TO_777: &[(u32, u32, u32)] = &[
    (0, 39, 0),
];

const MOB_EFFECT_RUNS_777_TO_767: &[(u32, u32, u32)] = &[
    (0, 39, 0),
];

const MOB_EFFECT_NAME_TO_777: &[(&str, i32)] = &[
    ("absorption", 21), ("bad_omen", 30), ("blindness", 14),
    ("breath_of_the_nautilus", 39), ("conduit_power", 28), ("darkness", 32),
    ("dolphins_grace", 29), ("fire_resistance", 11), ("glowing", 23),
    ("haste", 2), ("health_boost", 20), ("hero_of_the_village", 31),
    ("hunger", 16), ("infested", 38), ("instant_damage", 6),
    ("instant_health", 5), ("invisibility", 13), ("jump_boost", 7),
    ("levitation", 24), ("luck", 25), ("mining_fatigue", 3),
    ("nausea", 8), ("night_vision", 15), ("oozing", 37),
    ("poison", 18), ("raid_omen", 34), ("regeneration", 9),
    ("resistance", 10), ("saturation", 22), ("slow_falling", 27),
    ("slowness", 1), ("speed", 0), ("strength", 4),
    ("trial_omen", 33), ("unluck", 26), ("water_breathing", 12),
    ("weakness", 17), ("weaving", 36), ("wind_charged", 35),
    ("wither", 19),
];

#[allow(dead_code)]
#[inline]
pub fn map_vanilla_mob_effect_767_to_777(effect_id: i32) -> Option<i32> {
    let mapped = lookup_run_i32(MOB_EFFECT_RUNS_767_TO_777, effect_id)?;
    Some(runtime_remap_static_777("mob_effect", mapped))
}

#[allow(dead_code)]
#[inline]
pub fn map_vanilla_mob_effect_777_to_767(effect_id_777: i32) -> Option<i32> {
    if let Some(mapped) = runtime_mob_effect_777_to_767(effect_id_777) {
        return mapped;
    }
    lookup_run_i32(MOB_EFFECT_RUNS_777_TO_767, effect_id_777)
}

#[allow(dead_code)]
#[inline]
pub fn vanilla_mob_effect_name_to_777(name: &str) -> Option<i32> {
    let path = strip_minecraft_prefix(name)?;
    if let Some(id) = runtime_name_to_777("mob_effect", path) {
        return Some(id);
    }
    lookup_name_i32(MOB_EFFECT_NAME_TO_777, name)
}

// ---------------------------------------------------------------------------
// Attributes (`minecraft:attribute`: 31 in 767, 40 in 777)
// ---------------------------------------------------------------------------

const ATTRIBUTE_RUNS_767_TO_777: &[(u32, u32, u32)] = &[
    (0, 5, 1), (5, 2, 7), (7, 1, 10), (8, 5, 12),
    (13, 9, 18), (22, 8, 28), (30, 1, 37),
];

const ATTRIBUTE_NAME_TO_777: &[(&str, i32)] = &[
    ("air_drag_modifier", 0), ("armor", 1), ("armor_toughness", 2),
    ("attack_damage", 3), ("attack_knockback", 4), ("attack_speed", 5),
    ("below_name_distance", 6), ("block_break_speed", 7), ("block_interaction_range", 8),
    ("bounciness", 9), ("burning_time", 10), ("camera_distance", 11),
    ("entity_interaction_range", 13), ("explosion_knockback_resistance", 12), ("fall_damage_multiplier", 14),
    ("flying_speed", 15), ("follow_range", 16), ("friction_modifier", 17),
    ("gravity", 18), ("jump_strength", 19), ("knockback_resistance", 20),
    ("luck", 21), ("max_absorption", 22), ("max_health", 23),
    ("mining_efficiency", 24), ("movement_efficiency", 25), ("movement_speed", 26),
    ("name_tag_distance", 27), ("oxygen_bonus", 28), ("safe_fall_distance", 29),
    ("scale", 30), ("sneaking_speed", 31), ("spawn_reinforcements", 32),
    ("step_height", 33), ("submerged_mining_speed", 34), ("sweeping_damage_ratio", 35),
    ("tempt_range", 36), ("water_movement_efficiency", 37), ("waypoint_receive_range", 39),
    ("waypoint_transmit_range", 38),
];

#[allow(dead_code)]
#[inline]
pub fn map_vanilla_attribute_767_to_777(attribute_id: i32) -> Option<i32> {
    let mapped = lookup_run_i32(ATTRIBUTE_RUNS_767_TO_777, attribute_id)?;
    Some(runtime_remap_static_777("attribute", mapped))
}

/// Look up a vanilla Sunrise `26.3` (`777`) attribute ID by name.
/// Strips `1.21.1` `generic.`, `player.`, and `zombie.` prefixes when present.
#[allow(dead_code)]
#[inline]
pub fn vanilla_attribute_name_to_777(name: &str) -> Option<i32> {
    let path = strip_minecraft_prefix(name)?;
    let path = path
        .strip_prefix("generic.")
        .or_else(|| path.strip_prefix("player."))
        .or_else(|| path.strip_prefix("zombie."))
        .unwrap_or(path);
    if let Some(id) = runtime_name_to_777("attribute", path) {
        return Some(id);
    }
    let idx = ATTRIBUTE_NAME_TO_777.binary_search_by_key(&path, |&(k, _)| k).ok()?;
    Some(ATTRIBUTE_NAME_TO_777[idx].1)
}

// ---------------------------------------------------------------------------
// Potions (`minecraft:potion`: 46 in 767, 46 in 777)
// ---------------------------------------------------------------------------

const POTION_RUNS_767_TO_777: &[(u32, u32, u32)] = &[
    (0, 46, 0),
];

const POTION_NAME_TO_777: &[(&str, i32)] = &[
    ("awkward", 3), ("fire_resistance", 11), ("harming", 26),
    ("healing", 24), ("infested", 45), ("invisibility", 6),
    ("leaping", 8), ("long_fire_resistance", 12), ("long_invisibility", 7),
    ("long_leaping", 9), ("long_night_vision", 5), ("long_poison", 29),
    ("long_regeneration", 32), ("long_slow_falling", 41), ("long_slowness", 17),
    ("long_strength", 35), ("long_swiftness", 14), ("long_turtle_master", 20),
    ("long_water_breathing", 23), ("long_weakness", 38), ("luck", 39),
    ("mundane", 1), ("night_vision", 4), ("oozing", 44),
    ("poison", 28), ("regeneration", 31), ("slow_falling", 40),
    ("slowness", 16), ("strength", 34), ("strong_harming", 27),
    ("strong_healing", 25), ("strong_leaping", 10), ("strong_poison", 30),
    ("strong_regeneration", 33), ("strong_slowness", 18), ("strong_strength", 36),
    ("strong_swiftness", 15), ("strong_turtle_master", 21), ("swiftness", 13),
    ("thick", 2), ("turtle_master", 19), ("water", 0),
    ("water_breathing", 22), ("weakness", 37), ("weaving", 43),
    ("wind_charged", 42),
];

#[allow(dead_code)]
#[inline]
pub fn map_vanilla_potion_767_to_777(potion_id: i32) -> Option<i32> {
    let mapped = lookup_run_i32(POTION_RUNS_767_TO_777, potion_id)?;
    Some(runtime_remap_static_777("potion", mapped))
}

#[allow(dead_code)]
#[inline]
pub fn vanilla_potion_name_to_777(name: &str) -> Option<i32> {
    let path = strip_minecraft_prefix(name)?;
    if let Some(id) = runtime_name_to_777("potion", path) {
        return Some(id);
    }
    lookup_name_i32(POTION_NAME_TO_777, name)
}

// ---------------------------------------------------------------------------
// Block entity types (`minecraft:block_entity_type`: 44 in 767, 49 in 777)
// ---------------------------------------------------------------------------

const BLOCK_ENTITY_TYPE_RUNS_767_TO_777: &[(u32, u32, u32)] = &[
    (0, 10, 0), (10, 14, 11), (25, 14, 25), (39, 5, 40),
];

const BLOCK_ENTITY_NAMES_767: &[&str] = &[
    "minecraft:furnace", "minecraft:chest", "minecraft:trapped_chest", "minecraft:ender_chest",
    "minecraft:jukebox", "minecraft:dispenser", "minecraft:dropper", "minecraft:sign",
    "minecraft:hanging_sign", "minecraft:mob_spawner", "minecraft:piston", "minecraft:brewing_stand",
    "minecraft:enchanting_table", "minecraft:end_portal", "minecraft:beacon", "minecraft:skull",
    "minecraft:daylight_detector", "minecraft:hopper", "minecraft:comparator", "minecraft:banner",
    "minecraft:structure_block", "minecraft:end_gateway", "minecraft:command_block", "minecraft:shulker_box",
    "minecraft:bed", "minecraft:conduit", "minecraft:barrel", "minecraft:smoker",
    "minecraft:blast_furnace", "minecraft:lectern", "minecraft:bell", "minecraft:jigsaw",
    "minecraft:campfire", "minecraft:beehive", "minecraft:sculk_sensor", "minecraft:calibrated_sculk_sensor",
    "minecraft:sculk_catalyst", "minecraft:sculk_shrieker", "minecraft:chiseled_bookshelf", "minecraft:brushable_block",
    "minecraft:decorated_pot", "minecraft:crafter", "minecraft:trial_spawner", "minecraft:vault",
];

const BLOCK_ENTITY_TYPE_NAME_TO_777: &[(&str, i32)] = &[
    ("banner", 20), ("barrel", 26), ("beacon", 15),
    ("beehive", 33), ("bell", 30), ("blast_furnace", 28),
    ("brewing_stand", 12), ("brushable_block", 40), ("calibrated_sculk_sensor", 35),
    ("campfire", 32), ("chest", 1), ("chiseled_bookshelf", 38),
    ("command_block", 23), ("comparator", 19), ("conduit", 25),
    ("copper_golem_statue", 47), ("crafter", 42), ("creaking_heart", 10),
    ("daylight_detector", 17), ("decorated_pot", 41), ("dispenser", 5),
    ("dropper", 6), ("enchanting_table", 13), ("end_gateway", 22),
    ("end_portal", 14), ("ender_chest", 3), ("furnace", 0),
    ("hanging_sign", 8), ("hopper", 18), ("jigsaw", 31),
    ("jukebox", 4), ("lectern", 29), ("mob_spawner", 9),
    ("piston", 11), ("potent_sulfur", 48), ("sculk_catalyst", 36),
    ("sculk_sensor", 34), ("sculk_shrieker", 37), ("shelf", 39),
    ("shulker_box", 24), ("sign", 7), ("skull", 16),
    ("smoker", 27), ("structure_block", 21), ("test_block", 45),
    ("test_instance_block", 46), ("trapped_chest", 2), ("trial_spawner", 43),
    ("vault", 44),
];

#[allow(dead_code)]
#[inline]
pub fn map_vanilla_block_entity_type_767_to_777(be_type_id: i32) -> Option<i32> {
    let mapped = lookup_run_i32(BLOCK_ENTITY_TYPE_RUNS_767_TO_777, be_type_id)?;
    Some(runtime_remap_static_777("block_entity_type", mapped))
}

#[allow(dead_code)]
#[inline]
pub fn vanilla_block_entity_type_name_to_777(name: &str) -> Option<i32> {
    let path = strip_minecraft_prefix(name)?;
    if let Some(id) = runtime_name_to_777("block_entity_type", path) {
        return Some(id);
    }
    lookup_name_i32(BLOCK_ENTITY_TYPE_NAME_TO_777, name)
}

#[allow(dead_code)]
#[inline]
pub fn vanilla_block_entity_type_767_name(be_type_id: i32) -> Option<&'static str> {
    lookup_name_767(BLOCK_ENTITY_NAMES_767, be_type_id)
}

#[allow(dead_code)]
pub fn vanilla_block_entity_type_name_to_767(name: &str) -> Option<i32> {
    let path = strip_minecraft_prefix(name)?;
    BLOCK_ENTITY_NAMES_767
        .iter()
        .position(|full| full.strip_prefix("minecraft:") == Some(path))
        .map(|i| i as i32)
}

// ---------------------------------------------------------------------------
// Particles (`minecraft:particle_type`: 109 in 767, 128 in 777)
// ---------------------------------------------------------------------------

const PARTICLE_RUNS_767_TO_777: &[(u32, u32, u32)] = &[
    (0, 4, 0), (4, 1, 11), (5, 29, 13), (34, 12, 47),
    (46, 63, 62),
];

const PARTICLE_NAMES_767: &[&str] = &[
    "minecraft:angry_villager", "minecraft:block", "minecraft:block_marker", "minecraft:bubble",
    "minecraft:cloud", "minecraft:crit", "minecraft:damage_indicator", "minecraft:dragon_breath",
    "minecraft:dripping_lava", "minecraft:falling_lava", "minecraft:landing_lava", "minecraft:dripping_water",
    "minecraft:falling_water", "minecraft:dust", "minecraft:dust_color_transition", "minecraft:effect",
    "minecraft:elder_guardian", "minecraft:enchanted_hit", "minecraft:enchant", "minecraft:end_rod",
    "minecraft:entity_effect", "minecraft:explosion_emitter", "minecraft:explosion", "minecraft:gust",
    "minecraft:small_gust", "minecraft:gust_emitter_large", "minecraft:gust_emitter_small", "minecraft:sonic_boom",
    "minecraft:falling_dust", "minecraft:firework", "minecraft:fishing", "minecraft:flame",
    "minecraft:infested", "minecraft:cherry_leaves", "minecraft:sculk_soul", "minecraft:sculk_charge",
    "minecraft:sculk_charge_pop", "minecraft:soul_fire_flame", "minecraft:soul", "minecraft:flash",
    "minecraft:happy_villager", "minecraft:composter", "minecraft:heart", "minecraft:instant_effect",
    "minecraft:item", "minecraft:vibration", "minecraft:item_slime", "minecraft:item_cobweb",
    "minecraft:item_snowball", "minecraft:large_smoke", "minecraft:lava", "minecraft:mycelium",
    "minecraft:note", "minecraft:poof", "minecraft:portal", "minecraft:rain",
    "minecraft:smoke", "minecraft:white_smoke", "minecraft:sneeze", "minecraft:spit",
    "minecraft:squid_ink", "minecraft:sweep_attack", "minecraft:totem_of_undying", "minecraft:underwater",
    "minecraft:splash", "minecraft:witch", "minecraft:bubble_pop", "minecraft:current_down",
    "minecraft:bubble_column_up", "minecraft:nautilus", "minecraft:dolphin", "minecraft:campfire_cosy_smoke",
    "minecraft:campfire_signal_smoke", "minecraft:dripping_honey", "minecraft:falling_honey", "minecraft:landing_honey",
    "minecraft:falling_nectar", "minecraft:falling_spore_blossom", "minecraft:ash", "minecraft:crimson_spore",
    "minecraft:warped_spore", "minecraft:spore_blossom_air", "minecraft:dripping_obsidian_tear", "minecraft:falling_obsidian_tear",
    "minecraft:landing_obsidian_tear", "minecraft:reverse_portal", "minecraft:white_ash", "minecraft:small_flame",
    "minecraft:snowflake", "minecraft:dripping_dripstone_lava", "minecraft:falling_dripstone_lava", "minecraft:dripping_dripstone_water",
    "minecraft:falling_dripstone_water", "minecraft:glow_squid_ink", "minecraft:glow", "minecraft:wax_on",
    "minecraft:wax_off", "minecraft:electric_spark", "minecraft:scrape", "minecraft:shriek",
    "minecraft:egg_crack", "minecraft:dust_plume", "minecraft:trial_spawner_detection", "minecraft:trial_spawner_detection_ominous",
    "minecraft:vault_connection", "minecraft:dust_pillar", "minecraft:ominous_spawning", "minecraft:raid_omen",
    "minecraft:trial_omen",
];

const PARTICLE_NAME_TO_777: &[(&str, i32)] = &[
    ("angry_villager", 0), ("ash", 94), ("block", 1),
    ("block_crumble", 125), ("block_marker", 2), ("bubble", 3),
    ("bubble_column_up", 84), ("bubble_pop", 82), ("campfire_cosy_smoke", 87),
    ("campfire_signal_smoke", 88), ("cherry_leaves", 41), ("cloud", 11),
    ("composter", 54), ("copper_fire_flame", 12), ("crimson_spore", 95),
    ("crit", 13), ("current_down", 83), ("damage_indicator", 14),
    ("dolphin", 86), ("dragon_breath", 15), ("dripping_dripstone_lava", 105),
    ("dripping_dripstone_water", 107), ("dripping_honey", 89), ("dripping_lava", 16),
    ("dripping_obsidian_tear", 98), ("dripping_water", 19), ("dust", 21),
    ("dust_color_transition", 22), ("dust_pillar", 121), ("dust_plume", 117),
    ("effect", 23), ("egg_crack", 116), ("elder_guardian", 24),
    ("electric_spark", 113), ("enchant", 26), ("enchanted_hit", 25),
    ("end_rod", 27), ("entity_effect", 28), ("explosion", 30),
    ("explosion_emitter", 29), ("falling_dripstone_lava", 106), ("falling_dripstone_water", 108),
    ("falling_dust", 36), ("falling_honey", 90), ("falling_lava", 17),
    ("falling_nectar", 92), ("falling_obsidian_tear", 99), ("falling_spore_blossom", 93),
    ("falling_water", 20), ("firefly", 126), ("firework", 37),
    ("fishing", 38), ("flame", 39), ("flash", 52),
    ("geyser", 7), ("geyser_base", 8), ("geyser_plume", 10),
    ("geyser_poof", 9), ("glow", 110), ("glow_squid_ink", 109),
    ("gust", 31), ("gust_emitter_large", 33), ("gust_emitter_small", 34),
    ("happy_villager", 53), ("heart", 55), ("infested", 40),
    ("instant_effect", 56), ("item", 57), ("item_cobweb", 63),
    ("item_slime", 62), ("item_snowball", 64), ("landing_honey", 91),
    ("landing_lava", 18), ("landing_obsidian_tear", 100), ("large_smoke", 65),
    ("lava", 66), ("mycelium", 67), ("nautilus", 85),
    ("note", 68), ("noxious_gas", 5), ("noxious_gas_cloud", 6),
    ("ominous_spawning", 122), ("orange_poplar_leaves", 44), ("pale_oak_leaves", 42),
    ("pause_mob_growth", 60), ("poof", 69), ("portal", 70),
    ("raid_omen", 123), ("rain", 71), ("red_poplar_leaves", 43),
    ("reset_mob_growth", 61), ("reverse_portal", 101), ("scrape", 114),
    ("sculk_charge", 48), ("sculk_charge_pop", 49), ("sculk_soul", 47),
    ("shriek", 115), ("small_flame", 103), ("small_gust", 32),
    ("smoke", 72), ("sneeze", 74), ("snowflake", 104),
    ("sonic_boom", 35), ("soul", 51), ("soul_fire_flame", 50),
    ("spit", 75), ("splash", 80), ("spore_blossom_air", 97),
    ("squid_ink", 76), ("sulfur_bubbles", 4), ("sulfur_cube_goo", 127),
    ("sweep_attack", 77), ("tinted_leaves", 46), ("totem_of_undying", 78),
    ("trail", 59), ("trial_omen", 124), ("trial_spawner_detection", 118),
    ("trial_spawner_detection_ominous", 119), ("underwater", 79), ("vault_connection", 120),
    ("vibration", 58), ("warped_spore", 96), ("wax_off", 112),
    ("wax_on", 111), ("white_ash", 102), ("white_smoke", 73),
    ("witch", 81), ("yellow_poplar_leaves", 45),
];

#[allow(dead_code)]
#[inline]
pub fn map_vanilla_particle_767_to_777(particle_id: i32) -> Option<i32> {
    let mapped = lookup_run_i32(PARTICLE_RUNS_767_TO_777, particle_id)?;
    Some(runtime_remap_static_777("particle_type", mapped))
}

#[allow(dead_code)]
#[inline]
pub fn vanilla_particle_name_767(particle_id: i32) -> Option<&'static str> {
    lookup_name_767(PARTICLE_NAMES_767, particle_id)
}

#[allow(dead_code)]
#[inline]
pub fn vanilla_particle_name_to_777(name: &str) -> Option<i32> {
    let path = strip_minecraft_prefix(name)?;
    if let Some(id) = runtime_name_to_777("particle_type", path) {
        return Some(id);
    }
    lookup_name_i32(PARTICLE_NAME_TO_777, name)
}

#[inline]
pub fn static_map_vanilla_particle_767_to_777(particle_id: i32) -> Option<i32> {
    lookup_run_i32(PARTICLE_RUNS_767_TO_777, particle_id)
}

#[inline]
pub fn static_vanilla_particle_name_to_777(name: &str) -> Option<i32> {
    lookup_name_i32(PARTICLE_NAME_TO_777, name)
}

// ---------------------------------------------------------------------------
// Sound events (`minecraft:sound_event`: 1611 in 767, 1991 in 777)
// ---------------------------------------------------------------------------

const SOUND_RUNS_767_TO_777: &[(u32, u32, u32)] = &[
    (0, 74, 0), (74, 4, 75), (78, 27, 81), (105, 105, 117),
    (210, 5, 223), (215, 6, 229), (221, 3, 236), (224, 1, 240),
    (225, 6, 243), (231, 19, 260), (250, 2, 288), (252, 2, 292),
    (254, 1, 290), (255, 1, 294), (256, 1, 291), (257, 2, 295),
    (259, 44, 306), (303, 1, 356), (304, 1, 358), (305, 1, 352),
    (306, 1, 357), (307, 1, 354), (308, 43, 362), (351, 2, 411),
    (353, 12, 437), (365, 1, 450), (366, 1, 452), (367, 1, 451),
    (368, 1, 449), (369, 1, 453), (370, 2, 458), (372, 13, 479),
    (385, 43, 497), (428, 5, 548), (433, 69, 554), (502, 3, 628),
    (505, 83, 632), (588, 29, 719), (618, 8, 748), (627, 1, 756),
    (628, 30, 759), (658, 31, 793), (689, 26, 828), (715, 1, 855),
    (716, 1, 857), (717, 1, 859), (718, 1, 861), (719, 1, 863),
    (720, 2, 865), (722, 2, 868), (724, 2, 871), (726, 20, 874),
    (746, 32, 899), (780, 13, 939), (793, 7, 953), (800, 74, 963),
    (874, 3, 1038), (877, 12, 1042), (889, 28, 1055), (917, 1, 1084),
    (918, 78, 1097), (996, 18, 1179), (1014, 11, 1198), (1025, 8, 1213),
    (1033, 13, 1223), (1046, 18, 1237), (1064, 8, 1257), (1072, 1, 1272),
    (1073, 1, 1274), (1074, 1, 1273), (1075, 2, 1265), (1077, 62, 1284),
    (1140, 32, 1346), (1172, 18, 1387), (1190, 41, 1406), (1231, 66, 1459),
    (1297, 77, 1536), (1374, 143, 1619), (1517, 32, 1763), (1549, 3, 1796),
    (1552, 3, 1807), (1556, 2, 1810), (1558, 2, 1803), (1560, 1, 1812),
    (1561, 32, 1849), (1593, 1, 1882), (1594, 3, 1884), (1597, 14, 1899),
];

const SOUND_NAMES_767: &[&str] = &[
    "minecraft:entity.allay.ambient_with_item", "minecraft:entity.allay.ambient_without_item", "minecraft:entity.allay.death",
    "minecraft:entity.allay.hurt", "minecraft:entity.allay.item_given", "minecraft:entity.allay.item_taken",
    "minecraft:entity.allay.item_thrown", "minecraft:ambient.cave", "minecraft:ambient.basalt_deltas.additions",
    "minecraft:ambient.basalt_deltas.loop", "minecraft:ambient.basalt_deltas.mood", "minecraft:ambient.crimson_forest.additions",
    "minecraft:ambient.crimson_forest.loop", "minecraft:ambient.crimson_forest.mood", "minecraft:ambient.nether_wastes.additions",
    "minecraft:ambient.nether_wastes.loop", "minecraft:ambient.nether_wastes.mood", "minecraft:ambient.soul_sand_valley.additions",
    "minecraft:ambient.soul_sand_valley.loop", "minecraft:ambient.soul_sand_valley.mood", "minecraft:ambient.warped_forest.additions",
    "minecraft:ambient.warped_forest.loop", "minecraft:ambient.warped_forest.mood", "minecraft:ambient.underwater.enter",
    "minecraft:ambient.underwater.exit", "minecraft:ambient.underwater.loop", "minecraft:ambient.underwater.loop.additions",
    "minecraft:ambient.underwater.loop.additions.rare", "minecraft:ambient.underwater.loop.additions.ultra_rare", "minecraft:block.amethyst_block.break",
    "minecraft:block.amethyst_block.chime", "minecraft:block.amethyst_block.fall", "minecraft:block.amethyst_block.hit",
    "minecraft:block.amethyst_block.place", "minecraft:block.amethyst_block.resonate", "minecraft:block.amethyst_block.step",
    "minecraft:block.amethyst_cluster.break", "minecraft:block.amethyst_cluster.fall", "minecraft:block.amethyst_cluster.hit",
    "minecraft:block.amethyst_cluster.place", "minecraft:block.amethyst_cluster.step", "minecraft:block.ancient_debris.break",
    "minecraft:block.ancient_debris.step", "minecraft:block.ancient_debris.place", "minecraft:block.ancient_debris.hit",
    "minecraft:block.ancient_debris.fall", "minecraft:block.anvil.break", "minecraft:block.anvil.destroy",
    "minecraft:block.anvil.fall", "minecraft:block.anvil.hit", "minecraft:block.anvil.land",
    "minecraft:block.anvil.place", "minecraft:block.anvil.step", "minecraft:block.anvil.use",
    "minecraft:entity.armadillo.eat", "minecraft:entity.armadillo.hurt", "minecraft:entity.armadillo.hurt_reduced",
    "minecraft:entity.armadillo.ambient", "minecraft:entity.armadillo.step", "minecraft:entity.armadillo.death",
    "minecraft:entity.armadillo.roll", "minecraft:entity.armadillo.land", "minecraft:entity.armadillo.scute_drop",
    "minecraft:entity.armadillo.unroll_finish", "minecraft:entity.armadillo.peek", "minecraft:entity.armadillo.unroll_start",
    "minecraft:entity.armadillo.brush", "minecraft:item.armor.equip_chain", "minecraft:item.armor.equip_diamond",
    "minecraft:item.armor.equip_elytra", "minecraft:item.armor.equip_generic", "minecraft:item.armor.equip_gold",
    "minecraft:item.armor.equip_iron", "minecraft:item.armor.equip_leather", "minecraft:item.armor.equip_netherite",
    "minecraft:item.armor.equip_turtle", "minecraft:item.armor.equip_wolf", "minecraft:item.armor.unequip_wolf",
    "minecraft:entity.armor_stand.break", "minecraft:entity.armor_stand.fall", "minecraft:entity.armor_stand.hit",
    "minecraft:entity.armor_stand.place", "minecraft:entity.arrow.hit", "minecraft:entity.arrow.hit_player",
    "minecraft:entity.arrow.shoot", "minecraft:item.axe.strip", "minecraft:item.axe.scrape",
    "minecraft:item.axe.wax_off", "minecraft:entity.axolotl.attack", "minecraft:entity.axolotl.death",
    "minecraft:entity.axolotl.hurt", "minecraft:entity.axolotl.idle_air", "minecraft:entity.axolotl.idle_water",
    "minecraft:entity.axolotl.splash", "minecraft:entity.axolotl.swim", "minecraft:block.azalea.break",
    "minecraft:block.azalea.fall", "minecraft:block.azalea.hit", "minecraft:block.azalea.place",
    "minecraft:block.azalea.step", "minecraft:block.azalea_leaves.break", "minecraft:block.azalea_leaves.fall",
    "minecraft:block.azalea_leaves.hit", "minecraft:block.azalea_leaves.place", "minecraft:block.azalea_leaves.step",
    "minecraft:block.bamboo.break", "minecraft:block.bamboo.fall", "minecraft:block.bamboo.hit",
    "minecraft:block.bamboo.place", "minecraft:block.bamboo.step", "minecraft:block.bamboo_sapling.break",
    "minecraft:block.bamboo_sapling.hit", "minecraft:block.bamboo_sapling.place", "minecraft:block.bamboo_wood.break",
    "minecraft:block.bamboo_wood.fall", "minecraft:block.bamboo_wood.hit", "minecraft:block.bamboo_wood.place",
    "minecraft:block.bamboo_wood.step", "minecraft:block.bamboo_wood_door.close", "minecraft:block.bamboo_wood_door.open",
    "minecraft:block.bamboo_wood_trapdoor.close", "minecraft:block.bamboo_wood_trapdoor.open", "minecraft:block.bamboo_wood_button.click_off",
    "minecraft:block.bamboo_wood_button.click_on", "minecraft:block.bamboo_wood_pressure_plate.click_off", "minecraft:block.bamboo_wood_pressure_plate.click_on",
    "minecraft:block.bamboo_wood_fence_gate.close", "minecraft:block.bamboo_wood_fence_gate.open", "minecraft:block.barrel.close",
    "minecraft:block.barrel.open", "minecraft:block.basalt.break", "minecraft:block.basalt.step",
    "minecraft:block.basalt.place", "minecraft:block.basalt.hit", "minecraft:block.basalt.fall",
    "minecraft:entity.bat.ambient", "minecraft:entity.bat.death", "minecraft:entity.bat.hurt",
    "minecraft:entity.bat.loop", "minecraft:entity.bat.takeoff", "minecraft:block.beacon.activate",
    "minecraft:block.beacon.ambient", "minecraft:block.beacon.deactivate", "minecraft:block.beacon.power_select",
    "minecraft:entity.bee.death", "minecraft:entity.bee.hurt", "minecraft:entity.bee.loop_aggressive",
    "minecraft:entity.bee.loop", "minecraft:entity.bee.sting", "minecraft:entity.bee.pollinate",
    "minecraft:block.beehive.drip", "minecraft:block.beehive.enter", "minecraft:block.beehive.exit",
    "minecraft:block.beehive.shear", "minecraft:block.beehive.work", "minecraft:block.bell.use",
    "minecraft:block.bell.resonate", "minecraft:block.big_dripleaf.break", "minecraft:block.big_dripleaf.fall",
    "minecraft:block.big_dripleaf.hit", "minecraft:block.big_dripleaf.place", "minecraft:block.big_dripleaf.step",
    "minecraft:entity.blaze.ambient", "minecraft:entity.blaze.burn", "minecraft:entity.blaze.death",
    "minecraft:entity.blaze.hurt", "minecraft:entity.blaze.shoot", "minecraft:entity.boat.paddle_land",
    "minecraft:entity.boat.paddle_water", "minecraft:entity.bogged.ambient", "minecraft:entity.bogged.death",
    "minecraft:entity.bogged.hurt", "minecraft:entity.bogged.shear", "minecraft:entity.bogged.step",
    "minecraft:block.bone_block.break", "minecraft:block.bone_block.fall", "minecraft:block.bone_block.hit",
    "minecraft:block.bone_block.place", "minecraft:block.bone_block.step", "minecraft:item.bone_meal.use",
    "minecraft:item.book.page_turn", "minecraft:item.book.put", "minecraft:block.blastfurnace.fire_crackle",
    "minecraft:item.bottle.empty", "minecraft:item.bottle.fill", "minecraft:item.bottle.fill_dragonbreath",
    "minecraft:entity.breeze.charge", "minecraft:entity.breeze.deflect", "minecraft:entity.breeze.inhale",
    "minecraft:entity.breeze.idle_ground", "minecraft:entity.breeze.idle_air", "minecraft:entity.breeze.shoot",
    "minecraft:entity.breeze.jump", "minecraft:entity.breeze.land", "minecraft:entity.breeze.slide",
    "minecraft:entity.breeze.death", "minecraft:entity.breeze.hurt", "minecraft:entity.breeze.whirl",
    "minecraft:entity.breeze.wind_burst", "minecraft:block.brewing_stand.brew", "minecraft:item.brush.brushing.generic",
    "minecraft:item.brush.brushing.sand", "minecraft:item.brush.brushing.gravel", "minecraft:item.brush.brushing.sand.complete",
    "minecraft:item.brush.brushing.gravel.complete", "minecraft:block.bubble_column.bubble_pop", "minecraft:block.bubble_column.upwards_ambient",
    "minecraft:block.bubble_column.upwards_inside", "minecraft:block.bubble_column.whirlpool_ambient", "minecraft:block.bubble_column.whirlpool_inside",
    "minecraft:item.bucket.empty", "minecraft:item.bucket.empty_axolotl", "minecraft:item.bucket.empty_fish",
    "minecraft:item.bucket.empty_lava", "minecraft:item.bucket.empty_powder_snow", "minecraft:item.bucket.empty_tadpole",
    "minecraft:item.bucket.fill", "minecraft:item.bucket.fill_axolotl", "minecraft:item.bucket.fill_fish",
    "minecraft:item.bucket.fill_lava", "minecraft:item.bucket.fill_powder_snow", "minecraft:item.bucket.fill_tadpole",
    "minecraft:item.bundle.drop_contents", "minecraft:item.bundle.insert", "minecraft:item.bundle.remove_one",
    "minecraft:block.cake.add_candle", "minecraft:block.calcite.break", "minecraft:block.calcite.step",
    "minecraft:block.calcite.place", "minecraft:block.calcite.hit", "minecraft:block.calcite.fall",
    "minecraft:entity.camel.ambient", "minecraft:entity.camel.dash", "minecraft:entity.camel.dash_ready",
    "minecraft:entity.camel.death", "minecraft:entity.camel.eat", "minecraft:entity.camel.hurt",
    "minecraft:entity.camel.saddle", "minecraft:entity.camel.sit", "minecraft:entity.camel.stand",
    "minecraft:entity.camel.step", "minecraft:entity.camel.step_sand", "minecraft:block.campfire.crackle",
    "minecraft:block.candle.ambient", "minecraft:block.candle.break", "minecraft:block.candle.extinguish",
    "minecraft:block.candle.fall", "minecraft:block.candle.hit", "minecraft:block.candle.place",
    "minecraft:block.candle.step", "minecraft:entity.cat.ambient", "minecraft:entity.cat.stray_ambient",
    "minecraft:entity.cat.death", "minecraft:entity.cat.eat", "minecraft:entity.cat.hiss",
    "minecraft:entity.cat.beg_for_food", "minecraft:entity.cat.hurt", "minecraft:entity.cat.purr",
    "minecraft:entity.cat.purreow", "minecraft:block.cave_vines.break", "minecraft:block.cave_vines.fall",
    "minecraft:block.cave_vines.hit", "minecraft:block.cave_vines.place", "minecraft:block.cave_vines.step",
    "minecraft:block.cave_vines.pick_berries", "minecraft:block.chain.break", "minecraft:block.chain.fall",
    "minecraft:block.chain.hit", "minecraft:block.chain.place", "minecraft:block.chain.step",
    "minecraft:block.cherry_wood.break", "minecraft:block.cherry_wood.fall", "minecraft:block.cherry_wood.hit",
    "minecraft:block.cherry_wood.place", "minecraft:block.cherry_wood.step", "minecraft:block.cherry_sapling.break",
    "minecraft:block.cherry_sapling.fall", "minecraft:block.cherry_sapling.hit", "minecraft:block.cherry_sapling.place",
    "minecraft:block.cherry_sapling.step", "minecraft:block.cherry_leaves.break", "minecraft:block.cherry_leaves.fall",
    "minecraft:block.cherry_leaves.hit", "minecraft:block.cherry_leaves.place", "minecraft:block.cherry_leaves.step",
    "minecraft:block.cherry_wood_hanging_sign.step", "minecraft:block.cherry_wood_hanging_sign.break", "minecraft:block.cherry_wood_hanging_sign.fall",
    "minecraft:block.cherry_wood_hanging_sign.hit", "minecraft:block.cherry_wood_hanging_sign.place", "minecraft:block.cherry_wood_door.close",
    "minecraft:block.cherry_wood_door.open", "minecraft:block.cherry_wood_trapdoor.close", "minecraft:block.cherry_wood_trapdoor.open",
    "minecraft:block.cherry_wood_button.click_off", "minecraft:block.cherry_wood_button.click_on", "minecraft:block.cherry_wood_pressure_plate.click_off",
    "minecraft:block.cherry_wood_pressure_plate.click_on", "minecraft:block.cherry_wood_fence_gate.close", "minecraft:block.cherry_wood_fence_gate.open",
    "minecraft:block.chest.close", "minecraft:block.chest.locked", "minecraft:block.chest.open",
    "minecraft:entity.chicken.ambient", "minecraft:entity.chicken.death", "minecraft:entity.chicken.egg",
    "minecraft:entity.chicken.hurt", "minecraft:entity.chicken.step", "minecraft:block.chiseled_bookshelf.break",
    "minecraft:block.chiseled_bookshelf.fall", "minecraft:block.chiseled_bookshelf.hit", "minecraft:block.chiseled_bookshelf.insert",
    "minecraft:block.chiseled_bookshelf.insert.enchanted", "minecraft:block.chiseled_bookshelf.step", "minecraft:block.chiseled_bookshelf.pickup",
    "minecraft:block.chiseled_bookshelf.pickup.enchanted", "minecraft:block.chiseled_bookshelf.place", "minecraft:block.chorus_flower.death",
    "minecraft:block.chorus_flower.grow", "minecraft:item.chorus_fruit.teleport", "minecraft:block.cobweb.break",
    "minecraft:block.cobweb.step", "minecraft:block.cobweb.place", "minecraft:block.cobweb.hit",
    "minecraft:block.cobweb.fall", "minecraft:entity.cod.ambient", "minecraft:entity.cod.death",
    "minecraft:entity.cod.flop", "minecraft:entity.cod.hurt", "minecraft:block.comparator.click",
    "minecraft:block.composter.empty", "minecraft:block.composter.fill", "minecraft:block.composter.fill_success",
    "minecraft:block.composter.ready", "minecraft:block.conduit.activate", "minecraft:block.conduit.ambient",
    "minecraft:block.conduit.ambient.short", "minecraft:block.conduit.attack.target", "minecraft:block.conduit.deactivate",
    "minecraft:block.copper_bulb.break", "minecraft:block.copper_bulb.step", "minecraft:block.copper_bulb.place",
    "minecraft:block.copper_bulb.hit", "minecraft:block.copper_bulb.fall", "minecraft:block.copper_bulb.turn_on",
    "minecraft:block.copper_bulb.turn_off", "minecraft:block.copper.break", "minecraft:block.copper.step",
    "minecraft:block.copper.place", "minecraft:block.copper.hit", "minecraft:block.copper.fall",
    "minecraft:block.copper_door.close", "minecraft:block.copper_door.open", "minecraft:block.copper_grate.break",
    "minecraft:block.copper_grate.step", "minecraft:block.copper_grate.place", "minecraft:block.copper_grate.hit",
    "minecraft:block.copper_grate.fall", "minecraft:block.copper_trapdoor.close", "minecraft:block.copper_trapdoor.open",
    "minecraft:block.coral_block.break", "minecraft:block.coral_block.fall", "minecraft:block.coral_block.hit",
    "minecraft:block.coral_block.place", "minecraft:block.coral_block.step", "minecraft:entity.cow.ambient",
    "minecraft:entity.cow.death", "minecraft:entity.cow.hurt", "minecraft:entity.cow.milk",
    "minecraft:entity.cow.step", "minecraft:block.crafter.craft", "minecraft:block.crafter.fail",
    "minecraft:entity.creeper.death", "minecraft:entity.creeper.hurt", "minecraft:entity.creeper.primed",
    "minecraft:block.crop.break", "minecraft:item.crop.plant", "minecraft:item.crossbow.hit",
    "minecraft:item.crossbow.loading_end", "minecraft:item.crossbow.loading_middle", "minecraft:item.crossbow.loading_start",
    "minecraft:item.crossbow.quick_charge_1", "minecraft:item.crossbow.quick_charge_2", "minecraft:item.crossbow.quick_charge_3",
    "minecraft:item.crossbow.shoot", "minecraft:block.decorated_pot.break", "minecraft:block.decorated_pot.fall",
    "minecraft:block.decorated_pot.hit", "minecraft:block.decorated_pot.insert", "minecraft:block.decorated_pot.insert_fail",
    "minecraft:block.decorated_pot.step", "minecraft:block.decorated_pot.place", "minecraft:block.decorated_pot.shatter",
    "minecraft:block.deepslate_bricks.break", "minecraft:block.deepslate_bricks.fall", "minecraft:block.deepslate_bricks.hit",
    "minecraft:block.deepslate_bricks.place", "minecraft:block.deepslate_bricks.step", "minecraft:block.deepslate.break",
    "minecraft:block.deepslate.fall", "minecraft:block.deepslate.hit", "minecraft:block.deepslate.place",
    "minecraft:block.deepslate.step", "minecraft:block.deepslate_tiles.break", "minecraft:block.deepslate_tiles.fall",
    "minecraft:block.deepslate_tiles.hit", "minecraft:block.deepslate_tiles.place", "minecraft:block.deepslate_tiles.step",
    "minecraft:block.dispenser.dispense", "minecraft:block.dispenser.fail", "minecraft:block.dispenser.launch",
    "minecraft:entity.dolphin.ambient", "minecraft:entity.dolphin.ambient_water", "minecraft:entity.dolphin.attack",
    "minecraft:entity.dolphin.death", "minecraft:entity.dolphin.eat", "minecraft:entity.dolphin.hurt",
    "minecraft:entity.dolphin.jump", "minecraft:entity.dolphin.play", "minecraft:entity.dolphin.splash",
    "minecraft:entity.dolphin.swim", "minecraft:entity.donkey.ambient", "minecraft:entity.donkey.angry",
    "minecraft:entity.donkey.chest", "minecraft:entity.donkey.death", "minecraft:entity.donkey.eat",
    "minecraft:entity.donkey.hurt", "minecraft:entity.donkey.jump", "minecraft:block.dripstone_block.break",
    "minecraft:block.dripstone_block.step", "minecraft:block.dripstone_block.place", "minecraft:block.dripstone_block.hit",
    "minecraft:block.dripstone_block.fall", "minecraft:block.pointed_dripstone.break", "minecraft:block.pointed_dripstone.step",
    "minecraft:block.pointed_dripstone.place", "minecraft:block.pointed_dripstone.hit", "minecraft:block.pointed_dripstone.fall",
    "minecraft:block.pointed_dripstone.land", "minecraft:block.pointed_dripstone.drip_lava", "minecraft:block.pointed_dripstone.drip_water",
    "minecraft:block.pointed_dripstone.drip_lava_into_cauldron", "minecraft:block.pointed_dripstone.drip_water_into_cauldron", "minecraft:block.big_dripleaf.tilt_down",
    "minecraft:block.big_dripleaf.tilt_up", "minecraft:entity.drowned.ambient", "minecraft:entity.drowned.ambient_water",
    "minecraft:entity.drowned.death", "minecraft:entity.drowned.death_water", "minecraft:entity.drowned.hurt",
    "minecraft:entity.drowned.hurt_water", "minecraft:entity.drowned.shoot", "minecraft:entity.drowned.step",
    "minecraft:entity.drowned.swim", "minecraft:item.dye.use", "minecraft:entity.egg.throw",
    "minecraft:entity.elder_guardian.ambient", "minecraft:entity.elder_guardian.ambient_land", "minecraft:entity.elder_guardian.curse",
    "minecraft:entity.elder_guardian.death", "minecraft:entity.elder_guardian.death_land", "minecraft:entity.elder_guardian.flop",
    "minecraft:entity.elder_guardian.hurt", "minecraft:entity.elder_guardian.hurt_land", "minecraft:item.elytra.flying",
    "minecraft:block.enchantment_table.use", "minecraft:block.ender_chest.close", "minecraft:block.ender_chest.open",
    "minecraft:entity.ender_dragon.ambient", "minecraft:entity.ender_dragon.death", "minecraft:entity.dragon_fireball.explode",
    "minecraft:entity.ender_dragon.flap", "minecraft:entity.ender_dragon.growl", "minecraft:entity.ender_dragon.hurt",
    "minecraft:entity.ender_dragon.shoot", "minecraft:entity.ender_eye.death", "minecraft:entity.ender_eye.launch",
    "minecraft:entity.enderman.ambient", "minecraft:entity.enderman.death", "minecraft:entity.enderman.hurt",
    "minecraft:entity.enderman.scream", "minecraft:entity.enderman.stare", "minecraft:entity.enderman.teleport",
    "minecraft:entity.endermite.ambient", "minecraft:entity.endermite.death", "minecraft:entity.endermite.hurt",
    "minecraft:entity.endermite.step", "minecraft:entity.ender_pearl.throw", "minecraft:block.end_gateway.spawn",
    "minecraft:block.end_portal_frame.fill", "minecraft:block.end_portal.spawn", "minecraft:entity.evoker.ambient",
    "minecraft:entity.evoker.cast_spell", "minecraft:entity.evoker.celebrate", "minecraft:entity.evoker.death",
    "minecraft:entity.evoker_fangs.attack", "minecraft:entity.evoker.hurt", "minecraft:entity.evoker.prepare_attack",
    "minecraft:entity.evoker.prepare_summon", "minecraft:entity.evoker.prepare_wololo", "minecraft:entity.experience_bottle.throw",
    "minecraft:entity.experience_orb.pickup", "minecraft:block.fence_gate.close", "minecraft:block.fence_gate.open",
    "minecraft:item.firecharge.use", "minecraft:entity.firework_rocket.blast", "minecraft:entity.firework_rocket.blast_far",
    "minecraft:entity.firework_rocket.large_blast", "minecraft:entity.firework_rocket.large_blast_far", "minecraft:entity.firework_rocket.launch",
    "minecraft:entity.firework_rocket.shoot", "minecraft:entity.firework_rocket.twinkle", "minecraft:entity.firework_rocket.twinkle_far",
    "minecraft:block.fire.ambient", "minecraft:block.fire.extinguish", "minecraft:entity.fish.swim",
    "minecraft:entity.fishing_bobber.retrieve", "minecraft:entity.fishing_bobber.splash", "minecraft:entity.fishing_bobber.throw",
    "minecraft:item.flintandsteel.use", "minecraft:block.flowering_azalea.break", "minecraft:block.flowering_azalea.fall",
    "minecraft:block.flowering_azalea.hit", "minecraft:block.flowering_azalea.place", "minecraft:block.flowering_azalea.step",
    "minecraft:entity.fox.aggro", "minecraft:entity.fox.ambient", "minecraft:entity.fox.bite",
    "minecraft:entity.fox.death", "minecraft:entity.fox.eat", "minecraft:entity.fox.hurt",
    "minecraft:entity.fox.screech", "minecraft:entity.fox.sleep", "minecraft:entity.fox.sniff",
    "minecraft:entity.fox.spit", "minecraft:entity.fox.teleport", "minecraft:block.suspicious_sand.break",
    "minecraft:block.suspicious_sand.step", "minecraft:block.suspicious_sand.place", "minecraft:block.suspicious_sand.hit",
    "minecraft:block.suspicious_sand.fall", "minecraft:block.suspicious_gravel.break", "minecraft:block.suspicious_gravel.step",
    "minecraft:block.suspicious_gravel.place", "minecraft:block.suspicious_gravel.hit", "minecraft:block.suspicious_gravel.fall",
    "minecraft:block.froglight.break", "minecraft:block.froglight.fall", "minecraft:block.froglight.hit",
    "minecraft:block.froglight.place", "minecraft:block.froglight.step", "minecraft:block.frogspawn.step",
    "minecraft:block.frogspawn.break", "minecraft:block.frogspawn.fall", "minecraft:block.frogspawn.hatch",
    "minecraft:block.frogspawn.hit", "minecraft:block.frogspawn.place", "minecraft:entity.frog.ambient",
    "minecraft:entity.frog.death", "minecraft:entity.frog.eat", "minecraft:entity.frog.hurt",
    "minecraft:entity.frog.lay_spawn", "minecraft:entity.frog.long_jump", "minecraft:entity.frog.step",
    "minecraft:entity.frog.tongue", "minecraft:block.roots.break", "minecraft:block.roots.step",
    "minecraft:block.roots.place", "minecraft:block.roots.hit", "minecraft:block.roots.fall",
    "minecraft:block.furnace.fire_crackle", "minecraft:entity.generic.big_fall", "minecraft:entity.generic.burn",
    "minecraft:entity.generic.death", "minecraft:entity.generic.drink", "minecraft:entity.generic.eat",
    "minecraft:entity.generic.explode", "minecraft:entity.generic.extinguish_fire", "minecraft:entity.generic.hurt",
    "minecraft:entity.generic.small_fall", "minecraft:entity.generic.splash", "minecraft:entity.generic.swim",
    "minecraft:entity.ghast.ambient", "minecraft:entity.ghast.death", "minecraft:entity.ghast.hurt",
    "minecraft:entity.ghast.scream", "minecraft:entity.ghast.shoot", "minecraft:entity.ghast.warn",
    "minecraft:block.gilded_blackstone.break", "minecraft:block.gilded_blackstone.fall", "minecraft:block.gilded_blackstone.hit",
    "minecraft:block.gilded_blackstone.place", "minecraft:block.gilded_blackstone.step", "minecraft:block.glass.break",
    "minecraft:block.glass.fall", "minecraft:block.glass.hit", "minecraft:block.glass.place",
    "minecraft:block.glass.step", "minecraft:item.glow_ink_sac.use", "minecraft:entity.glow_item_frame.add_item",
    "minecraft:entity.glow_item_frame.break", "minecraft:entity.glow_item_frame.place", "minecraft:entity.glow_item_frame.remove_item",
    "minecraft:entity.glow_item_frame.rotate_item", "minecraft:entity.glow_squid.ambient", "minecraft:entity.glow_squid.death",
    "minecraft:entity.glow_squid.hurt", "minecraft:entity.glow_squid.squirt", "minecraft:entity.goat.ambient",
    "minecraft:entity.goat.death", "minecraft:entity.goat.eat", "minecraft:entity.goat.hurt",
    "minecraft:entity.goat.long_jump", "minecraft:entity.goat.milk", "minecraft:entity.goat.prepare_ram",
    "minecraft:entity.goat.ram_impact", "minecraft:entity.goat.horn_break", "minecraft:item.goat_horn.play",
    "minecraft:entity.goat.screaming.ambient", "minecraft:entity.goat.screaming.death", "minecraft:entity.goat.screaming.eat",
    "minecraft:entity.goat.screaming.hurt", "minecraft:entity.goat.screaming.long_jump", "minecraft:entity.goat.screaming.milk",
    "minecraft:entity.goat.screaming.prepare_ram", "minecraft:entity.goat.screaming.ram_impact", "minecraft:entity.goat.screaming.horn_break",
    "minecraft:entity.goat.step", "minecraft:block.grass.break", "minecraft:block.grass.fall",
    "minecraft:block.grass.hit", "minecraft:block.grass.place", "minecraft:block.grass.step",
    "minecraft:block.gravel.break", "minecraft:block.gravel.fall", "minecraft:block.gravel.hit",
    "minecraft:block.gravel.place", "minecraft:block.gravel.step", "minecraft:block.grindstone.use",
    "minecraft:block.growing_plant.crop", "minecraft:entity.guardian.ambient", "minecraft:entity.guardian.ambient_land",
    "minecraft:entity.guardian.attack", "minecraft:entity.guardian.death", "minecraft:entity.guardian.death_land",
    "minecraft:entity.guardian.flop", "minecraft:entity.guardian.hurt", "minecraft:entity.guardian.hurt_land",
    "minecraft:block.hanging_roots.break", "minecraft:block.hanging_roots.fall", "minecraft:block.hanging_roots.hit",
    "minecraft:block.hanging_roots.place", "minecraft:block.hanging_roots.step", "minecraft:block.hanging_sign.step",
    "minecraft:block.hanging_sign.break", "minecraft:block.hanging_sign.fall", "minecraft:block.hanging_sign.hit",
    "minecraft:block.hanging_sign.place", "minecraft:block.heavy_core.break", "minecraft:block.heavy_core.fall",
    "minecraft:block.heavy_core.hit", "minecraft:block.heavy_core.place", "minecraft:block.heavy_core.step",
    "minecraft:block.nether_wood_hanging_sign.step", "minecraft:block.nether_wood_hanging_sign.break", "minecraft:block.nether_wood_hanging_sign.fall",
    "minecraft:block.nether_wood_hanging_sign.hit", "minecraft:block.nether_wood_hanging_sign.place", "minecraft:block.bamboo_wood_hanging_sign.step",
    "minecraft:block.bamboo_wood_hanging_sign.break", "minecraft:block.bamboo_wood_hanging_sign.fall", "minecraft:block.bamboo_wood_hanging_sign.hit",
    "minecraft:block.bamboo_wood_hanging_sign.place", "minecraft:block.trial_spawner.break", "minecraft:block.trial_spawner.step",
    "minecraft:block.trial_spawner.place", "minecraft:block.trial_spawner.hit", "minecraft:block.trial_spawner.fall",
    "minecraft:block.trial_spawner.spawn_mob", "minecraft:block.trial_spawner.about_to_spawn_item", "minecraft:block.trial_spawner.spawn_item",
    "minecraft:block.trial_spawner.spawn_item_begin", "minecraft:block.trial_spawner.detect_player", "minecraft:block.trial_spawner.ominous_activate",
    "minecraft:block.trial_spawner.ambient", "minecraft:block.trial_spawner.ambient_ominous", "minecraft:block.trial_spawner.open_shutter",
    "minecraft:block.trial_spawner.close_shutter", "minecraft:block.trial_spawner.eject_item", "minecraft:item.hoe.till",
    "minecraft:entity.hoglin.ambient", "minecraft:entity.hoglin.angry", "minecraft:entity.hoglin.attack",
    "minecraft:entity.hoglin.converted_to_zombified", "minecraft:entity.hoglin.death", "minecraft:entity.hoglin.hurt",
    "minecraft:entity.hoglin.retreat", "minecraft:entity.hoglin.step", "minecraft:block.honey_block.break",
    "minecraft:block.honey_block.fall", "minecraft:block.honey_block.hit", "minecraft:block.honey_block.place",
    "minecraft:block.honey_block.slide", "minecraft:block.honey_block.step", "minecraft:item.honeycomb.wax_on",
    "minecraft:item.honey_bottle.drink", "minecraft:item.goat_horn.sound.0", "minecraft:item.goat_horn.sound.1",
    "minecraft:item.goat_horn.sound.2", "minecraft:item.goat_horn.sound.3", "minecraft:item.goat_horn.sound.4",
    "minecraft:item.goat_horn.sound.5", "minecraft:item.goat_horn.sound.6", "minecraft:item.goat_horn.sound.7",
    "minecraft:entity.horse.ambient", "minecraft:entity.horse.angry", "minecraft:entity.horse.armor",
    "minecraft:entity.horse.breathe", "minecraft:entity.horse.death", "minecraft:entity.horse.eat",
    "minecraft:entity.horse.gallop", "minecraft:entity.horse.hurt", "minecraft:entity.horse.jump",
    "minecraft:entity.horse.land", "minecraft:entity.horse.saddle", "minecraft:entity.horse.step",
    "minecraft:entity.horse.step_wood", "minecraft:entity.hostile.big_fall", "minecraft:entity.hostile.death",
    "minecraft:entity.hostile.hurt", "minecraft:entity.hostile.small_fall", "minecraft:entity.hostile.splash",
    "minecraft:entity.hostile.swim", "minecraft:entity.husk.ambient", "minecraft:entity.husk.converted_to_zombie",
    "minecraft:entity.husk.death", "minecraft:entity.husk.hurt", "minecraft:entity.husk.step",
    "minecraft:entity.illusioner.ambient", "minecraft:entity.illusioner.cast_spell", "minecraft:entity.illusioner.death",
    "minecraft:entity.illusioner.hurt", "minecraft:entity.illusioner.mirror_move", "minecraft:entity.illusioner.prepare_blindness",
    "minecraft:entity.illusioner.prepare_mirror", "minecraft:item.ink_sac.use", "minecraft:block.iron_door.close",
    "minecraft:block.iron_door.open", "minecraft:entity.iron_golem.attack", "minecraft:entity.iron_golem.damage",
    "minecraft:entity.iron_golem.death", "minecraft:entity.iron_golem.hurt", "minecraft:entity.iron_golem.repair",
    "minecraft:entity.iron_golem.step", "minecraft:block.iron_trapdoor.close", "minecraft:block.iron_trapdoor.open",
    "minecraft:entity.item_frame.add_item", "minecraft:entity.item_frame.break", "minecraft:entity.item_frame.place",
    "minecraft:entity.item_frame.remove_item", "minecraft:entity.item_frame.rotate_item", "minecraft:entity.item.break",
    "minecraft:entity.item.pickup", "minecraft:block.ladder.break", "minecraft:block.ladder.fall",
    "minecraft:block.ladder.hit", "minecraft:block.ladder.place", "minecraft:block.ladder.step",
    "minecraft:block.lantern.break", "minecraft:block.lantern.fall", "minecraft:block.lantern.hit",
    "minecraft:block.lantern.place", "minecraft:block.lantern.step", "minecraft:block.large_amethyst_bud.break",
    "minecraft:block.large_amethyst_bud.place", "minecraft:block.lava.ambient", "minecraft:block.lava.extinguish",
    "minecraft:block.lava.pop", "minecraft:entity.leash_knot.break", "minecraft:entity.leash_knot.place",
    "minecraft:block.lever.click", "minecraft:entity.lightning_bolt.impact", "minecraft:entity.lightning_bolt.thunder",
    "minecraft:entity.lingering_potion.throw", "minecraft:entity.llama.ambient", "minecraft:entity.llama.angry",
    "minecraft:entity.llama.chest", "minecraft:entity.llama.death", "minecraft:entity.llama.eat",
    "minecraft:entity.llama.hurt", "minecraft:entity.llama.spit", "minecraft:entity.llama.step",
    "minecraft:entity.llama.swag", "minecraft:entity.magma_cube.death_small", "minecraft:block.lodestone.break",
    "minecraft:block.lodestone.step", "minecraft:block.lodestone.place", "minecraft:block.lodestone.hit",
    "minecraft:block.lodestone.fall", "minecraft:item.lodestone_compass.lock", "minecraft:item.mace.smash_air",
    "minecraft:item.mace.smash_ground", "minecraft:item.mace.smash_ground_heavy", "minecraft:entity.magma_cube.death",
    "minecraft:entity.magma_cube.hurt", "minecraft:entity.magma_cube.hurt_small", "minecraft:entity.magma_cube.jump",
    "minecraft:entity.magma_cube.squish", "minecraft:entity.magma_cube.squish_small", "minecraft:block.mangrove_roots.break",
    "minecraft:block.mangrove_roots.fall", "minecraft:block.mangrove_roots.hit", "minecraft:block.mangrove_roots.place",
    "minecraft:block.mangrove_roots.step", "minecraft:block.medium_amethyst_bud.break", "minecraft:block.medium_amethyst_bud.place",
    "minecraft:block.metal.break", "minecraft:block.metal.fall", "minecraft:block.metal.hit",
    "minecraft:block.metal.place", "minecraft:block.metal_pressure_plate.click_off", "minecraft:block.metal_pressure_plate.click_on",
    "minecraft:block.metal.step", "minecraft:entity.minecart.inside.underwater", "minecraft:entity.minecart.inside",
    "minecraft:entity.minecart.riding", "minecraft:entity.mooshroom.convert", "minecraft:entity.mooshroom.eat",
    "minecraft:entity.mooshroom.milk", "minecraft:entity.mooshroom.suspicious_milk", "minecraft:entity.mooshroom.shear",
    "minecraft:block.moss_carpet.break", "minecraft:block.moss_carpet.fall", "minecraft:block.moss_carpet.hit",
    "minecraft:block.moss_carpet.place", "minecraft:block.moss_carpet.step", "minecraft:block.pink_petals.break",
    "minecraft:block.pink_petals.fall", "minecraft:block.pink_petals.hit", "minecraft:block.pink_petals.place",
    "minecraft:block.pink_petals.step", "minecraft:block.moss.break", "minecraft:block.moss.fall",
    "minecraft:block.moss.hit", "minecraft:block.moss.place", "minecraft:block.moss.step",
    "minecraft:block.mud.break", "minecraft:block.mud.fall", "minecraft:block.mud.hit",
    "minecraft:block.mud.place", "minecraft:block.mud.step", "minecraft:block.mud_bricks.break",
    "minecraft:block.mud_bricks.fall", "minecraft:block.mud_bricks.hit", "minecraft:block.mud_bricks.place",
    "minecraft:block.mud_bricks.step", "minecraft:block.muddy_mangrove_roots.break", "minecraft:block.muddy_mangrove_roots.fall",
    "minecraft:block.muddy_mangrove_roots.hit", "minecraft:block.muddy_mangrove_roots.place", "minecraft:block.muddy_mangrove_roots.step",
    "minecraft:entity.mule.ambient", "minecraft:entity.mule.angry", "minecraft:entity.mule.chest",
    "minecraft:entity.mule.death", "minecraft:entity.mule.eat", "minecraft:entity.mule.hurt",
    "minecraft:entity.mule.jump", "minecraft:music.creative", "minecraft:music.credits",
    "minecraft:music_disc.5", "minecraft:music_disc.11", "minecraft:music_disc.13",
    "minecraft:music_disc.blocks", "minecraft:music_disc.cat", "minecraft:music_disc.chirp",
    "minecraft:music_disc.far", "minecraft:music_disc.mall", "minecraft:music_disc.mellohi",
    "minecraft:music_disc.pigstep", "minecraft:music_disc.stal", "minecraft:music_disc.strad",
    "minecraft:music_disc.wait", "minecraft:music_disc.ward", "minecraft:music_disc.otherside",
    "minecraft:music_disc.relic", "minecraft:music_disc.creator", "minecraft:music_disc.creator_music_box",
    "minecraft:music_disc.precipice", "minecraft:music.dragon", "minecraft:music.end",
    "minecraft:music.game", "minecraft:music.menu", "minecraft:music.nether.basalt_deltas",
    "minecraft:music.nether.crimson_forest", "minecraft:music.overworld.deep_dark", "minecraft:music.overworld.dripstone_caves",
    "minecraft:music.overworld.grove", "minecraft:music.overworld.jagged_peaks", "minecraft:music.overworld.lush_caves",
    "minecraft:music.overworld.swamp", "minecraft:music.overworld.forest", "minecraft:music.overworld.old_growth_taiga",
    "minecraft:music.overworld.meadow", "minecraft:music.overworld.cherry_grove", "minecraft:music.nether.nether_wastes",
    "minecraft:music.overworld.frozen_peaks", "minecraft:music.overworld.snowy_slopes", "minecraft:music.nether.soul_sand_valley",
    "minecraft:music.overworld.stony_peaks", "minecraft:music.nether.warped_forest", "minecraft:music.overworld.flower_forest",
    "minecraft:music.overworld.desert", "minecraft:music.overworld.badlands", "minecraft:music.overworld.jungle",
    "minecraft:music.overworld.sparse_jungle", "minecraft:music.overworld.bamboo_jungle", "minecraft:music.under_water",
    "minecraft:block.nether_bricks.break", "minecraft:block.nether_bricks.step", "minecraft:block.nether_bricks.place",
    "minecraft:block.nether_bricks.hit", "minecraft:block.nether_bricks.fall", "minecraft:block.nether_wart.break",
    "minecraft:item.nether_wart.plant", "minecraft:block.nether_wood.break", "minecraft:block.nether_wood.fall",
    "minecraft:block.nether_wood.hit", "minecraft:block.nether_wood.place", "minecraft:block.nether_wood.step",
    "minecraft:block.nether_wood_door.close", "minecraft:block.nether_wood_door.open", "minecraft:block.nether_wood_trapdoor.close",
    "minecraft:block.nether_wood_trapdoor.open", "minecraft:block.nether_wood_button.click_off", "minecraft:block.nether_wood_button.click_on",
    "minecraft:block.nether_wood_pressure_plate.click_off", "minecraft:block.nether_wood_pressure_plate.click_on", "minecraft:block.nether_wood_fence_gate.close",
    "minecraft:block.nether_wood_fence_gate.open", "minecraft:intentionally_empty", "minecraft:block.packed_mud.break",
    "minecraft:block.packed_mud.fall", "minecraft:block.packed_mud.hit", "minecraft:block.packed_mud.place",
    "minecraft:block.packed_mud.step", "minecraft:block.stem.break", "minecraft:block.stem.step",
    "minecraft:block.stem.place", "minecraft:block.stem.hit", "minecraft:block.stem.fall",
    "minecraft:block.nylium.break", "minecraft:block.nylium.step", "minecraft:block.nylium.place",
    "minecraft:block.nylium.hit", "minecraft:block.nylium.fall", "minecraft:block.nether_sprouts.break",
    "minecraft:block.nether_sprouts.step", "minecraft:block.nether_sprouts.place", "minecraft:block.nether_sprouts.hit",
    "minecraft:block.nether_sprouts.fall", "minecraft:block.fungus.break", "minecraft:block.fungus.step",
    "minecraft:block.fungus.place", "minecraft:block.fungus.hit", "minecraft:block.fungus.fall",
    "minecraft:block.weeping_vines.break", "minecraft:block.weeping_vines.step", "minecraft:block.weeping_vines.place",
    "minecraft:block.weeping_vines.hit", "minecraft:block.weeping_vines.fall", "minecraft:block.wart_block.break",
    "minecraft:block.wart_block.step", "minecraft:block.wart_block.place", "minecraft:block.wart_block.hit",
    "minecraft:block.wart_block.fall", "minecraft:block.netherite_block.break", "minecraft:block.netherite_block.step",
    "minecraft:block.netherite_block.place", "minecraft:block.netherite_block.hit", "minecraft:block.netherite_block.fall",
    "minecraft:block.netherrack.break", "minecraft:block.netherrack.step", "minecraft:block.netherrack.place",
    "minecraft:block.netherrack.hit", "minecraft:block.netherrack.fall", "minecraft:block.note_block.basedrum",
    "minecraft:block.note_block.bass", "minecraft:block.note_block.bell", "minecraft:block.note_block.chime",
    "minecraft:block.note_block.flute", "minecraft:block.note_block.guitar", "minecraft:block.note_block.harp",
    "minecraft:block.note_block.hat", "minecraft:block.note_block.pling", "minecraft:block.note_block.snare",
    "minecraft:block.note_block.xylophone", "minecraft:block.note_block.iron_xylophone", "minecraft:block.note_block.cow_bell",
    "minecraft:block.note_block.didgeridoo", "minecraft:block.note_block.bit", "minecraft:block.note_block.banjo",
    "minecraft:block.note_block.imitate.zombie", "minecraft:block.note_block.imitate.skeleton", "minecraft:block.note_block.imitate.creeper",
    "minecraft:block.note_block.imitate.ender_dragon", "minecraft:block.note_block.imitate.wither_skeleton", "minecraft:block.note_block.imitate.piglin",
    "minecraft:entity.ocelot.hurt", "minecraft:entity.ocelot.ambient", "minecraft:entity.ocelot.death",
    "minecraft:item.ominous_bottle.dispose", "minecraft:entity.painting.break", "minecraft:entity.painting.place",
    "minecraft:entity.panda.pre_sneeze", "minecraft:entity.panda.sneeze", "minecraft:entity.panda.ambient",
    "minecraft:entity.panda.death", "minecraft:entity.panda.eat", "minecraft:entity.panda.step",
    "minecraft:entity.panda.cant_breed", "minecraft:entity.panda.aggressive_ambient", "minecraft:entity.panda.worried_ambient",
    "minecraft:entity.panda.hurt", "minecraft:entity.panda.bite", "minecraft:entity.parrot.ambient",
    "minecraft:entity.parrot.death", "minecraft:entity.parrot.eat", "minecraft:entity.parrot.fly",
    "minecraft:entity.parrot.hurt", "minecraft:entity.parrot.imitate.blaze", "minecraft:entity.parrot.imitate.bogged",
    "minecraft:entity.parrot.imitate.breeze", "minecraft:entity.parrot.imitate.creeper", "minecraft:entity.parrot.imitate.drowned",
    "minecraft:entity.parrot.imitate.elder_guardian", "minecraft:entity.parrot.imitate.ender_dragon", "minecraft:entity.parrot.imitate.endermite",
    "minecraft:entity.parrot.imitate.evoker", "minecraft:entity.parrot.imitate.ghast", "minecraft:entity.parrot.imitate.guardian",
    "minecraft:entity.parrot.imitate.hoglin", "minecraft:entity.parrot.imitate.husk", "minecraft:entity.parrot.imitate.illusioner",
    "minecraft:entity.parrot.imitate.magma_cube", "minecraft:entity.parrot.imitate.phantom", "minecraft:entity.parrot.imitate.piglin",
    "minecraft:entity.parrot.imitate.piglin_brute", "minecraft:entity.parrot.imitate.pillager", "minecraft:entity.parrot.imitate.ravager",
    "minecraft:entity.parrot.imitate.shulker", "minecraft:entity.parrot.imitate.silverfish", "minecraft:entity.parrot.imitate.skeleton",
    "minecraft:entity.parrot.imitate.slime", "minecraft:entity.parrot.imitate.spider", "minecraft:entity.parrot.imitate.stray",
    "minecraft:entity.parrot.imitate.vex", "minecraft:entity.parrot.imitate.vindicator", "minecraft:entity.parrot.imitate.warden",
    "minecraft:entity.parrot.imitate.witch", "minecraft:entity.parrot.imitate.wither", "minecraft:entity.parrot.imitate.wither_skeleton",
    "minecraft:entity.parrot.imitate.zoglin", "minecraft:entity.parrot.imitate.zombie", "minecraft:entity.parrot.imitate.zombie_villager",
    "minecraft:entity.parrot.step", "minecraft:entity.phantom.ambient", "minecraft:entity.phantom.bite",
    "minecraft:entity.phantom.death", "minecraft:entity.phantom.flap", "minecraft:entity.phantom.hurt",
    "minecraft:entity.phantom.swoop", "minecraft:entity.pig.ambient", "minecraft:entity.pig.death",
    "minecraft:entity.pig.hurt", "minecraft:entity.pig.saddle", "minecraft:entity.pig.step",
    "minecraft:entity.piglin.admiring_item", "minecraft:entity.piglin.ambient", "minecraft:entity.piglin.angry",
    "minecraft:entity.piglin.celebrate", "minecraft:entity.piglin.death", "minecraft:entity.piglin.jealous",
    "minecraft:entity.piglin.hurt", "minecraft:entity.piglin.retreat", "minecraft:entity.piglin.step",
    "minecraft:entity.piglin.converted_to_zombified", "minecraft:entity.piglin_brute.ambient", "minecraft:entity.piglin_brute.angry",
    "minecraft:entity.piglin_brute.death", "minecraft:entity.piglin_brute.hurt", "minecraft:entity.piglin_brute.step",
    "minecraft:entity.piglin_brute.converted_to_zombified", "minecraft:entity.pillager.ambient", "minecraft:entity.pillager.celebrate",
    "minecraft:entity.pillager.death", "minecraft:entity.pillager.hurt", "minecraft:block.piston.contract",
    "minecraft:block.piston.extend", "minecraft:entity.player.attack.crit", "minecraft:entity.player.attack.knockback",
    "minecraft:entity.player.attack.nodamage", "minecraft:entity.player.attack.strong", "minecraft:entity.player.attack.sweep",
    "minecraft:entity.player.attack.weak", "minecraft:entity.player.big_fall", "minecraft:entity.player.breath",
    "minecraft:entity.player.burp", "minecraft:entity.player.death", "minecraft:entity.player.hurt",
    "minecraft:entity.player.hurt_drown", "minecraft:entity.player.hurt_freeze", "minecraft:entity.player.hurt_on_fire",
    "minecraft:entity.player.hurt_sweet_berry_bush", "minecraft:entity.player.levelup", "minecraft:entity.player.small_fall",
    "minecraft:entity.player.splash", "minecraft:entity.player.splash.high_speed", "minecraft:entity.player.swim",
    "minecraft:entity.player.teleport", "minecraft:entity.polar_bear.ambient", "minecraft:entity.polar_bear.ambient_baby",
    "minecraft:entity.polar_bear.death", "minecraft:entity.polar_bear.hurt", "minecraft:entity.polar_bear.step",
    "minecraft:entity.polar_bear.warning", "minecraft:block.polished_deepslate.break", "minecraft:block.polished_deepslate.fall",
    "minecraft:block.polished_deepslate.hit", "minecraft:block.polished_deepslate.place", "minecraft:block.polished_deepslate.step",
    "minecraft:block.portal.ambient", "minecraft:block.portal.travel", "minecraft:block.portal.trigger",
    "minecraft:block.powder_snow.break", "minecraft:block.powder_snow.fall", "minecraft:block.powder_snow.hit",
    "minecraft:block.powder_snow.place", "minecraft:block.powder_snow.step", "minecraft:entity.puffer_fish.ambient",
    "minecraft:entity.puffer_fish.blow_out", "minecraft:entity.puffer_fish.blow_up", "minecraft:entity.puffer_fish.death",
    "minecraft:entity.puffer_fish.flop", "minecraft:entity.puffer_fish.hurt", "minecraft:entity.puffer_fish.sting",
    "minecraft:block.pumpkin.carve", "minecraft:entity.rabbit.ambient", "minecraft:entity.rabbit.attack",
    "minecraft:entity.rabbit.death", "minecraft:entity.rabbit.hurt", "minecraft:entity.rabbit.jump",
    "minecraft:event.raid.horn", "minecraft:entity.ravager.ambient", "minecraft:entity.ravager.attack",
    "minecraft:entity.ravager.celebrate", "minecraft:entity.ravager.death", "minecraft:entity.ravager.hurt",
    "minecraft:entity.ravager.step", "minecraft:entity.ravager.stunned", "minecraft:entity.ravager.roar",
    "minecraft:block.nether_gold_ore.break", "minecraft:block.nether_gold_ore.fall", "minecraft:block.nether_gold_ore.hit",
    "minecraft:block.nether_gold_ore.place", "minecraft:block.nether_gold_ore.step", "minecraft:block.nether_ore.break",
    "minecraft:block.nether_ore.fall", "minecraft:block.nether_ore.hit", "minecraft:block.nether_ore.place",
    "minecraft:block.nether_ore.step", "minecraft:block.redstone_torch.burnout", "minecraft:block.respawn_anchor.ambient",
    "minecraft:block.respawn_anchor.charge", "minecraft:block.respawn_anchor.deplete", "minecraft:block.respawn_anchor.set_spawn",
    "minecraft:block.rooted_dirt.break", "minecraft:block.rooted_dirt.fall", "minecraft:block.rooted_dirt.hit",
    "minecraft:block.rooted_dirt.place", "minecraft:block.rooted_dirt.step", "minecraft:entity.salmon.ambient",
    "minecraft:entity.salmon.death", "minecraft:entity.salmon.flop", "minecraft:entity.salmon.hurt",
    "minecraft:block.sand.break", "minecraft:block.sand.fall", "minecraft:block.sand.hit",
    "minecraft:block.sand.place", "minecraft:block.sand.step", "minecraft:block.scaffolding.break",
    "minecraft:block.scaffolding.fall", "minecraft:block.scaffolding.hit", "minecraft:block.scaffolding.place",
    "minecraft:block.scaffolding.step", "minecraft:block.sculk.spread", "minecraft:block.sculk.charge",
    "minecraft:block.sculk.break", "minecraft:block.sculk.fall", "minecraft:block.sculk.hit",
    "minecraft:block.sculk.place", "minecraft:block.sculk.step", "minecraft:block.sculk_catalyst.bloom",
    "minecraft:block.sculk_catalyst.break", "minecraft:block.sculk_catalyst.fall", "minecraft:block.sculk_catalyst.hit",
    "minecraft:block.sculk_catalyst.place", "minecraft:block.sculk_catalyst.step", "minecraft:block.sculk_sensor.clicking",
    "minecraft:block.sculk_sensor.clicking_stop", "minecraft:block.sculk_sensor.break", "minecraft:block.sculk_sensor.fall",
    "minecraft:block.sculk_sensor.hit", "minecraft:block.sculk_sensor.place", "minecraft:block.sculk_sensor.step",
    "minecraft:block.sculk_shrieker.break", "minecraft:block.sculk_shrieker.fall", "minecraft:block.sculk_shrieker.hit",
    "minecraft:block.sculk_shrieker.place", "minecraft:block.sculk_shrieker.shriek", "minecraft:block.sculk_shrieker.step",
    "minecraft:block.sculk_vein.break", "minecraft:block.sculk_vein.fall", "minecraft:block.sculk_vein.hit",
    "minecraft:block.sculk_vein.place", "minecraft:block.sculk_vein.step", "minecraft:entity.sheep.ambient",
    "minecraft:entity.sheep.death", "minecraft:entity.sheep.hurt", "minecraft:entity.sheep.shear",
    "minecraft:entity.sheep.step", "minecraft:item.shield.block", "minecraft:item.shield.break",
    "minecraft:block.shroomlight.break", "minecraft:block.shroomlight.step", "minecraft:block.shroomlight.place",
    "minecraft:block.shroomlight.hit", "minecraft:block.shroomlight.fall", "minecraft:item.shovel.flatten",
    "minecraft:entity.shulker.ambient", "minecraft:block.shulker_box.close", "minecraft:block.shulker_box.open",
    "minecraft:entity.shulker_bullet.hit", "minecraft:entity.shulker_bullet.hurt", "minecraft:entity.shulker.close",
    "minecraft:entity.shulker.death", "minecraft:entity.shulker.hurt", "minecraft:entity.shulker.hurt_closed",
    "minecraft:entity.shulker.open", "minecraft:entity.shulker.shoot", "minecraft:entity.shulker.teleport",
    "minecraft:entity.silverfish.ambient", "minecraft:entity.silverfish.death", "minecraft:entity.silverfish.hurt",
    "minecraft:entity.silverfish.step", "minecraft:entity.skeleton.ambient", "minecraft:entity.skeleton.converted_to_stray",
    "minecraft:entity.skeleton.death", "minecraft:entity.skeleton_horse.ambient", "minecraft:entity.skeleton_horse.death",
    "minecraft:entity.skeleton_horse.hurt", "minecraft:entity.skeleton_horse.swim", "minecraft:entity.skeleton_horse.ambient_water",
    "minecraft:entity.skeleton_horse.gallop_water", "minecraft:entity.skeleton_horse.jump_water", "minecraft:entity.skeleton_horse.step_water",
    "minecraft:entity.skeleton.hurt", "minecraft:entity.skeleton.shoot", "minecraft:entity.skeleton.step",
    "minecraft:entity.slime.attack", "minecraft:entity.slime.death", "minecraft:entity.slime.hurt",
    "minecraft:entity.slime.jump", "minecraft:entity.slime.squish", "minecraft:block.slime_block.break",
    "minecraft:block.slime_block.fall", "minecraft:block.slime_block.hit", "minecraft:block.slime_block.place",
    "minecraft:block.slime_block.step", "minecraft:block.small_amethyst_bud.break", "minecraft:block.small_amethyst_bud.place",
    "minecraft:block.small_dripleaf.break", "minecraft:block.small_dripleaf.fall", "minecraft:block.small_dripleaf.hit",
    "minecraft:block.small_dripleaf.place", "minecraft:block.small_dripleaf.step", "minecraft:block.soul_sand.break",
    "minecraft:block.soul_sand.step", "minecraft:block.soul_sand.place", "minecraft:block.soul_sand.hit",
    "minecraft:block.soul_sand.fall", "minecraft:block.soul_soil.break", "minecraft:block.soul_soil.step",
    "minecraft:block.soul_soil.place", "minecraft:block.soul_soil.hit", "minecraft:block.soul_soil.fall",
    "minecraft:particle.soul_escape", "minecraft:block.spore_blossom.break", "minecraft:block.spore_blossom.fall",
    "minecraft:block.spore_blossom.hit", "minecraft:block.spore_blossom.place", "minecraft:block.spore_blossom.step",
    "minecraft:entity.strider.ambient", "minecraft:entity.strider.happy", "minecraft:entity.strider.retreat",
    "minecraft:entity.strider.death", "minecraft:entity.strider.hurt", "minecraft:entity.strider.step",
    "minecraft:entity.strider.step_lava", "minecraft:entity.strider.eat", "minecraft:entity.strider.saddle",
    "minecraft:entity.slime.death_small", "minecraft:entity.slime.hurt_small", "minecraft:entity.slime.jump_small",
    "minecraft:entity.slime.squish_small", "minecraft:block.smithing_table.use", "minecraft:block.smoker.smoke",
    "minecraft:entity.sniffer.step", "minecraft:entity.sniffer.eat", "minecraft:entity.sniffer.idle",
    "minecraft:entity.sniffer.hurt", "minecraft:entity.sniffer.death", "minecraft:entity.sniffer.drop_seed",
    "minecraft:entity.sniffer.scenting", "minecraft:entity.sniffer.sniffing", "minecraft:entity.sniffer.searching",
    "minecraft:entity.sniffer.digging", "minecraft:entity.sniffer.digging_stop", "minecraft:entity.sniffer.happy",
    "minecraft:block.sniffer_egg.plop", "minecraft:block.sniffer_egg.crack", "minecraft:block.sniffer_egg.hatch",
    "minecraft:entity.snowball.throw", "minecraft:block.snow.break", "minecraft:block.snow.fall",
    "minecraft:entity.snow_golem.ambient", "minecraft:entity.snow_golem.death", "minecraft:entity.snow_golem.hurt",
    "minecraft:entity.snow_golem.shoot", "minecraft:entity.snow_golem.shear", "minecraft:block.snow.hit",
    "minecraft:block.snow.place", "minecraft:block.snow.step", "minecraft:entity.spider.ambient",
    "minecraft:entity.spider.death", "minecraft:entity.spider.hurt", "minecraft:entity.spider.step",
    "minecraft:entity.splash_potion.break", "minecraft:entity.splash_potion.throw", "minecraft:block.sponge.break",
    "minecraft:block.sponge.fall", "minecraft:block.sponge.hit", "minecraft:block.sponge.place",
    "minecraft:block.sponge.step", "minecraft:block.sponge.absorb", "minecraft:item.spyglass.use",
    "minecraft:item.spyglass.stop_using", "minecraft:entity.squid.ambient", "minecraft:entity.squid.death",
    "minecraft:entity.squid.hurt", "minecraft:entity.squid.squirt", "minecraft:block.stone.break",
    "minecraft:block.stone_button.click_off", "minecraft:block.stone_button.click_on", "minecraft:block.stone.fall",
    "minecraft:block.stone.hit", "minecraft:block.stone.place", "minecraft:block.stone_pressure_plate.click_off",
    "minecraft:block.stone_pressure_plate.click_on", "minecraft:block.stone.step", "minecraft:entity.stray.ambient",
    "minecraft:entity.stray.death", "minecraft:entity.stray.hurt", "minecraft:entity.stray.step",
    "minecraft:block.sweet_berry_bush.break", "minecraft:block.sweet_berry_bush.place", "minecraft:block.sweet_berry_bush.pick_berries",
    "minecraft:entity.tadpole.death", "minecraft:entity.tadpole.flop", "minecraft:entity.tadpole.grow_up",
    "minecraft:entity.tadpole.hurt", "minecraft:enchant.thorns.hit", "minecraft:entity.tnt.primed",
    "minecraft:item.totem.use", "minecraft:item.trident.hit", "minecraft:item.trident.hit_ground",
    "minecraft:item.trident.return", "minecraft:item.trident.riptide_1", "minecraft:item.trident.riptide_2",
    "minecraft:item.trident.riptide_3", "minecraft:item.trident.throw", "minecraft:item.trident.thunder",
    "minecraft:block.tripwire.attach", "minecraft:block.tripwire.click_off", "minecraft:block.tripwire.click_on",
    "minecraft:block.tripwire.detach", "minecraft:entity.tropical_fish.ambient", "minecraft:entity.tropical_fish.death",
    "minecraft:entity.tropical_fish.flop", "minecraft:entity.tropical_fish.hurt", "minecraft:block.tuff.break",
    "minecraft:block.tuff.step", "minecraft:block.tuff.place", "minecraft:block.tuff.hit",
    "minecraft:block.tuff.fall", "minecraft:block.tuff_bricks.break", "minecraft:block.tuff_bricks.fall",
    "minecraft:block.tuff_bricks.hit", "minecraft:block.tuff_bricks.place", "minecraft:block.tuff_bricks.step",
    "minecraft:block.polished_tuff.break", "minecraft:block.polished_tuff.fall", "minecraft:block.polished_tuff.hit",
    "minecraft:block.polished_tuff.place", "minecraft:block.polished_tuff.step", "minecraft:entity.turtle.ambient_land",
    "minecraft:entity.turtle.death", "minecraft:entity.turtle.death_baby", "minecraft:entity.turtle.egg_break",
    "minecraft:entity.turtle.egg_crack", "minecraft:entity.turtle.egg_hatch", "minecraft:entity.turtle.hurt",
    "minecraft:entity.turtle.hurt_baby", "minecraft:entity.turtle.lay_egg", "minecraft:entity.turtle.shamble",
    "minecraft:entity.turtle.shamble_baby", "minecraft:entity.turtle.swim", "minecraft:ui.button.click",
    "minecraft:ui.loom.select_pattern", "minecraft:ui.loom.take_result", "minecraft:ui.cartography_table.take_result",
    "minecraft:ui.stonecutter.take_result", "minecraft:ui.stonecutter.select_recipe", "minecraft:ui.toast.challenge_complete",
    "minecraft:ui.toast.in", "minecraft:ui.toast.out", "minecraft:block.vault.activate",
    "minecraft:block.vault.ambient", "minecraft:block.vault.break", "minecraft:block.vault.close_shutter",
    "minecraft:block.vault.deactivate", "minecraft:block.vault.eject_item", "minecraft:block.vault.reject_rewarded_player",
    "minecraft:block.vault.fall", "minecraft:block.vault.hit", "minecraft:block.vault.insert_item",
    "minecraft:block.vault.insert_item_fail", "minecraft:block.vault.open_shutter", "minecraft:block.vault.place",
    "minecraft:block.vault.step", "minecraft:entity.vex.ambient", "minecraft:entity.vex.charge",
    "minecraft:entity.vex.death", "minecraft:entity.vex.hurt", "minecraft:entity.villager.ambient",
    "minecraft:entity.villager.celebrate", "minecraft:entity.villager.death", "minecraft:entity.villager.hurt",
    "minecraft:entity.villager.no", "minecraft:entity.villager.trade", "minecraft:entity.villager.yes",
    "minecraft:entity.villager.work_armorer", "minecraft:entity.villager.work_butcher", "minecraft:entity.villager.work_cartographer",
    "minecraft:entity.villager.work_cleric", "minecraft:entity.villager.work_farmer", "minecraft:entity.villager.work_fisherman",
    "minecraft:entity.villager.work_fletcher", "minecraft:entity.villager.work_leatherworker", "minecraft:entity.villager.work_librarian",
    "minecraft:entity.villager.work_mason", "minecraft:entity.villager.work_shepherd", "minecraft:entity.villager.work_toolsmith",
    "minecraft:entity.villager.work_weaponsmith", "minecraft:entity.vindicator.ambient", "minecraft:entity.vindicator.celebrate",
    "minecraft:entity.vindicator.death", "minecraft:entity.vindicator.hurt", "minecraft:block.vine.break",
    "minecraft:block.vine.fall", "minecraft:block.vine.hit", "minecraft:block.vine.place",
    "minecraft:block.vine.step", "minecraft:block.lily_pad.place", "minecraft:entity.wandering_trader.ambient",
    "minecraft:entity.wandering_trader.death", "minecraft:entity.wandering_trader.disappeared", "minecraft:entity.wandering_trader.drink_milk",
    "minecraft:entity.wandering_trader.drink_potion", "minecraft:entity.wandering_trader.hurt", "minecraft:entity.wandering_trader.no",
    "minecraft:entity.wandering_trader.reappeared", "minecraft:entity.wandering_trader.trade", "minecraft:entity.wandering_trader.yes",
    "minecraft:entity.warden.agitated", "minecraft:entity.warden.ambient", "minecraft:entity.warden.angry",
    "minecraft:entity.warden.attack_impact", "minecraft:entity.warden.death", "minecraft:entity.warden.dig",
    "minecraft:entity.warden.emerge", "minecraft:entity.warden.heartbeat", "minecraft:entity.warden.hurt",
    "minecraft:entity.warden.listening", "minecraft:entity.warden.listening_angry", "minecraft:entity.warden.nearby_close",
    "minecraft:entity.warden.nearby_closer", "minecraft:entity.warden.nearby_closest", "minecraft:entity.warden.roar",
    "minecraft:entity.warden.sniff", "minecraft:entity.warden.sonic_boom", "minecraft:entity.warden.sonic_charge",
    "minecraft:entity.warden.step", "minecraft:entity.warden.tendril_clicks", "minecraft:block.hanging_sign.waxed_interact_fail",
    "minecraft:block.sign.waxed_interact_fail", "minecraft:block.water.ambient", "minecraft:weather.rain",
    "minecraft:weather.rain.above", "minecraft:block.wet_grass.break", "minecraft:block.wet_grass.fall",
    "minecraft:block.wet_grass.hit", "minecraft:block.wet_grass.place", "minecraft:block.wet_grass.step",
    "minecraft:block.wet_sponge.break", "minecraft:block.wet_sponge.dries", "minecraft:block.wet_sponge.fall",
    "minecraft:block.wet_sponge.hit", "minecraft:block.wet_sponge.place", "minecraft:block.wet_sponge.step",
    "minecraft:entity.wind_charge.wind_burst", "minecraft:entity.wind_charge.throw", "minecraft:entity.witch.ambient",
    "minecraft:entity.witch.celebrate", "minecraft:entity.witch.death", "minecraft:entity.witch.drink",
    "minecraft:entity.witch.hurt", "minecraft:entity.witch.throw", "minecraft:entity.wither.ambient",
    "minecraft:entity.wither.break_block", "minecraft:entity.wither.death", "minecraft:entity.wither.hurt",
    "minecraft:entity.wither.shoot", "minecraft:entity.wither_skeleton.ambient", "minecraft:entity.wither_skeleton.death",
    "minecraft:entity.wither_skeleton.hurt", "minecraft:entity.wither_skeleton.step", "minecraft:entity.wither.spawn",
    "minecraft:item.wolf_armor.break", "minecraft:item.wolf_armor.crack", "minecraft:item.wolf_armor.damage",
    "minecraft:item.wolf_armor.repair", "minecraft:entity.wolf.ambient", "minecraft:entity.wolf.death",
    "minecraft:entity.wolf.growl", "minecraft:entity.wolf.howl", "minecraft:entity.wolf.hurt",
    "minecraft:entity.wolf.pant", "minecraft:entity.wolf.shake", "minecraft:entity.wolf.step",
    "minecraft:entity.wolf.whine", "minecraft:block.wooden_door.close", "minecraft:block.wooden_door.open",
    "minecraft:block.wooden_trapdoor.close", "minecraft:block.wooden_trapdoor.open", "minecraft:block.wooden_button.click_off",
    "minecraft:block.wooden_button.click_on", "minecraft:block.wooden_pressure_plate.click_off", "minecraft:block.wooden_pressure_plate.click_on",
    "minecraft:block.wood.break", "minecraft:block.wood.fall", "minecraft:block.wood.hit",
    "minecraft:block.wood.place", "minecraft:block.wood.step", "minecraft:block.wool.break",
    "minecraft:block.wool.fall", "minecraft:block.wool.hit", "minecraft:block.wool.place",
    "minecraft:block.wool.step", "minecraft:entity.zoglin.ambient", "minecraft:entity.zoglin.angry",
    "minecraft:entity.zoglin.attack", "minecraft:entity.zoglin.death", "minecraft:entity.zoglin.hurt",
    "minecraft:entity.zoglin.step", "minecraft:entity.zombie.ambient", "minecraft:entity.zombie.attack_wooden_door",
    "minecraft:entity.zombie.attack_iron_door", "minecraft:entity.zombie.break_wooden_door", "minecraft:entity.zombie.converted_to_drowned",
    "minecraft:entity.zombie.death", "minecraft:entity.zombie.destroy_egg", "minecraft:entity.zombie_horse.ambient",
    "minecraft:entity.zombie_horse.death", "minecraft:entity.zombie_horse.hurt", "minecraft:entity.zombie.hurt",
    "minecraft:entity.zombie.infect", "minecraft:entity.zombified_piglin.ambient", "minecraft:entity.zombified_piglin.angry",
    "minecraft:entity.zombified_piglin.death", "minecraft:entity.zombified_piglin.hurt", "minecraft:entity.zombie.step",
    "minecraft:entity.zombie_villager.ambient", "minecraft:entity.zombie_villager.converted", "minecraft:entity.zombie_villager.cure",
    "minecraft:entity.zombie_villager.death", "minecraft:entity.zombie_villager.hurt", "minecraft:entity.zombie_villager.step",
    "minecraft:event.mob_effect.bad_omen", "minecraft:event.mob_effect.trial_omen", "minecraft:event.mob_effect.raid_omen",
];

const SOUND_NAME_TO_777: &[(&str, i32)] = &[
    ("ambient.basalt_deltas.additions", 8), ("ambient.basalt_deltas.loop", 9),
    ("ambient.basalt_deltas.mood", 10), ("ambient.cave", 7),
    ("ambient.crimson_forest.additions", 11), ("ambient.crimson_forest.loop", 12),
    ("ambient.crimson_forest.mood", 13), ("ambient.nether_wastes.additions", 14),
    ("ambient.nether_wastes.loop", 15), ("ambient.nether_wastes.mood", 16),
    ("ambient.soul_sand_valley.additions", 17), ("ambient.soul_sand_valley.loop", 18),
    ("ambient.soul_sand_valley.mood", 19), ("ambient.underwater.enter", 23),
    ("ambient.underwater.exit", 24), ("ambient.underwater.loop", 25),
    ("ambient.underwater.loop.additions", 26), ("ambient.underwater.loop.additions.rare", 27),
    ("ambient.underwater.loop.additions.ultra_rare", 28), ("ambient.warped_forest.additions", 20),
    ("ambient.warped_forest.loop", 21), ("ambient.warped_forest.mood", 22),
    ("block.amethyst_block.break", 29), ("block.amethyst_block.chime", 30),
    ("block.amethyst_block.fall", 31), ("block.amethyst_block.hit", 32),
    ("block.amethyst_block.place", 33), ("block.amethyst_block.resonate", 34),
    ("block.amethyst_block.step", 35), ("block.amethyst_cluster.break", 36),
    ("block.amethyst_cluster.fall", 37), ("block.amethyst_cluster.hit", 38),
    ("block.amethyst_cluster.place", 39), ("block.amethyst_cluster.step", 40),
    ("block.ancient_debris.break", 41), ("block.ancient_debris.fall", 45),
    ("block.ancient_debris.hit", 44), ("block.ancient_debris.place", 43),
    ("block.ancient_debris.step", 42), ("block.anvil.break", 46),
    ("block.anvil.destroy", 47), ("block.anvil.fall", 48),
    ("block.anvil.hit", 49), ("block.anvil.land", 50),
    ("block.anvil.place", 51), ("block.anvil.step", 52),
    ("block.anvil.use", 53), ("block.azalea.break", 98),
    ("block.azalea.fall", 99), ("block.azalea.hit", 100),
    ("block.azalea.place", 101), ("block.azalea.step", 102),
    ("block.azalea_leaves.break", 103), ("block.azalea_leaves.fall", 104),
    ("block.azalea_leaves.hit", 105), ("block.azalea_leaves.place", 106),
    ("block.azalea_leaves.step", 107), ("block.bamboo.break", 117),
    ("block.bamboo.fall", 118), ("block.bamboo.hit", 119),
    ("block.bamboo.place", 120), ("block.bamboo.step", 121),
    ("block.bamboo_sapling.break", 122), ("block.bamboo_sapling.hit", 123),
    ("block.bamboo_sapling.place", 124), ("block.bamboo_wood.break", 125),
    ("block.bamboo_wood.fall", 126), ("block.bamboo_wood.hit", 127),
    ("block.bamboo_wood.place", 128), ("block.bamboo_wood.step", 129),
    ("block.bamboo_wood_button.click_off", 134), ("block.bamboo_wood_button.click_on", 135),
    ("block.bamboo_wood_door.close", 130), ("block.bamboo_wood_door.open", 131),
    ("block.bamboo_wood_fence_gate.close", 138), ("block.bamboo_wood_fence_gate.open", 139),
    ("block.bamboo_wood_hanging_sign.break", 804), ("block.bamboo_wood_hanging_sign.fall", 805),
    ("block.bamboo_wood_hanging_sign.hit", 806), ("block.bamboo_wood_hanging_sign.place", 807),
    ("block.bamboo_wood_hanging_sign.step", 803), ("block.bamboo_wood_pressure_plate.click_off", 136),
    ("block.bamboo_wood_pressure_plate.click_on", 137), ("block.bamboo_wood_trapdoor.close", 132),
    ("block.bamboo_wood_trapdoor.open", 133), ("block.barrel.close", 140),
    ("block.barrel.open", 141), ("block.basalt.break", 142),
    ("block.basalt.fall", 146), ("block.basalt.hit", 145),
    ("block.basalt.place", 144), ("block.basalt.step", 143),
    ("block.beacon.activate", 152), ("block.beacon.ambient", 153),
    ("block.beacon.deactivate", 154), ("block.beacon.power_select", 155),
    ("block.beehive.drip", 162), ("block.beehive.enter", 163),
    ("block.beehive.exit", 164), ("block.beehive.shear", 165),
    ("block.beehive.work", 166), ("block.bell.resonate", 168),
    ("block.bell.use", 167), ("block.big_dripleaf.break", 169),
    ("block.big_dripleaf.fall", 170), ("block.big_dripleaf.hit", 171),
    ("block.big_dripleaf.place", 172), ("block.big_dripleaf.step", 173),
    ("block.big_dripleaf.tilt_down", 564), ("block.big_dripleaf.tilt_up", 565),
    ("block.blastfurnace.fire_crackle", 194), ("block.bone_block.break", 186),
    ("block.bone_block.fall", 187), ("block.bone_block.hit", 188),
    ("block.bone_block.place", 189), ("block.bone_block.step", 190),
    ("block.brewing_stand.brew", 211), ("block.bubble_column.bubble_pop", 217),
    ("block.bubble_column.upwards_ambient", 218), ("block.bubble_column.upwards_inside", 219),
    ("block.bubble_column.whirlpool_ambient", 220), ("block.bubble_column.whirlpool_inside", 221),
    ("block.cactus_flower.break", 241), ("block.cactus_flower.place", 242),
    ("block.cake.add_candle", 243), ("block.calcite.break", 244),
    ("block.calcite.fall", 248), ("block.calcite.hit", 247),
    ("block.calcite.place", 246), ("block.calcite.step", 245),
    ("block.campfire.crackle", 271), ("block.candle.ambient", 272),
    ("block.candle.break", 273), ("block.candle.extinguish", 274),
    ("block.candle.fall", 275), ("block.candle.hit", 276),
    ("block.candle.place", 277), ("block.candle.step", 278),
    ("block.cave_vines.break", 306), ("block.cave_vines.fall", 307),
    ("block.cave_vines.hit", 308), ("block.cave_vines.pick_berries", 311),
    ("block.cave_vines.place", 309), ("block.cave_vines.step", 310),
    ("block.chain.break", 312), ("block.chain.fall", 313),
    ("block.chain.hit", 314), ("block.chain.place", 315),
    ("block.chain.step", 316), ("block.cherry_leaves.break", 327),
    ("block.cherry_leaves.fall", 328), ("block.cherry_leaves.hit", 329),
    ("block.cherry_leaves.place", 330), ("block.cherry_leaves.step", 331),
    ("block.cherry_sapling.break", 322), ("block.cherry_sapling.fall", 323),
    ("block.cherry_sapling.hit", 324), ("block.cherry_sapling.place", 325),
    ("block.cherry_sapling.step", 326), ("block.cherry_wood.break", 317),
    ("block.cherry_wood.fall", 318), ("block.cherry_wood.hit", 319),
    ("block.cherry_wood.place", 320), ("block.cherry_wood.step", 321),
    ("block.cherry_wood_button.click_off", 341), ("block.cherry_wood_button.click_on", 342),
    ("block.cherry_wood_door.close", 337), ("block.cherry_wood_door.open", 338),
    ("block.cherry_wood_fence_gate.close", 345), ("block.cherry_wood_fence_gate.open", 346),
    ("block.cherry_wood_hanging_sign.break", 333), ("block.cherry_wood_hanging_sign.fall", 334),
    ("block.cherry_wood_hanging_sign.hit", 335), ("block.cherry_wood_hanging_sign.place", 336),
    ("block.cherry_wood_hanging_sign.step", 332), ("block.cherry_wood_pressure_plate.click_off", 343),
    ("block.cherry_wood_pressure_plate.click_on", 344), ("block.cherry_wood_trapdoor.close", 339),
    ("block.cherry_wood_trapdoor.open", 340), ("block.chest.close", 347),
    ("block.chest.locked", 348), ("block.chest.open", 349),
    ("block.chiseled_bookshelf.break", 362), ("block.chiseled_bookshelf.fall", 363),
    ("block.chiseled_bookshelf.hit", 364), ("block.chiseled_bookshelf.insert", 365),
    ("block.chiseled_bookshelf.insert.enchanted", 366), ("block.chiseled_bookshelf.pickup", 368),
    ("block.chiseled_bookshelf.pickup.enchanted", 369), ("block.chiseled_bookshelf.place", 370),
    ("block.chiseled_bookshelf.step", 367), ("block.chorus_flower.death", 371),
    ("block.chorus_flower.grow", 372), ("block.cinnabar.break", 1930),
    ("block.cinnabar.fall", 1934), ("block.cinnabar.hit", 1933),
    ("block.cinnabar.place", 1932), ("block.cinnabar.step", 1931),
    ("block.cobweb.break", 374), ("block.cobweb.fall", 378),
    ("block.cobweb.hit", 377), ("block.cobweb.place", 376),
    ("block.cobweb.step", 375), ("block.comparator.click", 383),
    ("block.composter.empty", 384), ("block.composter.fill", 385),
    ("block.composter.fill_success", 386), ("block.composter.ready", 387),
    ("block.conduit.activate", 388), ("block.conduit.ambient", 389),
    ("block.conduit.ambient.short", 390), ("block.conduit.attack.target", 391),
    ("block.conduit.deactivate", 392), ("block.copper.break", 400),
    ("block.copper.fall", 404), ("block.copper.hit", 403),
    ("block.copper.place", 402), ("block.copper.step", 401),
    ("block.copper_bulb.break", 393), ("block.copper_bulb.fall", 397),
    ("block.copper_bulb.hit", 396), ("block.copper_bulb.place", 395),
    ("block.copper_bulb.step", 394), ("block.copper_bulb.turn_off", 399),
    ("block.copper_bulb.turn_on", 398), ("block.copper_chest.close", 405),
    ("block.copper_chest.open", 406), ("block.copper_chest_oxidized.close", 409),
    ("block.copper_chest_oxidized.open", 410), ("block.copper_chest_weathered.close", 407),
    ("block.copper_chest_weathered.open", 408), ("block.copper_door.close", 411),
    ("block.copper_door.open", 412), ("block.copper_golem_statue.break", 430),
    ("block.copper_golem_statue.fall", 434), ("block.copper_golem_statue.hit", 432),
    ("block.copper_golem_statue.place", 431), ("block.copper_golem_statue.step", 433),
    ("block.copper_grate.break", 437), ("block.copper_grate.fall", 441),
    ("block.copper_grate.hit", 440), ("block.copper_grate.place", 439),
    ("block.copper_grate.step", 438), ("block.copper_trapdoor.close", 442),
    ("block.copper_trapdoor.open", 443), ("block.coral_block.break", 444),
    ("block.coral_block.fall", 445), ("block.coral_block.hit", 446),
    ("block.coral_block.place", 447), ("block.coral_block.step", 448),
    ("block.crafter.craft", 458), ("block.crafter.fail", 459),
    ("block.creaking_heart.break", 471), ("block.creaking_heart.fall", 472),
    ("block.creaking_heart.hit", 473), ("block.creaking_heart.hurt", 474),
    ("block.creaking_heart.idle", 477), ("block.creaking_heart.place", 475),
    ("block.creaking_heart.spawn", 478), ("block.creaking_heart.step", 476),
    ("block.crop.break", 482), ("block.deadbush.idle", 496),
    ("block.decorated_pot.break", 497), ("block.decorated_pot.fall", 498),
    ("block.decorated_pot.hit", 499), ("block.decorated_pot.insert", 500),
    ("block.decorated_pot.insert_fail", 501), ("block.decorated_pot.place", 503),
    ("block.decorated_pot.shatter", 504), ("block.decorated_pot.step", 502),
    ("block.deepslate.break", 510), ("block.deepslate.fall", 511),
    ("block.deepslate.hit", 512), ("block.deepslate.place", 513),
    ("block.deepslate.step", 514), ("block.deepslate_bricks.break", 505),
    ("block.deepslate_bricks.fall", 506), ("block.deepslate_bricks.hit", 507),
    ("block.deepslate_bricks.place", 508), ("block.deepslate_bricks.step", 509),
    ("block.deepslate_tiles.break", 515), ("block.deepslate_tiles.fall", 516),
    ("block.deepslate_tiles.hit", 517), ("block.deepslate_tiles.place", 518),
    ("block.deepslate_tiles.step", 519), ("block.dispenser.dispense", 520),
    ("block.dispenser.fail", 521), ("block.dispenser.launch", 522),
    ("block.dried_ghast.ambient", 543), ("block.dried_ghast.ambient_water", 544),
    ("block.dried_ghast.break", 540), ("block.dried_ghast.fall", 542),
    ("block.dried_ghast.place", 545), ("block.dried_ghast.place_in_water", 546),
    ("block.dried_ghast.step", 541), ("block.dried_ghast.transition", 547),
    ("block.dripstone_block.break", 548), ("block.dripstone_block.fall", 552),
    ("block.dripstone_block.hit", 551), ("block.dripstone_block.place", 550),
    ("block.dripstone_block.step", 549), ("block.dry_grass.ambient", 553),
    ("block.enchantment_table.use", 586), ("block.end_gateway.spawn", 609),
    ("block.end_portal.spawn", 611), ("block.end_portal_frame.fill", 610),
    ("block.ender_chest.close", 587), ("block.ender_chest.open", 588),
    ("block.eyeblossom.close", 626), ("block.eyeblossom.close_long", 625),
    ("block.eyeblossom.idle", 627), ("block.eyeblossom.open", 624),
    ("block.eyeblossom.open_long", 623), ("block.fence_gate.close", 628),
    ("block.fence_gate.open", 629), ("block.fire.ambient", 640),
    ("block.fire.extinguish", 641), ("block.firefly_bush.idle", 631),
    ("block.flowering_azalea.break", 647), ("block.flowering_azalea.fall", 648),
    ("block.flowering_azalea.hit", 649), ("block.flowering_azalea.place", 650),
    ("block.flowering_azalea.step", 651), ("block.froglight.break", 673),
    ("block.froglight.fall", 674), ("block.froglight.hit", 675),
    ("block.froglight.place", 676), ("block.froglight.step", 677),
    ("block.frogspawn.break", 679), ("block.frogspawn.fall", 680),
    ("block.frogspawn.hatch", 681), ("block.frogspawn.hit", 682),
    ("block.frogspawn.place", 683), ("block.frogspawn.step", 678),
    ("block.fungus.break", 1140), ("block.fungus.fall", 1144),
    ("block.fungus.hit", 1143), ("block.fungus.place", 1142),
    ("block.fungus.step", 1141), ("block.furnace.fire_crackle", 697),
    ("block.gilded_blackstone.break", 719), ("block.gilded_blackstone.fall", 720),
    ("block.gilded_blackstone.hit", 721), ("block.gilded_blackstone.place", 722),
    ("block.gilded_blackstone.step", 723), ("block.glass.break", 724),
    ("block.glass.fall", 725), ("block.glass.hit", 726),
    ("block.glass.place", 727), ("block.glass.step", 728),
    ("block.grass.break", 759), ("block.grass.fall", 760),
    ("block.grass.hit", 761), ("block.grass.place", 762),
    ("block.grass.step", 763), ("block.gravel.break", 764),
    ("block.gravel.fall", 765), ("block.gravel.hit", 766),
    ("block.gravel.place", 767), ("block.gravel.step", 768),
    ("block.grindstone.use", 769), ("block.growing_plant.crop", 770),
    ("block.hanging_roots.break", 779), ("block.hanging_roots.fall", 780),
    ("block.hanging_roots.hit", 781), ("block.hanging_roots.place", 782),
    ("block.hanging_roots.step", 783), ("block.hanging_sign.break", 785),
    ("block.hanging_sign.fall", 786), ("block.hanging_sign.hit", 787),
    ("block.hanging_sign.place", 788), ("block.hanging_sign.step", 784),
    ("block.hanging_sign.waxed_interact_fail", 1759), ("block.heavy_core.break", 793),
    ("block.heavy_core.fall", 794), ("block.heavy_core.hit", 795),
    ("block.heavy_core.place", 796), ("block.heavy_core.step", 797),
    ("block.honey_block.break", 837), ("block.honey_block.fall", 838),
    ("block.honey_block.hit", 839), ("block.honey_block.place", 840),
    ("block.honey_block.slide", 841), ("block.honey_block.step", 842),
    ("block.iron.break", 894), ("block.iron.fall", 898),
    ("block.iron.hit", 897), ("block.iron.place", 896),
    ("block.iron.step", 895), ("block.iron_door.close", 899),
    ("block.iron_door.open", 900), ("block.iron_trapdoor.close", 907),
    ("block.iron_trapdoor.open", 908), ("block.ladder.break", 916),
    ("block.ladder.fall", 917), ("block.ladder.hit", 918),
    ("block.ladder.place", 919), ("block.ladder.step", 920),
    ("block.lantern.break", 921), ("block.lantern.fall", 922),
    ("block.lantern.hit", 923), ("block.lantern.place", 924),
    ("block.lantern.step", 925), ("block.large_amethyst_bud.break", 926),
    ("block.large_amethyst_bud.place", 927), ("block.lava.ambient", 928),
    ("block.lava.extinguish", 929), ("block.lava.pop", 930),
    ("block.leaf_litter.break", 931), ("block.leaf_litter.fall", 935),
    ("block.leaf_litter.hit", 934), ("block.leaf_litter.place", 933),
    ("block.leaf_litter.step", 932), ("block.lever.click", 939),
    ("block.lily_pad.place", 1728), ("block.lodestone.break", 954),
    ("block.lodestone.fall", 958), ("block.lodestone.hit", 957),
    ("block.lodestone.place", 956), ("block.lodestone.step", 955),
    ("block.mangrove_roots.break", 972), ("block.mangrove_roots.fall", 973),
    ("block.mangrove_roots.hit", 974), ("block.mangrove_roots.place", 975),
    ("block.mangrove_roots.step", 976), ("block.medium_amethyst_bud.break", 977),
    ("block.medium_amethyst_bud.place", 978), ("block.metal.break", 979),
    ("block.metal.fall", 980), ("block.metal.hit", 981),
    ("block.metal.place", 982), ("block.metal.step", 985),
    ("block.metal_pressure_plate.click_off", 983), ("block.metal_pressure_plate.click_on", 984),
    ("block.moss.break", 1004), ("block.moss.fall", 1005),
    ("block.moss.hit", 1006), ("block.moss.place", 1007),
    ("block.moss.step", 1008), ("block.moss_carpet.break", 994),
    ("block.moss_carpet.fall", 995), ("block.moss_carpet.hit", 996),
    ("block.moss_carpet.place", 997), ("block.moss_carpet.step", 998),
    ("block.mud.break", 1009), ("block.mud.fall", 1010),
    ("block.mud.hit", 1011), ("block.mud.place", 1012),
    ("block.mud.step", 1013), ("block.mud_bricks.break", 1014),
    ("block.mud_bricks.fall", 1015), ("block.mud_bricks.hit", 1016),
    ("block.mud_bricks.place", 1017), ("block.mud_bricks.step", 1018),
    ("block.muddy_mangrove_roots.break", 1019), ("block.muddy_mangrove_roots.fall", 1020),
    ("block.muddy_mangrove_roots.hit", 1021), ("block.muddy_mangrove_roots.place", 1022),
    ("block.muddy_mangrove_roots.step", 1023), ("block.nether_bricks.break", 1097),
    ("block.nether_bricks.fall", 1101), ("block.nether_bricks.hit", 1100),
    ("block.nether_bricks.place", 1099), ("block.nether_bricks.step", 1098),
    ("block.nether_gold_ore.break", 1367), ("block.nether_gold_ore.fall", 1368),
    ("block.nether_gold_ore.hit", 1369), ("block.nether_gold_ore.place", 1370),
    ("block.nether_gold_ore.step", 1371), ("block.nether_ore.break", 1372),
    ("block.nether_ore.fall", 1373), ("block.nether_ore.hit", 1374),
    ("block.nether_ore.place", 1375), ("block.nether_ore.step", 1376),
    ("block.nether_sprouts.break", 1135), ("block.nether_sprouts.fall", 1139),
    ("block.nether_sprouts.hit", 1138), ("block.nether_sprouts.place", 1137),
    ("block.nether_sprouts.step", 1136), ("block.nether_wart.break", 1102),
    ("block.nether_wood.break", 1104), ("block.nether_wood.fall", 1105),
    ("block.nether_wood.hit", 1106), ("block.nether_wood.place", 1107),
    ("block.nether_wood.step", 1108), ("block.nether_wood_button.click_off", 1113),
    ("block.nether_wood_button.click_on", 1114), ("block.nether_wood_door.close", 1109),
    ("block.nether_wood_door.open", 1110), ("block.nether_wood_fence_gate.close", 1117),
    ("block.nether_wood_fence_gate.open", 1118), ("block.nether_wood_hanging_sign.break", 799),
    ("block.nether_wood_hanging_sign.fall", 800), ("block.nether_wood_hanging_sign.hit", 801),
    ("block.nether_wood_hanging_sign.place", 802), ("block.nether_wood_hanging_sign.step", 798),
    ("block.nether_wood_pressure_plate.click_off", 1115), ("block.nether_wood_pressure_plate.click_on", 1116),
    ("block.nether_wood_trapdoor.close", 1111), ("block.nether_wood_trapdoor.open", 1112),
    ("block.netherite_block.break", 1155), ("block.netherite_block.fall", 1159),
    ("block.netherite_block.hit", 1158), ("block.netherite_block.place", 1157),
    ("block.netherite_block.step", 1156), ("block.netherrack.break", 1160),
    ("block.netherrack.fall", 1164), ("block.netherrack.hit", 1163),
    ("block.netherrack.place", 1162), ("block.netherrack.step", 1161),
    ("block.note_block.banjo", 1184), ("block.note_block.basedrum", 1165),
    ("block.note_block.bass", 1166), ("block.note_block.bell", 1167),
    ("block.note_block.bit", 1183), ("block.note_block.chime", 1168),
    ("block.note_block.cow_bell", 1181), ("block.note_block.didgeridoo", 1182),
    ("block.note_block.flute", 1169), ("block.note_block.guitar", 1170),
    ("block.note_block.harp", 1171), ("block.note_block.hat", 1172),
    ("block.note_block.imitate.creeper", 1187), ("block.note_block.imitate.ender_dragon", 1188),
    ("block.note_block.imitate.piglin", 1190), ("block.note_block.imitate.skeleton", 1186),
    ("block.note_block.imitate.wither_skeleton", 1189), ("block.note_block.imitate.zombie", 1185),
    ("block.note_block.iron_xylophone", 1180), ("block.note_block.pling", 1173),
    ("block.note_block.snare", 1174), ("block.note_block.trumpet", 1175),
    ("block.note_block.trumpet_exposed", 1176), ("block.note_block.trumpet_oxidized", 1177),
    ("block.note_block.trumpet_weathered", 1178), ("block.note_block.xylophone", 1179),
    ("block.nylium.break", 1130), ("block.nylium.fall", 1134),
    ("block.nylium.hit", 1133), ("block.nylium.place", 1132),
    ("block.nylium.step", 1131), ("block.packed_mud.break", 1120),
    ("block.packed_mud.fall", 1121), ("block.packed_mud.hit", 1122),
    ("block.packed_mud.place", 1123), ("block.packed_mud.step", 1124),
    ("block.pale_hanging_moss.idle", 1197), ("block.pink_petals.break", 999),
    ("block.pink_petals.fall", 1000), ("block.pink_petals.hit", 1001),
    ("block.pink_petals.place", 1002), ("block.pink_petals.step", 1003),
    ("block.piston.contract", 1304), ("block.piston.extend", 1305),
    ("block.pointed_dripstone.break", 554), ("block.pointed_dripstone.drip_lava", 560),
    ("block.pointed_dripstone.drip_lava_into_cauldron", 562), ("block.pointed_dripstone.drip_water", 561),
    ("block.pointed_dripstone.drip_water_into_cauldron", 563), ("block.pointed_dripstone.fall", 558),
    ("block.pointed_dripstone.hit", 557), ("block.pointed_dripstone.land", 559),
    ("block.pointed_dripstone.place", 556), ("block.pointed_dripstone.step", 555),
    ("block.polished_deepslate.break", 1333), ("block.polished_deepslate.fall", 1334),
    ("block.polished_deepslate.hit", 1335), ("block.polished_deepslate.place", 1336),
    ("block.polished_deepslate.step", 1337), ("block.polished_tuff.break", 1655),
    ("block.polished_tuff.fall", 1656), ("block.polished_tuff.hit", 1657),
    ("block.polished_tuff.place", 1658), ("block.polished_tuff.step", 1659),
    ("block.poplar_leaves.ambient", 1982), ("block.poplar_leaves.break", 1977),
    ("block.poplar_leaves.fall", 1979), ("block.poplar_leaves.hit", 1978),
    ("block.poplar_leaves.place", 1980), ("block.poplar_leaves.step", 1981),
    ("block.portal.ambient", 1338), ("block.portal.travel", 1339),
    ("block.portal.trigger", 1340), ("block.potent_sulfur.break", 1921),
    ("block.potent_sulfur.fall", 1925), ("block.potent_sulfur.geyser_continuous_eruption", 1928),
    ("block.potent_sulfur.geyser_continuous_eruption_active", 1929), ("block.potent_sulfur.geyser_eruption", 1926),
    ("block.potent_sulfur.geyser_eruption_active", 1927), ("block.potent_sulfur.hit", 1924),
    ("block.potent_sulfur.noxious_gas", 1966), ("block.potent_sulfur.place", 1923),
    ("block.potent_sulfur.step", 1922), ("block.powder_snow.break", 1341),
    ("block.powder_snow.fall", 1342), ("block.powder_snow.hit", 1343),
    ("block.powder_snow.place", 1344), ("block.powder_snow.step", 1345),
    ("block.pumpkin.carve", 1352), ("block.red_shrub.break", 1989),
    ("block.red_shrub.place", 1990), ("block.redstone_torch.burnout", 1377),
    ("block.resin.break", 1378), ("block.resin.fall", 1379),
    ("block.resin.place", 1380), ("block.resin.step", 1381),
    ("block.resin_bricks.break", 1382), ("block.resin_bricks.fall", 1383),
    ("block.resin_bricks.hit", 1384), ("block.resin_bricks.place", 1385),
    ("block.resin_bricks.step", 1386), ("block.respawn_anchor.ambient", 1387),
    ("block.respawn_anchor.charge", 1388), ("block.respawn_anchor.deplete", 1389),
    ("block.respawn_anchor.set_spawn", 1390), ("block.rooted_dirt.break", 1391),
    ("block.rooted_dirt.fall", 1392), ("block.rooted_dirt.hit", 1393),
    ("block.rooted_dirt.place", 1394), ("block.rooted_dirt.step", 1395),
    ("block.roots.break", 692), ("block.roots.fall", 696),
    ("block.roots.hit", 695), ("block.roots.place", 694),
    ("block.roots.step", 693), ("block.sand.break", 1400),
    ("block.sand.fall", 1401), ("block.sand.hit", 1402),
    ("block.sand.idle", 1405), ("block.sand.place", 1403),
    ("block.sand.step", 1404), ("block.scaffolding.break", 1406),
    ("block.scaffolding.fall", 1407), ("block.scaffolding.hit", 1408),
    ("block.scaffolding.place", 1409), ("block.scaffolding.step", 1410),
    ("block.sculk.break", 1413), ("block.sculk.charge", 1412),
    ("block.sculk.fall", 1414), ("block.sculk.hit", 1415),
    ("block.sculk.place", 1416), ("block.sculk.spread", 1411),
    ("block.sculk.step", 1417), ("block.sculk_catalyst.bloom", 1418),
    ("block.sculk_catalyst.break", 1419), ("block.sculk_catalyst.fall", 1420),
    ("block.sculk_catalyst.hit", 1421), ("block.sculk_catalyst.place", 1422),
    ("block.sculk_catalyst.step", 1423), ("block.sculk_sensor.break", 1426),
    ("block.sculk_sensor.clicking", 1424), ("block.sculk_sensor.clicking_stop", 1425),
    ("block.sculk_sensor.fall", 1427), ("block.sculk_sensor.hit", 1428),
    ("block.sculk_sensor.place", 1429), ("block.sculk_sensor.step", 1430),
    ("block.sculk_shrieker.break", 1431), ("block.sculk_shrieker.fall", 1432),
    ("block.sculk_shrieker.hit", 1433), ("block.sculk_shrieker.place", 1434),
    ("block.sculk_shrieker.shriek", 1435), ("block.sculk_shrieker.step", 1436),
    ("block.sculk_vein.break", 1437), ("block.sculk_vein.fall", 1438),
    ("block.sculk_vein.hit", 1439), ("block.sculk_vein.place", 1440),
    ("block.sculk_vein.step", 1441), ("block.shelf.activate", 1448),
    ("block.shelf.break", 1449), ("block.shelf.deactivate", 1450),
    ("block.shelf.fall", 1451), ("block.shelf.hit", 1452),
    ("block.shelf.multi_swap", 1453), ("block.shelf.place", 1454),
    ("block.shelf.place_item", 1455), ("block.shelf.single_swap", 1456),
    ("block.shelf.step", 1457), ("block.shelf.take_item", 1458),
    ("block.shelf_mushroom.bounce", 1976), ("block.shelf_mushroom.break", 1972),
    ("block.shelf_mushroom.fall", 1973), ("block.shelf_mushroom.place", 1974),
    ("block.shelf_mushroom.step", 1975), ("block.shroomlight.break", 1461),
    ("block.shroomlight.fall", 1465), ("block.shroomlight.hit", 1464),
    ("block.shroomlight.place", 1463), ("block.shroomlight.step", 1462),
    ("block.shulker_box.close", 1468), ("block.shulker_box.open", 1469),
    ("block.sign.waxed_interact_fail", 1760), ("block.slime_block.break", 1502),
    ("block.slime_block.fall", 1503), ("block.slime_block.hit", 1504),
    ("block.slime_block.place", 1505), ("block.slime_block.step", 1506),
    ("block.small_amethyst_bud.break", 1507), ("block.small_amethyst_bud.place", 1508),
    ("block.small_dripleaf.break", 1509), ("block.small_dripleaf.fall", 1510),
    ("block.small_dripleaf.hit", 1511), ("block.small_dripleaf.place", 1512),
    ("block.small_dripleaf.step", 1513), ("block.smithing_table.use", 1554),
    ("block.smoker.smoke", 1555), ("block.sniffer_egg.crack", 1569),
    ("block.sniffer_egg.hatch", 1570), ("block.sniffer_egg.plop", 1568),
    ("block.snow.break", 1572), ("block.snow.fall", 1573),
    ("block.snow.hit", 1579), ("block.snow.place", 1580),
    ("block.snow.step", 1581), ("block.soul_sand.break", 1514),
    ("block.soul_sand.fall", 1518), ("block.soul_sand.hit", 1517),
    ("block.soul_sand.place", 1516), ("block.soul_sand.step", 1515),
    ("block.soul_soil.break", 1519), ("block.soul_soil.fall", 1523),
    ("block.soul_soil.hit", 1522), ("block.soul_soil.place", 1521),
    ("block.soul_soil.step", 1520), ("block.spawner.break", 1525),
    ("block.spawner.fall", 1526), ("block.spawner.hit", 1527),
    ("block.spawner.place", 1528), ("block.spawner.step", 1529),
    ("block.sponge.absorb", 1593), ("block.sponge.break", 1588),
    ("block.sponge.fall", 1589), ("block.sponge.hit", 1590),
    ("block.sponge.place", 1591), ("block.sponge.step", 1592),
    ("block.spore_blossom.break", 1536), ("block.spore_blossom.fall", 1537),
    ("block.spore_blossom.hit", 1538), ("block.spore_blossom.place", 1539),
    ("block.spore_blossom.step", 1540), ("block.stem.break", 1125),
    ("block.stem.fall", 1129), ("block.stem.hit", 1128),
    ("block.stem.place", 1127), ("block.stem.step", 1126),
    ("block.stone.break", 1600), ("block.stone.fall", 1603),
    ("block.stone.hit", 1604), ("block.stone.place", 1605),
    ("block.stone.step", 1608), ("block.stone_button.click_off", 1601),
    ("block.stone_button.click_on", 1602), ("block.stone_pressure_plate.click_off", 1606),
    ("block.stone_pressure_plate.click_on", 1607), ("block.straw_bed.break", 1983),
    ("block.straw_bed.break_leave", 1984), ("block.straw_bed.fall", 1988),
    ("block.straw_bed.hit", 1987), ("block.straw_bed.place", 1986),
    ("block.straw_bed.step", 1985), ("block.sulfur.break", 1916),
    ("block.sulfur.fall", 1920), ("block.sulfur.hit", 1919),
    ("block.sulfur.place", 1918), ("block.sulfur.step", 1917),
    ("block.sulfur_spike.break", 1613), ("block.sulfur_spike.fall", 1617),
    ("block.sulfur_spike.hit", 1616), ("block.sulfur_spike.land", 1618),
    ("block.sulfur_spike.place", 1615), ("block.sulfur_spike.step", 1614),
    ("block.suspicious_gravel.break", 668), ("block.suspicious_gravel.fall", 672),
    ("block.suspicious_gravel.hit", 671), ("block.suspicious_gravel.place", 670),
    ("block.suspicious_gravel.step", 669), ("block.suspicious_sand.break", 663),
    ("block.suspicious_sand.fall", 667), ("block.suspicious_sand.hit", 666),
    ("block.suspicious_sand.place", 665), ("block.suspicious_sand.step", 664),
    ("block.sweet_berry_bush.break", 1619), ("block.sweet_berry_bush.pick_berries", 1621),
    ("block.sweet_berry_bush.place", 1620), ("block.trial_spawner.about_to_spawn_item", 814),
    ("block.trial_spawner.ambient", 819), ("block.trial_spawner.ambient_ominous", 820),
    ("block.trial_spawner.break", 808), ("block.trial_spawner.close_shutter", 822),
    ("block.trial_spawner.detect_player", 817), ("block.trial_spawner.eject_item", 823),
    ("block.trial_spawner.fall", 812), ("block.trial_spawner.hit", 811),
    ("block.trial_spawner.ominous_activate", 818), ("block.trial_spawner.open_shutter", 821),
    ("block.trial_spawner.place", 810), ("block.trial_spawner.spawn_item", 815),
    ("block.trial_spawner.spawn_item_begin", 816), ("block.trial_spawner.spawn_mob", 813),
    ("block.trial_spawner.step", 809), ("block.tripwire.attach", 1637),
    ("block.tripwire.click_off", 1638), ("block.tripwire.click_on", 1639),
    ("block.tripwire.detach", 1640), ("block.tuff.break", 1645),
    ("block.tuff.fall", 1649), ("block.tuff.hit", 1648),
    ("block.tuff.place", 1647), ("block.tuff.step", 1646),
    ("block.tuff_bricks.break", 1650), ("block.tuff_bricks.fall", 1651),
    ("block.tuff_bricks.hit", 1652), ("block.tuff_bricks.place", 1653),
    ("block.tuff_bricks.step", 1654), ("block.vault.activate", 1681),
    ("block.vault.ambient", 1682), ("block.vault.break", 1683),
    ("block.vault.close_shutter", 1684), ("block.vault.deactivate", 1685),
    ("block.vault.eject_item", 1686), ("block.vault.fall", 1688),
    ("block.vault.hit", 1689), ("block.vault.insert_item", 1690),
    ("block.vault.insert_item_fail", 1691), ("block.vault.open_shutter", 1692),
    ("block.vault.place", 1693), ("block.vault.reject_rewarded_player", 1687),
    ("block.vault.step", 1694), ("block.vine.break", 1723),
    ("block.vine.fall", 1724), ("block.vine.hit", 1725),
    ("block.vine.place", 1726), ("block.vine.step", 1727),
    ("block.wart_block.break", 1150), ("block.wart_block.fall", 1154),
    ("block.wart_block.hit", 1153), ("block.wart_block.place", 1152),
    ("block.wart_block.step", 1151), ("block.water.ambient", 1761),
    ("block.weeping_vines.break", 1145), ("block.weeping_vines.fall", 1149),
    ("block.weeping_vines.hit", 1148), ("block.weeping_vines.place", 1147),
    ("block.weeping_vines.step", 1146), ("block.wet_grass.break", 1765),
    ("block.wet_grass.fall", 1766), ("block.wet_grass.hit", 1767),
    ("block.wet_grass.place", 1768), ("block.wet_grass.step", 1769),
    ("block.wet_sponge.break", 1770), ("block.wet_sponge.dries", 1771),
    ("block.wet_sponge.fall", 1772), ("block.wet_sponge.hit", 1773),
    ("block.wet_sponge.place", 1774), ("block.wet_sponge.step", 1775),
    ("block.wood.break", 1857), ("block.wood.fall", 1858),
    ("block.wood.hit", 1859), ("block.wood.place", 1860),
    ("block.wood.step", 1861), ("block.wooden_button.click_off", 1853),
    ("block.wooden_button.click_on", 1854), ("block.wooden_door.close", 1849),
    ("block.wooden_door.open", 1850), ("block.wooden_pressure_plate.click_off", 1855),
    ("block.wooden_pressure_plate.click_on", 1856), ("block.wooden_trapdoor.close", 1851),
    ("block.wooden_trapdoor.open", 1852), ("block.wool.break", 1862),
    ("block.wool.fall", 1863), ("block.wool.hit", 1864),
    ("block.wool.place", 1865), ("block.wool.step", 1866),
    ("enchant.thorns.hit", 1626), ("entity.allay.ambient_with_item", 0),
    ("entity.allay.ambient_without_item", 1), ("entity.allay.death", 2),
    ("entity.allay.hurt", 3), ("entity.allay.item_given", 4),
    ("entity.allay.item_taken", 5), ("entity.allay.item_thrown", 6),
    ("entity.armadillo.ambient", 57), ("entity.armadillo.brush", 66),
    ("entity.armadillo.death", 59), ("entity.armadillo.eat", 54),
    ("entity.armadillo.hurt", 55), ("entity.armadillo.hurt_reduced", 56),
    ("entity.armadillo.land", 61), ("entity.armadillo.peek", 64),
    ("entity.armadillo.roll", 60), ("entity.armadillo.scute_drop", 62),
    ("entity.armadillo.step", 58), ("entity.armadillo.unroll_finish", 63),
    ("entity.armadillo.unroll_start", 65), ("entity.armor_stand.break", 81),
    ("entity.armor_stand.fall", 82), ("entity.armor_stand.hit", 83),
    ("entity.armor_stand.place", 84), ("entity.arrow.hit", 85),
    ("entity.arrow.hit_player", 86), ("entity.arrow.shoot", 87),
    ("entity.axolotl.attack", 91), ("entity.axolotl.death", 92),
    ("entity.axolotl.hurt", 93), ("entity.axolotl.idle_air", 94),
    ("entity.axolotl.idle_water", 95), ("entity.axolotl.splash", 96),
    ("entity.axolotl.swim", 97), ("entity.baby_cat.ambient", 279),
    ("entity.baby_cat.beg_for_food", 284), ("entity.baby_cat.death", 281),
    ("entity.baby_cat.eat", 282), ("entity.baby_cat.hiss", 283),
    ("entity.baby_cat.hurt", 285), ("entity.baby_cat.purr", 286),
    ("entity.baby_cat.purreow", 287), ("entity.baby_cat.stray_ambient", 280),
    ("entity.baby_chicken.ambient", 350), ("entity.baby_chicken.death", 351),
    ("entity.baby_chicken.hurt", 353), ("entity.baby_chicken.step", 355),
    ("entity.baby_horse.ambient", 854), ("entity.baby_horse.angry", 856),
    ("entity.baby_horse.breathe", 860), ("entity.baby_horse.death", 862),
    ("entity.baby_horse.eat", 864), ("entity.baby_horse.hurt", 867),
    ("entity.baby_horse.land", 870), ("entity.baby_horse.step", 873),
    ("entity.baby_nautilus.ambient", 108), ("entity.baby_nautilus.ambient_land", 109),
    ("entity.baby_nautilus.death", 110), ("entity.baby_nautilus.death_land", 111),
    ("entity.baby_nautilus.eat", 112), ("entity.baby_nautilus.hurt", 113),
    ("entity.baby_nautilus.hurt_land", 114), ("entity.baby_nautilus.swim", 116),
    ("entity.baby_pig.ambient", 1268), ("entity.baby_pig.death", 1271),
    ("entity.baby_pig.eat", 1269), ("entity.baby_pig.hurt", 1270),
    ("entity.baby_pig.step", 1267), ("entity.baby_wolf.ambient", 1795),
    ("entity.baby_wolf.death", 1799), ("entity.baby_wolf.growl", 1800),
    ("entity.baby_wolf.hurt", 1801), ("entity.baby_wolf.pant", 1802),
    ("entity.baby_wolf.step", 1805), ("entity.baby_wolf.whine", 1806),
    ("entity.bat.ambient", 147), ("entity.bat.death", 148),
    ("entity.bat.hurt", 149), ("entity.bat.loop", 150),
    ("entity.bat.takeoff", 151), ("entity.bee.death", 156),
    ("entity.bee.hurt", 157), ("entity.bee.loop", 159),
    ("entity.bee.loop_aggressive", 158), ("entity.bee.pollinate", 161),
    ("entity.bee.sting", 160), ("entity.blaze.ambient", 174),
    ("entity.blaze.burn", 175), ("entity.blaze.death", 176),
    ("entity.blaze.hurt", 177), ("entity.blaze.shoot", 178),
    ("entity.boat.paddle_land", 179), ("entity.boat.paddle_water", 180),
    ("entity.bogged.ambient", 181), ("entity.bogged.death", 182),
    ("entity.bogged.hurt", 183), ("entity.bogged.shear", 184),
    ("entity.bogged.step", 185), ("entity.breeze.charge", 198),
    ("entity.breeze.death", 207), ("entity.breeze.deflect", 199),
    ("entity.breeze.hurt", 208), ("entity.breeze.idle_air", 202),
    ("entity.breeze.idle_ground", 201), ("entity.breeze.inhale", 200),
    ("entity.breeze.jump", 204), ("entity.breeze.land", 205),
    ("entity.breeze.shoot", 203), ("entity.breeze.slide", 206),
    ("entity.breeze.whirl", 209), ("entity.breeze.wind_burst", 210),
    ("entity.camel.ambient", 260), ("entity.camel.dash", 261),
    ("entity.camel.dash_ready", 262), ("entity.camel.death", 263),
    ("entity.camel.eat", 264), ("entity.camel.hurt", 265),
    ("entity.camel.saddle", 266), ("entity.camel.sit", 267),
    ("entity.camel.stand", 268), ("entity.camel.step", 269),
    ("entity.camel.step_sand", 270), ("entity.camel_husk.ambient", 249),
    ("entity.camel_husk.dash", 250), ("entity.camel_husk.dash_ready", 251),
    ("entity.camel_husk.death", 252), ("entity.camel_husk.eat", 253),
    ("entity.camel_husk.hurt", 254), ("entity.camel_husk.saddle", 255),
    ("entity.camel_husk.sit", 256), ("entity.camel_husk.stand", 257),
    ("entity.camel_husk.step", 258), ("entity.camel_husk.step_sand", 259),
    ("entity.cat.ambient", 288), ("entity.cat.beg_for_food", 294),
    ("entity.cat.death", 292), ("entity.cat.eat", 293),
    ("entity.cat.hiss", 290), ("entity.cat.hurt", 291),
    ("entity.cat.purr", 295), ("entity.cat.purreow", 296),
    ("entity.cat.stray_ambient", 289), ("entity.cat_royal.ambient", 297),
    ("entity.cat_royal.beg_for_food", 303), ("entity.cat_royal.death", 301),
    ("entity.cat_royal.eat", 302), ("entity.cat_royal.hiss", 299),
    ("entity.cat_royal.hurt", 300), ("entity.cat_royal.purr", 304),
    ("entity.cat_royal.purreow", 305), ("entity.cat_royal.stray_ambient", 298),
    ("entity.chicken.ambient", 356), ("entity.chicken.death", 358),
    ("entity.chicken.egg", 352), ("entity.chicken.hurt", 357),
    ("entity.chicken.step", 354), ("entity.chicken_picky.ambient", 359),
    ("entity.chicken_picky.death", 361), ("entity.chicken_picky.hurt", 360),
    ("entity.cod.ambient", 379), ("entity.cod.death", 380),
    ("entity.cod.flop", 381), ("entity.cod.hurt", 382),
    ("entity.copper_golem.death", 415), ("entity.copper_golem.hurt", 414),
    ("entity.copper_golem.item_drop", 427), ("entity.copper_golem.item_no_drop", 428),
    ("entity.copper_golem.no_item_get", 425), ("entity.copper_golem.no_item_no_get", 426),
    ("entity.copper_golem.shear", 436), ("entity.copper_golem.spawn", 435),
    ("entity.copper_golem.spin", 422), ("entity.copper_golem.step", 413),
    ("entity.copper_golem_become_statue", 429), ("entity.copper_golem_oxidized.death", 421),
    ("entity.copper_golem_oxidized.hurt", 420), ("entity.copper_golem_oxidized.spin", 424),
    ("entity.copper_golem_oxidized.step", 419), ("entity.copper_golem_weathered.death", 418),
    ("entity.copper_golem_weathered.hurt", 417), ("entity.copper_golem_weathered.spin", 423),
    ("entity.copper_golem_weathered.step", 416), ("entity.cow.ambient", 450),
    ("entity.cow.death", 452), ("entity.cow.hurt", 451),
    ("entity.cow.milk", 449), ("entity.cow.step", 453),
    ("entity.cow_moody.ambient", 454), ("entity.cow_moody.death", 456),
    ("entity.cow_moody.hurt", 455), ("entity.cow_moody.step", 457),
    ("entity.creaking.activate", 461), ("entity.creaking.ambient", 460),
    ("entity.creaking.attack", 463), ("entity.creaking.deactivate", 462),
    ("entity.creaking.death", 464), ("entity.creaking.freeze", 466),
    ("entity.creaking.spawn", 468), ("entity.creaking.step", 465),
    ("entity.creaking.sway", 469), ("entity.creaking.twitch", 470),
    ("entity.creaking.unfreeze", 467), ("entity.creeper.death", 479),
    ("entity.creeper.hurt", 480), ("entity.creeper.primed", 481),
    ("entity.cushion.break", 492), ("entity.cushion.get_up", 495),
    ("entity.cushion.place", 493), ("entity.cushion.sit", 494),
    ("entity.dolphin.ambient", 523), ("entity.dolphin.ambient_water", 524),
    ("entity.dolphin.attack", 525), ("entity.dolphin.death", 526),
    ("entity.dolphin.eat", 527), ("entity.dolphin.hurt", 528),
    ("entity.dolphin.jump", 529), ("entity.dolphin.play", 530),
    ("entity.dolphin.splash", 531), ("entity.dolphin.swim", 532),
    ("entity.donkey.ambient", 533), ("entity.donkey.angry", 534),
    ("entity.donkey.chest", 535), ("entity.donkey.death", 536),
    ("entity.donkey.eat", 537), ("entity.donkey.hurt", 538),
    ("entity.donkey.jump", 539), ("entity.dragon_fireball.explode", 591),
    ("entity.drowned.ambient", 566), ("entity.drowned.ambient_water", 567),
    ("entity.drowned.death", 568), ("entity.drowned.death_water", 569),
    ("entity.drowned.hurt", 570), ("entity.drowned.hurt_water", 571),
    ("entity.drowned.shoot", 572), ("entity.drowned.step", 573),
    ("entity.drowned.swim", 574), ("entity.egg.throw", 576),
    ("entity.elder_guardian.ambient", 577), ("entity.elder_guardian.ambient_land", 578),
    ("entity.elder_guardian.curse", 579), ("entity.elder_guardian.death", 580),
    ("entity.elder_guardian.death_land", 581), ("entity.elder_guardian.flop", 582),
    ("entity.elder_guardian.hurt", 583), ("entity.elder_guardian.hurt_land", 584),
    ("entity.ender_dragon.ambient", 589), ("entity.ender_dragon.death", 590),
    ("entity.ender_dragon.flap", 592), ("entity.ender_dragon.growl", 593),
    ("entity.ender_dragon.hurt", 594), ("entity.ender_dragon.shoot", 595),
    ("entity.ender_eye.death", 596), ("entity.ender_eye.launch", 597),
    ("entity.ender_pearl.throw", 608), ("entity.enderman.ambient", 598),
    ("entity.enderman.death", 599), ("entity.enderman.hurt", 600),
    ("entity.enderman.scream", 601), ("entity.enderman.stare", 602),
    ("entity.enderman.teleport", 603), ("entity.endermite.ambient", 604),
    ("entity.endermite.death", 605), ("entity.endermite.hurt", 606),
    ("entity.endermite.step", 607), ("entity.evoker.ambient", 612),
    ("entity.evoker.cast_spell", 613), ("entity.evoker.celebrate", 614),
    ("entity.evoker.death", 615), ("entity.evoker.hurt", 617),
    ("entity.evoker.prepare_attack", 618), ("entity.evoker.prepare_summon", 619),
    ("entity.evoker.prepare_wololo", 620), ("entity.evoker_fangs.attack", 616),
    ("entity.experience_bottle.throw", 621), ("entity.experience_orb.pickup", 622),
    ("entity.firework_rocket.blast", 632), ("entity.firework_rocket.blast_far", 633),
    ("entity.firework_rocket.large_blast", 634), ("entity.firework_rocket.large_blast_far", 635),
    ("entity.firework_rocket.launch", 636), ("entity.firework_rocket.shoot", 637),
    ("entity.firework_rocket.twinkle", 638), ("entity.firework_rocket.twinkle_far", 639),
    ("entity.fish.swim", 642), ("entity.fishing_bobber.retrieve", 643),
    ("entity.fishing_bobber.splash", 644), ("entity.fishing_bobber.throw", 645),
    ("entity.fox.aggro", 652), ("entity.fox.ambient", 653),
    ("entity.fox.bite", 654), ("entity.fox.death", 655),
    ("entity.fox.eat", 656), ("entity.fox.hurt", 657),
    ("entity.fox.screech", 658), ("entity.fox.sleep", 659),
    ("entity.fox.sniff", 660), ("entity.fox.spit", 661),
    ("entity.fox.teleport", 662), ("entity.frog.ambient", 684),
    ("entity.frog.death", 685), ("entity.frog.eat", 686),
    ("entity.frog.hurt", 687), ("entity.frog.lay_spawn", 688),
    ("entity.frog.long_jump", 689), ("entity.frog.step", 690),
    ("entity.frog.tongue", 691), ("entity.generic.big_fall", 698),
    ("entity.generic.burn", 699), ("entity.generic.death", 700),
    ("entity.generic.drink", 701), ("entity.generic.eat", 702),
    ("entity.generic.explode", 703), ("entity.generic.extinguish_fire", 704),
    ("entity.generic.hurt", 705), ("entity.generic.small_fall", 706),
    ("entity.generic.splash", 707), ("entity.generic.swim", 708),
    ("entity.ghast.ambient", 709), ("entity.ghast.death", 710),
    ("entity.ghast.hurt", 711), ("entity.ghast.scream", 712),
    ("entity.ghast.shoot", 713), ("entity.ghast.warn", 714),
    ("entity.ghastling.ambient", 715), ("entity.ghastling.death", 716),
    ("entity.ghastling.hurt", 717), ("entity.ghastling.spawn", 718),
    ("entity.glow_item_frame.add_item", 730), ("entity.glow_item_frame.break", 731),
    ("entity.glow_item_frame.place", 732), ("entity.glow_item_frame.remove_item", 733),
    ("entity.glow_item_frame.rotate_item", 734), ("entity.glow_squid.ambient", 735),
    ("entity.glow_squid.death", 736), ("entity.glow_squid.hurt", 737),
    ("entity.glow_squid.squirt", 738), ("entity.goat.ambient", 739),
    ("entity.goat.death", 740), ("entity.goat.eat", 741),
    ("entity.goat.horn_break", 747), ("entity.goat.hurt", 742),
    ("entity.goat.long_jump", 743), ("entity.goat.milk", 744),
    ("entity.goat.prepare_ram", 745), ("entity.goat.ram_impact", 746),
    ("entity.goat.screaming.ambient", 748), ("entity.goat.screaming.death", 749),
    ("entity.goat.screaming.eat", 750), ("entity.goat.screaming.hurt", 751),
    ("entity.goat.screaming.long_jump", 752), ("entity.goat.screaming.milk", 753),
    ("entity.goat.screaming.prepare_ram", 754), ("entity.goat.screaming.ram_impact", 755),
    ("entity.goat.step", 756), ("entity.guardian.ambient", 771),
    ("entity.guardian.ambient_land", 772), ("entity.guardian.attack", 773),
    ("entity.guardian.death", 774), ("entity.guardian.death_land", 775),
    ("entity.guardian.flop", 776), ("entity.guardian.hurt", 777),
    ("entity.guardian.hurt_land", 778), ("entity.happy_ghast.ambient", 789),
    ("entity.happy_ghast.death", 790), ("entity.happy_ghast.equip", 824),
    ("entity.happy_ghast.harness_goggles_down", 827), ("entity.happy_ghast.harness_goggles_up", 826),
    ("entity.happy_ghast.hurt", 791), ("entity.happy_ghast.riding", 792),
    ("entity.happy_ghast.unequip", 825), ("entity.hoglin.ambient", 829),
    ("entity.hoglin.angry", 830), ("entity.hoglin.attack", 831),
    ("entity.hoglin.converted_to_zombified", 832), ("entity.hoglin.death", 833),
    ("entity.hoglin.hurt", 834), ("entity.hoglin.retreat", 835),
    ("entity.hoglin.step", 836), ("entity.horse.ambient", 853),
    ("entity.horse.angry", 855), ("entity.horse.armor", 857),
    ("entity.horse.breathe", 859), ("entity.horse.death", 861),
    ("entity.horse.eat", 863), ("entity.horse.gallop", 865),
    ("entity.horse.hurt", 866), ("entity.horse.jump", 868),
    ("entity.horse.land", 869), ("entity.horse.saddle", 871),
    ("entity.horse.step", 872), ("entity.horse.step_wood", 874),
    ("entity.hostile.big_fall", 875), ("entity.hostile.death", 876),
    ("entity.hostile.hurt", 877), ("entity.hostile.small_fall", 878),
    ("entity.hostile.splash", 879), ("entity.hostile.swim", 880),
    ("entity.husk.ambient", 881), ("entity.husk.converted_to_zombie", 882),
    ("entity.husk.death", 883), ("entity.husk.hurt", 884),
    ("entity.husk.step", 885), ("entity.illusioner.ambient", 886),
    ("entity.illusioner.cast_spell", 887), ("entity.illusioner.death", 888),
    ("entity.illusioner.hurt", 889), ("entity.illusioner.mirror_move", 890),
    ("entity.illusioner.prepare_blindness", 891), ("entity.illusioner.prepare_mirror", 892),
    ("entity.iron_golem.attack", 901), ("entity.iron_golem.damage", 902),
    ("entity.iron_golem.death", 903), ("entity.iron_golem.hurt", 904),
    ("entity.iron_golem.repair", 905), ("entity.iron_golem.step", 906),
    ("entity.item.break", 914), ("entity.item.pickup", 915),
    ("entity.item_frame.add_item", 909), ("entity.item_frame.break", 910),
    ("entity.item_frame.place", 911), ("entity.item_frame.remove_item", 912),
    ("entity.item_frame.rotate_item", 913), ("entity.lightning_bolt.impact", 940),
    ("entity.lightning_bolt.thunder", 941), ("entity.lingering_potion.throw", 942),
    ("entity.llama.ambient", 943), ("entity.llama.angry", 944),
    ("entity.llama.chest", 945), ("entity.llama.death", 946),
    ("entity.llama.eat", 947), ("entity.llama.hurt", 948),
    ("entity.llama.spit", 949), ("entity.llama.step", 950),
    ("entity.llama.swag", 951), ("entity.magma_cube.death", 966),
    ("entity.magma_cube.death_small", 953), ("entity.magma_cube.hurt", 967),
    ("entity.magma_cube.hurt_small", 968), ("entity.magma_cube.jump", 969),
    ("entity.magma_cube.squish", 970), ("entity.magma_cube.squish_small", 971),
    ("entity.minecart.inside", 987), ("entity.minecart.inside.underwater", 986),
    ("entity.minecart.riding", 988), ("entity.mooshroom.convert", 989),
    ("entity.mooshroom.eat", 990), ("entity.mooshroom.milk", 991),
    ("entity.mooshroom.shear", 993), ("entity.mooshroom.suspicious_milk", 992),
    ("entity.mule.ambient", 1024), ("entity.mule.angry", 1025),
    ("entity.mule.chest", 1026), ("entity.mule.death", 1027),
    ("entity.mule.eat", 1028), ("entity.mule.hurt", 1029),
    ("entity.mule.jump", 1030), ("entity.nautilus.ambient", 1085),
    ("entity.nautilus.ambient_land", 1086), ("entity.nautilus.dash", 1087),
    ("entity.nautilus.dash_land", 1088), ("entity.nautilus.dash_ready", 1089),
    ("entity.nautilus.dash_ready_land", 1090), ("entity.nautilus.death", 1091),
    ("entity.nautilus.death_land", 1092), ("entity.nautilus.eat", 1093),
    ("entity.nautilus.hurt", 1094), ("entity.nautilus.hurt_land", 1095),
    ("entity.nautilus.riding", 115), ("entity.nautilus.swim", 1096),
    ("entity.ocelot.ambient", 1192), ("entity.ocelot.death", 1193),
    ("entity.ocelot.hurt", 1191), ("entity.painting.break", 1195),
    ("entity.painting.place", 1196), ("entity.panda.aggressive_ambient", 1205),
    ("entity.panda.ambient", 1200), ("entity.panda.bite", 1208),
    ("entity.panda.cant_breed", 1204), ("entity.panda.death", 1201),
    ("entity.panda.eat", 1202), ("entity.panda.hurt", 1207),
    ("entity.panda.pre_sneeze", 1198), ("entity.panda.sneeze", 1199),
    ("entity.panda.step", 1203), ("entity.panda.worried_ambient", 1206),
    ("entity.parched.ambient", 1209), ("entity.parched.death", 1210),
    ("entity.parched.hurt", 1211), ("entity.parched.step", 1212),
    ("entity.parrot.ambient", 1213), ("entity.parrot.death", 1214),
    ("entity.parrot.eat", 1215), ("entity.parrot.fly", 1216),
    ("entity.parrot.hurt", 1217), ("entity.parrot.imitate.blaze", 1218),
    ("entity.parrot.imitate.bogged", 1219), ("entity.parrot.imitate.breeze", 1220),
    ("entity.parrot.imitate.camel_husk", 1221), ("entity.parrot.imitate.creaking", 1222),
    ("entity.parrot.imitate.creeper", 1223), ("entity.parrot.imitate.drowned", 1224),
    ("entity.parrot.imitate.elder_guardian", 1225), ("entity.parrot.imitate.ender_dragon", 1226),
    ("entity.parrot.imitate.endermite", 1227), ("entity.parrot.imitate.evoker", 1228),
    ("entity.parrot.imitate.ghast", 1229), ("entity.parrot.imitate.guardian", 1230),
    ("entity.parrot.imitate.hoglin", 1231), ("entity.parrot.imitate.husk", 1232),
    ("entity.parrot.imitate.illusioner", 1233), ("entity.parrot.imitate.magma_cube", 1234),
    ("entity.parrot.imitate.parched", 1236), ("entity.parrot.imitate.phantom", 1235),
    ("entity.parrot.imitate.piglin", 1237), ("entity.parrot.imitate.piglin_brute", 1238),
    ("entity.parrot.imitate.pillager", 1239), ("entity.parrot.imitate.ravager", 1240),
    ("entity.parrot.imitate.shulker", 1241), ("entity.parrot.imitate.silverfish", 1242),
    ("entity.parrot.imitate.skeleton", 1243), ("entity.parrot.imitate.slime", 1244),
    ("entity.parrot.imitate.spider", 1245), ("entity.parrot.imitate.stray", 1246),
    ("entity.parrot.imitate.vex", 1247), ("entity.parrot.imitate.vindicator", 1248),
    ("entity.parrot.imitate.warden", 1249), ("entity.parrot.imitate.witch", 1250),
    ("entity.parrot.imitate.wither", 1251), ("entity.parrot.imitate.wither_skeleton", 1252),
    ("entity.parrot.imitate.zoglin", 1253), ("entity.parrot.imitate.zombie", 1254),
    ("entity.parrot.imitate.zombie_horse", 1255), ("entity.parrot.imitate.zombie_nautilus", 1256),
    ("entity.parrot.imitate.zombie_villager", 1257), ("entity.parrot.step", 1258),
    ("entity.phantom.ambient", 1259), ("entity.phantom.bite", 1260),
    ("entity.phantom.death", 1261), ("entity.phantom.flap", 1262),
    ("entity.phantom.hurt", 1263), ("entity.phantom.swoop", 1264),
    ("entity.pig.ambient", 1272), ("entity.pig.death", 1274),
    ("entity.pig.eat", 1275), ("entity.pig.hurt", 1273),
    ("entity.pig.saddle", 1265), ("entity.pig.step", 1266),
    ("entity.pig_big.ambient", 1280), ("entity.pig_big.death", 1282),
    ("entity.pig_big.eat", 1283), ("entity.pig_big.hurt", 1281),
    ("entity.pig_mini.ambient", 1276), ("entity.pig_mini.death", 1278),
    ("entity.pig_mini.eat", 1279), ("entity.pig_mini.hurt", 1277),
    ("entity.piglin.admiring_item", 1284), ("entity.piglin.ambient", 1285),
    ("entity.piglin.angry", 1286), ("entity.piglin.celebrate", 1287),
    ("entity.piglin.converted_to_zombified", 1293), ("entity.piglin.death", 1288),
    ("entity.piglin.hurt", 1290), ("entity.piglin.jealous", 1289),
    ("entity.piglin.retreat", 1291), ("entity.piglin.step", 1292),
    ("entity.piglin_brute.ambient", 1294), ("entity.piglin_brute.angry", 1295),
    ("entity.piglin_brute.converted_to_zombified", 1299), ("entity.piglin_brute.death", 1296),
    ("entity.piglin_brute.hurt", 1297), ("entity.piglin_brute.step", 1298),
    ("entity.pillager.ambient", 1300), ("entity.pillager.celebrate", 1301),
    ("entity.pillager.death", 1302), ("entity.pillager.hurt", 1303),
    ("entity.player.attack.crit", 1306), ("entity.player.attack.knockback", 1307),
    ("entity.player.attack.nodamage", 1308), ("entity.player.attack.strong", 1309),
    ("entity.player.attack.sweep", 1310), ("entity.player.attack.weak", 1311),
    ("entity.player.big_fall", 1312), ("entity.player.breath", 1313),
    ("entity.player.burp", 1314), ("entity.player.death", 1315),
    ("entity.player.hurt", 1316), ("entity.player.hurt_drown", 1317),
    ("entity.player.hurt_freeze", 1318), ("entity.player.hurt_on_fire", 1319),
    ("entity.player.hurt_sweet_berry_bush", 1320), ("entity.player.levelup", 1321),
    ("entity.player.small_fall", 1322), ("entity.player.splash", 1323),
    ("entity.player.splash.high_speed", 1324), ("entity.player.swim", 1325),
    ("entity.player.teleport", 1326), ("entity.polar_bear.ambient", 1327),
    ("entity.polar_bear.ambient_baby", 1328), ("entity.polar_bear.death", 1329),
    ("entity.polar_bear.hurt", 1330), ("entity.polar_bear.step", 1331),
    ("entity.polar_bear.warning", 1332), ("entity.puffer_fish.blow_out", 1346),
    ("entity.puffer_fish.blow_up", 1347), ("entity.puffer_fish.death", 1348),
    ("entity.puffer_fish.flop", 1349), ("entity.puffer_fish.hurt", 1350),
    ("entity.puffer_fish.sting", 1351), ("entity.rabbit.ambient", 1353),
    ("entity.rabbit.attack", 1354), ("entity.rabbit.death", 1355),
    ("entity.rabbit.hurt", 1356), ("entity.rabbit.jump", 1357),
    ("entity.ravager.ambient", 1359), ("entity.ravager.attack", 1360),
    ("entity.ravager.celebrate", 1361), ("entity.ravager.death", 1362),
    ("entity.ravager.hurt", 1363), ("entity.ravager.roar", 1366),
    ("entity.ravager.step", 1364), ("entity.ravager.stunned", 1365),
    ("entity.salmon.ambient", 1396), ("entity.salmon.death", 1397),
    ("entity.salmon.flop", 1398), ("entity.salmon.hurt", 1399),
    ("entity.sheep.ambient", 1442), ("entity.sheep.death", 1443),
    ("entity.sheep.hurt", 1444), ("entity.sheep.shear", 1445),
    ("entity.sheep.step", 1446), ("entity.shulker.ambient", 1467),
    ("entity.shulker.close", 1472), ("entity.shulker.death", 1473),
    ("entity.shulker.hurt", 1474), ("entity.shulker.hurt_closed", 1475),
    ("entity.shulker.open", 1476), ("entity.shulker.shoot", 1477),
    ("entity.shulker.teleport", 1478), ("entity.shulker_bullet.hit", 1470),
    ("entity.shulker_bullet.hurt", 1471), ("entity.silverfish.ambient", 1479),
    ("entity.silverfish.death", 1480), ("entity.silverfish.hurt", 1481),
    ("entity.silverfish.step", 1482), ("entity.skeleton.ambient", 1483),
    ("entity.skeleton.converted_to_stray", 1484), ("entity.skeleton.death", 1485),
    ("entity.skeleton.hurt", 1494), ("entity.skeleton.shoot", 1495),
    ("entity.skeleton.step", 1496), ("entity.skeleton_horse.ambient", 1486),
    ("entity.skeleton_horse.ambient_water", 1490), ("entity.skeleton_horse.death", 1487),
    ("entity.skeleton_horse.gallop_water", 1491), ("entity.skeleton_horse.hurt", 1488),
    ("entity.skeleton_horse.jump_water", 1492), ("entity.skeleton_horse.step_water", 1493),
    ("entity.skeleton_horse.swim", 1489), ("entity.slime.attack", 1497),
    ("entity.slime.death", 1498), ("entity.slime.death_small", 1550),
    ("entity.slime.hurt", 1499), ("entity.slime.hurt_small", 1551),
    ("entity.slime.jump", 1500), ("entity.slime.jump_small", 1552),
    ("entity.slime.squish", 1501), ("entity.slime.squish_small", 1553),
    ("entity.small_sulfur_cube.death", 1967), ("entity.small_sulfur_cube.eat", 1971),
    ("entity.small_sulfur_cube.hurt", 1968), ("entity.small_sulfur_cube.jump", 1969),
    ("entity.small_sulfur_cube.squish", 1970), ("entity.sniffer.death", 1560),
    ("entity.sniffer.digging", 1565), ("entity.sniffer.digging_stop", 1566),
    ("entity.sniffer.drop_seed", 1561), ("entity.sniffer.eat", 1557),
    ("entity.sniffer.happy", 1567), ("entity.sniffer.hurt", 1559),
    ("entity.sniffer.idle", 1558), ("entity.sniffer.scenting", 1562),
    ("entity.sniffer.searching", 1564), ("entity.sniffer.sniffing", 1563),
    ("entity.sniffer.step", 1556), ("entity.snow_golem.ambient", 1574),
    ("entity.snow_golem.death", 1575), ("entity.snow_golem.hurt", 1576),
    ("entity.snow_golem.shear", 1578), ("entity.snow_golem.shoot", 1577),
    ("entity.snowball.throw", 1571), ("entity.spider.ambient", 1582),
    ("entity.spider.death", 1583), ("entity.spider.hurt", 1584),
    ("entity.spider.step", 1585), ("entity.splash_potion.break", 1586),
    ("entity.splash_potion.throw", 1587), ("entity.squid.ambient", 1596),
    ("entity.squid.death", 1597), ("entity.squid.hurt", 1598),
    ("entity.squid.squirt", 1599), ("entity.stray.ambient", 1609),
    ("entity.stray.death", 1610), ("entity.stray.hurt", 1611),
    ("entity.stray.step", 1612), ("entity.strider.ambient", 1541),
    ("entity.strider.death", 1544), ("entity.strider.eat", 1548),
    ("entity.strider.happy", 1542), ("entity.strider.hurt", 1545),
    ("entity.strider.retreat", 1543), ("entity.strider.saddle", 1549),
    ("entity.strider.step", 1546), ("entity.strider.step_lava", 1547),
    ("entity.sulfur_cube.absorb", 1935), ("entity.sulfur_cube.bounce", 1936),
    ("entity.sulfur_cube.bouncy.hit", 1943), ("entity.sulfur_cube.bouncy.push", 1944),
    ("entity.sulfur_cube.death", 1937), ("entity.sulfur_cube.eject", 1938),
    ("entity.sulfur_cube.explosive.hit", 1961), ("entity.sulfur_cube.explosive.push", 1962),
    ("entity.sulfur_cube.fast_flat.hit", 1949), ("entity.sulfur_cube.fast_flat.push", 1950),
    ("entity.sulfur_cube.fast_sliding.hit", 1953), ("entity.sulfur_cube.fast_sliding.push", 1954),
    ("entity.sulfur_cube.high_resistance.hit", 1959), ("entity.sulfur_cube.high_resistance.push", 1960),
    ("entity.sulfur_cube.hot.hit", 1963), ("entity.sulfur_cube.hot.push", 1964),
    ("entity.sulfur_cube.hurt", 1939), ("entity.sulfur_cube.jump", 1940),
    ("entity.sulfur_cube.light.hit", 1951), ("entity.sulfur_cube.light.push", 1952),
    ("entity.sulfur_cube.regular.hit", 1941), ("entity.sulfur_cube.regular.push", 1942),
    ("entity.sulfur_cube.slow_bouncy.hit", 1945), ("entity.sulfur_cube.slow_bouncy.push", 1946),
    ("entity.sulfur_cube.slow_flat.hit", 1947), ("entity.sulfur_cube.slow_flat.push", 1948),
    ("entity.sulfur_cube.slow_sliding.hit", 1955), ("entity.sulfur_cube.slow_sliding.push", 1956),
    ("entity.sulfur_cube.squish", 1965), ("entity.sulfur_cube.sticky.hit", 1957),
    ("entity.sulfur_cube.sticky.push", 1958), ("entity.tadpole.death", 1622),
    ("entity.tadpole.flop", 1623), ("entity.tadpole.grow_up", 1624),
    ("entity.tadpole.hurt", 1625), ("entity.tnt.primed", 1627),
    ("entity.tropical_fish.ambient", 1641), ("entity.tropical_fish.death", 1642),
    ("entity.tropical_fish.flop", 1643), ("entity.tropical_fish.hurt", 1644),
    ("entity.turtle.ambient_land", 1660), ("entity.turtle.death", 1661),
    ("entity.turtle.death_baby", 1662), ("entity.turtle.egg_break", 1663),
    ("entity.turtle.egg_crack", 1664), ("entity.turtle.egg_hatch", 1665),
    ("entity.turtle.hurt", 1666), ("entity.turtle.hurt_baby", 1667),
    ("entity.turtle.lay_egg", 1668), ("entity.turtle.shamble", 1669),
    ("entity.turtle.shamble_baby", 1670), ("entity.turtle.swim", 1671),
    ("entity.vex.ambient", 1695), ("entity.vex.charge", 1696),
    ("entity.vex.death", 1697), ("entity.vex.hurt", 1698),
    ("entity.villager.ambient", 1699), ("entity.villager.celebrate", 1700),
    ("entity.villager.death", 1701), ("entity.villager.hurt", 1702),
    ("entity.villager.no", 1703), ("entity.villager.trade", 1704),
    ("entity.villager.work_armorer", 1706), ("entity.villager.work_butcher", 1707),
    ("entity.villager.work_cartographer", 1708), ("entity.villager.work_cleric", 1709),
    ("entity.villager.work_farmer", 1710), ("entity.villager.work_fisherman", 1711),
    ("entity.villager.work_fletcher", 1712), ("entity.villager.work_leatherworker", 1713),
    ("entity.villager.work_librarian", 1714), ("entity.villager.work_mason", 1715),
    ("entity.villager.work_shepherd", 1716), ("entity.villager.work_toolsmith", 1717),
    ("entity.villager.work_weaponsmith", 1718), ("entity.villager.yes", 1705),
    ("entity.vindicator.ambient", 1719), ("entity.vindicator.celebrate", 1720),
    ("entity.vindicator.death", 1721), ("entity.vindicator.hurt", 1722),
    ("entity.wandering_trader.ambient", 1729), ("entity.wandering_trader.death", 1730),
    ("entity.wandering_trader.disappeared", 1731), ("entity.wandering_trader.drink_milk", 1732),
    ("entity.wandering_trader.drink_potion", 1733), ("entity.wandering_trader.hurt", 1734),
    ("entity.wandering_trader.no", 1735), ("entity.wandering_trader.reappeared", 1736),
    ("entity.wandering_trader.trade", 1737), ("entity.wandering_trader.yes", 1738),
    ("entity.warden.agitated", 1739), ("entity.warden.ambient", 1740),
    ("entity.warden.angry", 1741), ("entity.warden.attack_impact", 1742),
    ("entity.warden.death", 1743), ("entity.warden.dig", 1744),
    ("entity.warden.emerge", 1745), ("entity.warden.heartbeat", 1746),
    ("entity.warden.hurt", 1747), ("entity.warden.listening", 1748),
    ("entity.warden.listening_angry", 1749), ("entity.warden.nearby_close", 1750),
    ("entity.warden.nearby_closer", 1751), ("entity.warden.nearby_closest", 1752),
    ("entity.warden.roar", 1753), ("entity.warden.sniff", 1754),
    ("entity.warden.sonic_boom", 1755), ("entity.warden.sonic_charge", 1756),
    ("entity.warden.step", 1757), ("entity.warden.tendril_clicks", 1758),
    ("entity.wind_charge.throw", 1777), ("entity.wind_charge.wind_burst", 1776),
    ("entity.witch.ambient", 1778), ("entity.witch.celebrate", 1779),
    ("entity.witch.death", 1780), ("entity.witch.drink", 1781),
    ("entity.witch.hurt", 1782), ("entity.witch.throw", 1783),
    ("entity.wither.ambient", 1784), ("entity.wither.break_block", 1785),
    ("entity.wither.death", 1786), ("entity.wither.hurt", 1787),
    ("entity.wither.shoot", 1788), ("entity.wither.spawn", 1793),
    ("entity.wither_skeleton.ambient", 1789), ("entity.wither_skeleton.death", 1790),
    ("entity.wither_skeleton.hurt", 1791), ("entity.wither_skeleton.step", 1792),
    ("entity.wolf.ambient", 1807), ("entity.wolf.death", 1808),
    ("entity.wolf.growl", 1809), ("entity.wolf.hurt", 1810),
    ("entity.wolf.pant", 1811), ("entity.wolf.shake", 1803),
    ("entity.wolf.step", 1804), ("entity.wolf.whine", 1812),
    ("entity.wolf_angry.ambient", 1825), ("entity.wolf_angry.death", 1826),
    ("entity.wolf_angry.growl", 1827), ("entity.wolf_angry.hurt", 1828),
    ("entity.wolf_angry.pant", 1829), ("entity.wolf_angry.whine", 1830),
    ("entity.wolf_big.ambient", 1837), ("entity.wolf_big.death", 1838),
    ("entity.wolf_big.growl", 1839), ("entity.wolf_big.hurt", 1840),
    ("entity.wolf_big.pant", 1841), ("entity.wolf_big.whine", 1842),
    ("entity.wolf_cute.ambient", 1843), ("entity.wolf_cute.death", 1844),
    ("entity.wolf_cute.growl", 1845), ("entity.wolf_cute.hurt", 1846),
    ("entity.wolf_cute.pant", 1847), ("entity.wolf_cute.whine", 1848),
    ("entity.wolf_grumpy.ambient", 1831), ("entity.wolf_grumpy.death", 1832),
    ("entity.wolf_grumpy.growl", 1833), ("entity.wolf_grumpy.hurt", 1834),
    ("entity.wolf_grumpy.pant", 1835), ("entity.wolf_grumpy.whine", 1836),
    ("entity.wolf_puglin.ambient", 1813), ("entity.wolf_puglin.death", 1814),
    ("entity.wolf_puglin.growl", 1815), ("entity.wolf_puglin.hurt", 1816),
    ("entity.wolf_puglin.pant", 1817), ("entity.wolf_puglin.whine", 1818),
    ("entity.wolf_sad.ambient", 1819), ("entity.wolf_sad.death", 1820),
    ("entity.wolf_sad.growl", 1821), ("entity.wolf_sad.hurt", 1822),
    ("entity.wolf_sad.pant", 1823), ("entity.wolf_sad.whine", 1824),
    ("entity.zoglin.ambient", 1867), ("entity.zoglin.angry", 1868),
    ("entity.zoglin.attack", 1869), ("entity.zoglin.death", 1870),
    ("entity.zoglin.hurt", 1871), ("entity.zoglin.step", 1872),
    ("entity.zombie.ambient", 1873), ("entity.zombie.attack_iron_door", 1875),
    ("entity.zombie.attack_wooden_door", 1874), ("entity.zombie.break_wooden_door", 1876),
    ("entity.zombie.converted_to_drowned", 1877), ("entity.zombie.death", 1878),
    ("entity.zombie.destroy_egg", 1879), ("entity.zombie.hurt", 1885),
    ("entity.zombie.infect", 1886), ("entity.zombie.step", 1903),
    ("entity.zombie_horse.ambient", 1880), ("entity.zombie_horse.angry", 1881),
    ("entity.zombie_horse.death", 1882), ("entity.zombie_horse.eat", 1883),
    ("entity.zombie_horse.hurt", 1884), ("entity.zombie_nautilus.ambient", 1887),
    ("entity.zombie_nautilus.ambient_land", 1888), ("entity.zombie_nautilus.dash", 1889),
    ("entity.zombie_nautilus.dash_land", 1890), ("entity.zombie_nautilus.dash_ready", 1891),
    ("entity.zombie_nautilus.dash_ready_land", 1892), ("entity.zombie_nautilus.death", 1893),
    ("entity.zombie_nautilus.death_land", 1894), ("entity.zombie_nautilus.eat", 1895),
    ("entity.zombie_nautilus.hurt", 1896), ("entity.zombie_nautilus.hurt_land", 1897),
    ("entity.zombie_nautilus.swim", 1898), ("entity.zombie_villager.ambient", 1904),
    ("entity.zombie_villager.converted", 1905), ("entity.zombie_villager.cure", 1906),
    ("entity.zombie_villager.death", 1907), ("entity.zombie_villager.hurt", 1908),
    ("entity.zombie_villager.step", 1909), ("entity.zombified_piglin.ambient", 1899),
    ("entity.zombified_piglin.angry", 1900), ("entity.zombified_piglin.death", 1901),
    ("entity.zombified_piglin.hurt", 1902), ("event.mob_effect.bad_omen", 1910),
    ("event.mob_effect.raid_omen", 1912), ("event.mob_effect.trial_omen", 1911),
    ("event.raid.horn", 1358), ("intentionally_empty", 1119),
    ("item.armor.equip_chain", 67), ("item.armor.equip_copper", 74),
    ("item.armor.equip_diamond", 68), ("item.armor.equip_elytra", 69),
    ("item.armor.equip_generic", 70), ("item.armor.equip_gold", 71),
    ("item.armor.equip_iron", 72), ("item.armor.equip_leather", 73),
    ("item.armor.equip_nautilus", 79), ("item.armor.equip_netherite", 75),
    ("item.armor.equip_turtle", 76), ("item.armor.equip_wolf", 77),
    ("item.armor.unequip_nautilus", 80), ("item.armor.unequip_wolf", 78),
    ("item.axe.scrape", 89), ("item.axe.strip", 88),
    ("item.axe.wax_off", 90), ("item.bone_meal.use", 191),
    ("item.book.page_turn", 192), ("item.book.put", 193),
    ("item.bottle.empty", 195), ("item.bottle.fill", 196),
    ("item.bottle.fill_dragonbreath", 197), ("item.brush.brushing.generic", 212),
    ("item.brush.brushing.gravel", 214), ("item.brush.brushing.gravel.complete", 216),
    ("item.brush.brushing.sand", 213), ("item.brush.brushing.sand.complete", 215),
    ("item.bucket.empty", 223), ("item.bucket.empty_axolotl", 224),
    ("item.bucket.empty_fish", 225), ("item.bucket.empty_lava", 226),
    ("item.bucket.empty_powder_snow", 227), ("item.bucket.empty_sulfur_cube", 228),
    ("item.bucket.empty_tadpole", 229), ("item.bucket.fill", 230),
    ("item.bucket.fill_axolotl", 231), ("item.bucket.fill_fish", 232),
    ("item.bucket.fill_lava", 233), ("item.bucket.fill_powder_snow", 234),
    ("item.bucket.fill_sulfur_cube", 235), ("item.bucket.fill_tadpole", 236),
    ("item.bundle.drop_contents", 237), ("item.bundle.insert", 238),
    ("item.bundle.insert_fail", 239), ("item.bundle.remove_one", 240),
    ("item.chorus_fruit.teleport", 373), ("item.crop.plant", 483),
    ("item.crossbow.hit", 484), ("item.crossbow.loading_end", 485),
    ("item.crossbow.loading_middle", 486), ("item.crossbow.loading_start", 487),
    ("item.crossbow.quick_charge_1", 488), ("item.crossbow.quick_charge_2", 489),
    ("item.crossbow.quick_charge_3", 490), ("item.crossbow.shoot", 491),
    ("item.dye.use", 575), ("item.elytra.flying", 585),
    ("item.firecharge.use", 630), ("item.flintandsteel.use", 646),
    ("item.glow_ink_sac.use", 729), ("item.goat_horn.sound.0", 845),
    ("item.goat_horn.sound.1", 846), ("item.goat_horn.sound.2", 847),
    ("item.goat_horn.sound.3", 848), ("item.goat_horn.sound.4", 849),
    ("item.goat_horn.sound.5", 850), ("item.goat_horn.sound.6", 851),
    ("item.goat_horn.sound.7", 852), ("item.golden_dandelion.unuse", 758),
    ("item.golden_dandelion.use", 757), ("item.hoe.till", 828),
    ("item.honey_bottle.drink", 844), ("item.honeycomb.wax_on", 843),
    ("item.horse_armor.unequip", 858), ("item.ink_sac.use", 893),
    ("item.lead.break", 938), ("item.lead.tied", 937),
    ("item.lead.untied", 936), ("item.llama_carpet.unequip", 952),
    ("item.lodestone_compass.lock", 959), ("item.mace.smash_air", 963),
    ("item.mace.smash_ground", 964), ("item.mace.smash_ground_heavy", 965),
    ("item.nautilus_saddle_equip", 1915), ("item.nautilus_saddle_underwater_equip", 1914),
    ("item.nether_wart.plant", 1103), ("item.ominous_bottle.dispose", 1194),
    ("item.saddle.unequip", 1913), ("item.shears.snip", 1447),
    ("item.shield.block", 1459), ("item.shield.break", 1460),
    ("item.shovel.flatten", 1466), ("item.spear.attack", 1532),
    ("item.spear.hit", 1531), ("item.spear.lunge_1", 960),
    ("item.spear.lunge_2", 961), ("item.spear.lunge_3", 962),
    ("item.spear.use", 1530), ("item.spear_wood.attack", 1535),
    ("item.spear_wood.hit", 1534), ("item.spear_wood.use", 1533),
    ("item.spyglass.stop_using", 1595), ("item.spyglass.use", 1594),
    ("item.totem.use", 1628), ("item.trident.hit", 1629),
    ("item.trident.hit_ground", 1630), ("item.trident.return", 1631),
    ("item.trident.riptide_1", 1632), ("item.trident.riptide_2", 1633),
    ("item.trident.riptide_3", 1634), ("item.trident.throw", 1635),
    ("item.trident.thunder", 1636), ("item.wolf_armor.break", 1794),
    ("item.wolf_armor.crack", 1796), ("item.wolf_armor.damage", 1797),
    ("item.wolf_armor.repair", 1798), ("music.creative", 1031),
    ("music.credits", 1032), ("music.dragon", 1055),
    ("music.end", 1056), ("music.game", 1057),
    ("music.menu", 1058), ("music.nether.basalt_deltas", 1059),
    ("music.nether.crimson_forest", 1060), ("music.nether.nether_wastes", 1071),
    ("music.nether.soul_sand_valley", 1074), ("music.nether.warped_forest", 1076),
    ("music.overworld.badlands", 1079), ("music.overworld.bamboo_jungle", 1082),
    ("music.overworld.cherry_grove", 1070), ("music.overworld.deep_dark", 1061),
    ("music.overworld.desert", 1078), ("music.overworld.dripstone_caves", 1062),
    ("music.overworld.flower_forest", 1077), ("music.overworld.forest", 1067),
    ("music.overworld.frozen_peaks", 1072), ("music.overworld.grove", 1063),
    ("music.overworld.jagged_peaks", 1064), ("music.overworld.jungle", 1080),
    ("music.overworld.lush_caves", 1065), ("music.overworld.meadow", 1069),
    ("music.overworld.old_growth_taiga", 1068), ("music.overworld.snowy_slopes", 1073),
    ("music.overworld.sparse_jungle", 1081), ("music.overworld.stony_peaks", 1075),
    ("music.overworld.sulfur_caves", 1083), ("music.overworld.swamp", 1066),
    ("music.under_water", 1084), ("music_disc.11", 1034),
    ("music_disc.13", 1035), ("music_disc.5", 1033),
    ("music_disc.blocks", 1036), ("music_disc.bounce", 1037),
    ("music_disc.cat", 1038), ("music_disc.chirp", 1039),
    ("music_disc.creator", 1051), ("music_disc.creator_music_box", 1052),
    ("music_disc.far", 1040), ("music_disc.lava_chicken", 1041),
    ("music_disc.mall", 1042), ("music_disc.mellohi", 1043),
    ("music_disc.otherside", 1049), ("music_disc.pigstep", 1044),
    ("music_disc.precipice", 1053), ("music_disc.relic", 1050),
    ("music_disc.stal", 1045), ("music_disc.strad", 1046),
    ("music_disc.tears", 1054), ("music_disc.wait", 1047),
    ("music_disc.ward", 1048), ("particle.soul_escape", 1524),
    ("ui.button.click", 1672), ("ui.cartography_table.take_result", 1675),
    ("ui.hud.bubble_pop", 222), ("ui.loom.select_pattern", 1673),
    ("ui.loom.take_result", 1674), ("ui.stonecutter.select_recipe", 1677),
    ("ui.stonecutter.take_result", 1676), ("ui.toast.challenge_complete", 1678),
    ("ui.toast.in", 1679), ("ui.toast.out", 1680),
    ("weather.end_flash", 1762), ("weather.rain", 1763),
    ("weather.rain.above", 1764),
];

#[allow(dead_code)]
#[inline]
pub fn map_vanilla_sound_767_to_777(sound_id: i32) -> Option<i32> {
    let mapped = lookup_run_i32(SOUND_RUNS_767_TO_777, sound_id)?;
    Some(runtime_remap_static_777("sound_event", mapped))
}

#[allow(dead_code)]
#[inline]
pub fn vanilla_sound_name_767(sound_id: i32) -> Option<&'static str> {
    lookup_name_767(SOUND_NAMES_767, sound_id)
}

#[allow(dead_code)]
#[inline]
pub fn vanilla_sound_name_to_777(name: &str) -> Option<i32> {
    let path = strip_minecraft_prefix(name)?;
    if let Some(id) = runtime_name_to_777("sound_event", path) {
        return Some(id);
    }
    lookup_name_i32(SOUND_NAME_TO_777, name)
}

// ---------------------------------------------------------------------------
// Command argument types (`minecraft:command_argument_type`: 54 in 767, 62 in 777)
// ---------------------------------------------------------------------------

const COMMAND_ARG_RUNS_767_TO_777: &[(u32, u32, u32)] = &[
    (0, 16, 0), (17, 30, 18), (47, 6, 49), (53, 1, 61),
];

/// Exact MC `1.21.1` (`767`) `minecraft:command_argument_type` registry order (`0..=53`).
pub const VANILLA_COMMAND_ARGS_767: [&str; 54] = [
    "brigadier:bool",
    "brigadier:float",
    "brigadier:double",
    "brigadier:integer",
    "brigadier:long",
    "brigadier:string",
    "minecraft:entity",
    "minecraft:game_profile",
    "minecraft:block_pos",
    "minecraft:column_pos",
    "minecraft:vec3",
    "minecraft:vec2",
    "minecraft:block_state",
    "minecraft:block_predicate",
    "minecraft:item_stack",
    "minecraft:item_predicate",
    "minecraft:color",
    "minecraft:component",
    "minecraft:style",
    "minecraft:message",
    "minecraft:nbt_compound_tag",
    "minecraft:nbt_tag",
    "minecraft:nbt_path",
    "minecraft:objective",
    "minecraft:objective_criteria",
    "minecraft:operation",
    "minecraft:particle",
    "minecraft:angle",
    "minecraft:rotation",
    "minecraft:scoreboard_slot",
    "minecraft:score_holder",
    "minecraft:swizzle",
    "minecraft:team",
    "minecraft:item_slot",
    "minecraft:item_slots",
    "minecraft:resource_location",
    "minecraft:function",
    "minecraft:entity_anchor",
    "minecraft:int_range",
    "minecraft:float_range",
    "minecraft:dimension",
    "minecraft:gamemode",
    "minecraft:time",
    "minecraft:resource_or_tag",
    "minecraft:resource_or_tag_key",
    "minecraft:resource",
    "minecraft:resource_key",
    "minecraft:template_mirror",
    "minecraft:template_rotation",
    "minecraft:heightmap",
    "minecraft:loot_table",
    "minecraft:loot_predicate",
    "minecraft:loot_modifier",
    "minecraft:uuid",
];

#[allow(dead_code)]
#[inline]
pub fn map_vanilla_command_arg_767_to_777(arg_id: i32) -> Option<i32> {
    let mapped = lookup_run_i32(COMMAND_ARG_RUNS_767_TO_777, arg_id)?;
    Some(runtime_remap_static_777("command_argument_type", mapped))
}

#[allow(dead_code)]
#[inline]
pub fn vanilla_command_arg_767_name(arg_id: i32) -> Option<&'static str> {
    let idx = usize::try_from(arg_id).ok()?;
    VANILLA_COMMAND_ARGS_767.get(idx).copied()
}

#[allow(dead_code)]
pub fn vanilla_command_arg_name_to_767(name: &str) -> Option<i32> {
    let normalized = if name.contains(':') {
        name.to_owned()
    } else {
        format!("minecraft:{name}")
    };
    VANILLA_COMMAND_ARGS_767
        .iter()
        .position(|&entry| entry == normalized)
        .map(|i| i as i32)
}

#[allow(dead_code)]
pub fn vanilla_command_arg_name_to_777(name: &str) -> Option<i32> {
    let key = normalize_command_arg_key(name)?;
    let target_key = if key == "color" { "team_color" } else { key };
    if let Some(id) = runtime_name_to_777("command_argument_type", target_key) {
        return Some(id);
    }
    if target_key == "team_color" {
        return Some(runtime_remap_static_777("command_argument_type", 16));
    }
    let id_767 = vanilla_command_arg_name_to_767(name)?;
    let static_777 = if id_767 == 16 {
        16
    } else {
        lookup_run_i32(COMMAND_ARG_RUNS_767_TO_777, id_767)?
    };
    Some(runtime_remap_static_777("command_argument_type", static_777))
}

// ---------------------------------------------------------------------------
// Data component types (`minecraft:data_component_type`: 57 in 767)
// ---------------------------------------------------------------------------

/// Exact MC `1.21.1` (`767`) `minecraft:data_component_type` registration order (`0..=56`).
pub const VANILLA_DATA_COMPONENTS_767: [&str; 57] = [
    "minecraft:custom_data",
    "minecraft:max_stack_size",
    "minecraft:max_damage",
    "minecraft:damage",
    "minecraft:unbreakable",
    "minecraft:custom_name",
    "minecraft:item_name",
    "minecraft:lore",
    "minecraft:rarity",
    "minecraft:enchantments",
    "minecraft:can_place_on",
    "minecraft:can_break",
    "minecraft:attribute_modifiers",
    "minecraft:custom_model_data",
    "minecraft:hide_additional_tooltip",
    "minecraft:hide_tooltip",
    "minecraft:repair_cost",
    "minecraft:creative_slot_lock",
    "minecraft:enchantment_glint_override",
    "minecraft:intangible_projectile",
    "minecraft:food",
    "minecraft:fire_resistant",
    "minecraft:tool",
    "minecraft:stored_enchantments",
    "minecraft:dyed_color",
    "minecraft:map_color",
    "minecraft:map_id",
    "minecraft:map_decorations",
    "minecraft:map_post_processing",
    "minecraft:charged_projectiles",
    "minecraft:bundle_contents",
    "minecraft:potion_contents",
    "minecraft:suspicious_stew_effects",
    "minecraft:writable_book_content",
    "minecraft:written_book_content",
    "minecraft:trim",
    "minecraft:debug_stick_state",
    "minecraft:entity_data",
    "minecraft:bucket_entity_data",
    "minecraft:block_entity_data",
    "minecraft:instrument",
    "minecraft:ominous_bottle_amplifier",
    "minecraft:jukebox_playable",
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
    "minecraft:lock",
    "minecraft:container_loot",
];

#[allow(dead_code)]
#[inline]
pub fn vanilla_data_component_767_name(id: i32) -> Option<&'static str> {
    let idx = usize::try_from(id).ok()?;
    VANILLA_DATA_COMPONENTS_767.get(idx).copied()
}

#[allow(dead_code)]
pub fn vanilla_data_component_name_to_767(name: &str) -> Option<i32> {
    let path = strip_minecraft_prefix(name)?;
    VANILLA_DATA_COMPONENTS_767
        .iter()
        .position(|full| full.strip_prefix("minecraft:") == Some(path))
        .map(|i| i as i32)
}

// ---------------------------------------------------------------------------
// Villager types/professions & mob variants
// ---------------------------------------------------------------------------

const VILLAGER_TYPES_ALPHA: [&str; 7] = [
    "desert", "jungle", "plains", "savanna", "snow", "swamp", "taiga",
];

const VILLAGER_PROFESSIONS_ORDER: [&str; 15] = [
    "none",
    "armorer",
    "butcher",
    "cartographer",
    "cleric",
    "farmer",
    "fisherman",
    "fletcher",
    "leatherworker",
    "librarian",
    "mason",
    "nitwit",
    "shepherd",
    "toolsmith",
    "weaponsmith",
];

const CAT_VARIANTS_767: [&str; 11] = [
    "tabby",
    "black",
    "red",
    "siamese",
    "british_shorthair",
    "calico",
    "persian",
    "ragdoll",
    "white",
    "jellie",
    "all_black",
];

const CAT_VARIANTS_777: [&str; 11] = [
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

const FROG_VARIANTS_767: [&str; 3] = ["temperate", "warm", "cold"];
const FROG_VARIANTS_777: [&str; 3] = ["cold", "temperate", "warm"];

const WOLF_VARIANTS_777: [&str; 9] = [
    "ashen", "black", "chestnut", "pale", "rusty", "snowy", "spotted", "striped", "woods",
];

#[allow(dead_code)]
#[inline]
pub fn map_vanilla_villager_type_767_to_777(id: i32) -> Option<i32> {
    let idx = usize::try_from(id).ok()?;
    if idx >= VILLAGER_TYPES_ALPHA.len() {
        return None;
    }
    Some(runtime_remap_static_777("villager_type", id))
}

#[allow(dead_code)]
pub fn vanilla_villager_type_name_to_777(name: &str) -> Option<i32> {
    let path = strip_minecraft_prefix(name)?;
    if let Some(id) = runtime_name_to_777("villager_type", path) {
        return Some(id);
    }
    VILLAGER_TYPES_ALPHA
        .iter()
        .position(|&entry| entry == path)
        .map(|i| i as i32)
}

#[allow(dead_code)]
#[inline]
pub fn map_vanilla_villager_profession_767_to_777(id: i32) -> Option<i32> {
    let idx = usize::try_from(id).ok()?;
    if idx >= VILLAGER_PROFESSIONS_ORDER.len() {
        return None;
    }
    Some(runtime_remap_static_777("villager_profession", id))
}

#[allow(dead_code)]
pub fn vanilla_villager_profession_name_to_777(name: &str) -> Option<i32> {
    let path = strip_minecraft_prefix(name)?;
    if let Some(id) = runtime_name_to_777("villager_profession", path) {
        return Some(id);
    }
    VILLAGER_PROFESSIONS_ORDER
        .iter()
        .position(|&entry| entry == path)
        .map(|i| i as i32)
}

#[allow(dead_code)]
#[inline]
pub fn vanilla_cat_variant_767_name(id: i32) -> Option<&'static str> {
    let idx = usize::try_from(id).ok()?;
    CAT_VARIANTS_767.get(idx).copied()
}

#[allow(dead_code)]
pub fn vanilla_cat_variant_name_to_777(name: &str) -> Option<i32> {
    let path = strip_minecraft_prefix(name)?;
    if let Some(id) = runtime_name_to_777("cat_variant", path) {
        return Some(id);
    }
    CAT_VARIANTS_777
        .iter()
        .position(|&entry| entry == path)
        .map(|i| i as i32)
}

#[allow(dead_code)]
#[inline]
pub fn vanilla_frog_variant_767_name(id: i32) -> Option<&'static str> {
    let idx = usize::try_from(id).ok()?;
    FROG_VARIANTS_767.get(idx).copied()
}

#[allow(dead_code)]
pub fn vanilla_frog_variant_name_to_777(name: &str) -> Option<i32> {
    let path = strip_minecraft_prefix(name)?;
    if let Some(id) = runtime_name_to_777("frog_variant", path) {
        return Some(id);
    }
    FROG_VARIANTS_777
        .iter()
        .position(|&entry| entry == path)
        .map(|i| i as i32)
}

#[allow(dead_code)]
pub fn vanilla_wolf_variant_name_to_777(name: &str) -> Option<i32> {
    let path = strip_minecraft_prefix(name)?;
    if let Some(id) = runtime_name_to_777("wolf_variant", path) {
        return Some(id);
    }
    WOLF_VARIANTS_777
        .iter()
        .position(|&entry| entry == path)
        .map(|i| i as i32)
}

// ---------------------------------------------------------------------------
// Fluid-bearing 26.3 (`777`) block states (13389 states in 9456 ranges)
// ---------------------------------------------------------------------------

const FLUID_BEARING_RANGES_777: &[(u32, u32)] = &[
    (46, 46), (48, 48), (50, 50), (52, 52), (54, 54),
    (56, 56), (58, 58), (60, 60), (62, 62), (64, 64),
    (66, 66), (68, 68), (70, 70), (72, 72), (74, 74),
    (76, 76), (78, 78), (80, 80), (82, 82), (84, 84),
    (89, 120), (169, 169), (267, 267), (269, 269), (271, 271),
    (273, 273), (275, 275), (277, 277), (279, 279), (281, 281),
    (283, 283), (285, 285), (287, 287), (289, 289), (291, 291),
    (293, 293), (295, 295), (297, 297), (299, 299), (301, 301),
    (303, 303), (305, 305), (307, 307), (309, 309), (311, 311),
    (313, 313), (315, 315), (317, 317), (319, 319), (321, 321),
    (323, 323), (325, 325), (327, 327), (329, 329), (331, 331),
    (333, 333), (335, 335), (337, 337), (339, 339), (341, 341),
    (343, 343), (345, 345), (347, 347), (349, 349), (351, 351),
    (353, 353), (355, 355), (357, 357), (359, 359), (361, 361),
    (363, 363), (365, 365), (367, 367), (369, 369), (371, 371),
    (373, 373), (375, 375), (377, 377), (379, 379), (381, 381),
    (383, 383), (385, 385), (387, 387), (389, 389), (391, 391),
    (393, 393), (395, 395), (397, 397), (399, 399), (401, 401),
    (403, 403), (405, 405), (407, 407), (409, 409), (411, 411),
    (413, 413), (415, 415), (417, 417), (419, 419), (421, 421),
    (423, 423), (425, 425), (427, 427), (429, 429), (431, 431),
    (433, 433), (435, 435), (437, 437), (439, 439), (441, 441),
    (443, 443), (445, 445), (447, 447), (449, 449), (451, 451),
    (453, 453), (455, 455), (457, 457), (459, 459), (461, 461),
    (463, 463), (465, 465), (467, 467), (469, 469), (471, 471),
    (473, 473), (475, 475), (477, 477), (479, 479), (481, 481),
    (483, 483), (485, 485), (487, 487), (489, 489), (491, 491),
    (493, 493), (495, 495), (497, 497), (499, 499), (501, 501),
    (503, 503), (505, 505), (507, 507), (509, 509), (511, 511),
    (513, 513), (515, 515), (517, 517), (519, 519), (521, 521),
    (523, 523), (525, 525), (527, 527), (529, 529), (531, 531),
    (533, 533), (535, 535), (537, 537), (539, 539), (541, 541),
    (543, 543), (545, 545), (547, 547), (549, 549), (551, 551),
    (553, 553), (555, 555), (557, 557), (559, 559), (561, 561),
    (563, 563), (565, 565), (567, 567), (569, 569), (571, 571),
    (573, 573), (575, 575), (577, 577), (579, 579), (581, 581),
    (583, 583), (585, 585), (587, 587), (589, 589), (591, 591),
    (593, 593), (595, 595), (597, 597), (599, 599), (601, 601),
    (603, 603), (605, 605), (607, 607), (609, 609), (611, 611),
    (613, 613), (615, 615), (617, 617), (619, 619), (621, 621),
    (623, 623), (625, 625), (627, 627), (629, 629), (631, 631),
    (633, 633), (635, 635), (637, 637), (639, 639), (641, 641),
    (643, 643), (645, 645), (647, 647), (649, 649), (651, 651),
    (653, 653), (655, 655), (657, 657), (2302, 2302), (2304, 2304),
    (2306, 2306), (2308, 2308), (2310, 2310), (2312, 2312), (2314, 2314),
    (2316, 2316), (2318, 2318), (2320, 2320), (2322, 2322), (2324, 2324),
    (2326, 2326), (2328, 2328), (2330, 2330), (2332, 2332), (2334, 2334),
    (2336, 2336), (2338, 2338), (2340, 2340), (2342, 2342), (2344, 2344),
    (2346, 2346), (2348, 2348), (2370, 2372), (2425, 2425), (2427, 2427),
    (2429, 2429), (2431, 2431), (2433, 2433), (2435, 2435), (2437, 2437),
    (2439, 2439), (2441, 2441), (2443, 2443), (2445, 2445), (2447, 2447),
    (2449, 2449), (2451, 2451), (2453, 2453), (2455, 2455), (2457, 2457),
    (2459, 2459), (2461, 2461), (2463, 2463), (2465, 2465), (2467, 2467),
    (2469, 2469), (2471, 2471), (2473, 2473), (2475, 2475), (2477, 2477),
    (2479, 2479), (2481, 2481), (2483, 2483), (2485, 2485), (2487, 2487),
    (2489, 2489), (2491, 2491), (2493, 2493), (2495, 2495), (2497, 2497),
    (2499, 2499), (2501, 2501), (2503, 2503), (2505, 2505), (2507, 2507),
    (2509, 2509), (2511, 2511), (2513, 2513), (2515, 2515), (2517, 2517),
    (2519, 2519), (2521, 2521), (2523, 2523), (2525, 2525), (2527, 2527),
    (2529, 2529), (2531, 2531), (2533, 2533), (2535, 2535), (2537, 2537),
    (2539, 2539), (2541, 2541), (2543, 2543), (2545, 2545), (2547, 2547),
    (2549, 2549), (2551, 2551), (2553, 2553), (2555, 2555), (2557, 2557),
    (2559, 2559), (2561, 2561), (2563, 2563), (2565, 2565), (2567, 2567),
    (2569, 2569), (2571, 2571), (2573, 2573), (2575, 2575), (2577, 2577),
    (2579, 2579), (2581, 2581), (2583, 2583), (2585, 2585), (2587, 2587),
    (2589, 2589), (2591, 2591), (2593, 2593), (2595, 2595), (2597, 2597),
    (2599, 2599), (2601, 2601), (2603, 2603), (2605, 2605), (2607, 2607),
    (2609, 2609), (2611, 2611), (2613, 2613), (2615, 2615), (2617, 2617),
    (2619, 2619), (2621, 2621), (2623, 2623), (2625, 2625), (2627, 2627),
    (2629, 2629), (2631, 2631), (2633, 2633), (2635, 2635), (2637, 2637),
    (2639, 2639), (2641, 2641), (2643, 2643), (2645, 2645), (2647, 2647),
    (2649, 2649), (2651, 2651), (2653, 2653), (2655, 2655), (2657, 2657),
    (2659, 2659), (2661, 2661), (2663, 2663), (2665, 2665), (2667, 2667),
    (2669, 2669), (2671, 2671), (2673, 2673), (2675, 2675), (2677, 2677),
    (2679, 2679), (2681, 2681), (2683, 2683), (2685, 2685), (2687, 2687),
    (2689, 2689), (2691, 2691), (2693, 2693), (2695, 2695), (2697, 2697),
    (2699, 2699), (2701, 2701), (2703, 2703), (2705, 2705), (2707, 2707),
    (2709, 2709), (2711, 2711), (2713, 2713), (2715, 2715), (2717, 2717),
    (2719, 2719), (2721, 2721), (2723, 2723), (2725, 2725), (2727, 2727),
    (2729, 2729), (2731, 2731), (2733, 2733), (2735, 2735), (2737, 2737),
    (2739, 2739), (2741, 2741), (2743, 2743), (2745, 2745), (2747, 2747),
    (2749, 2749), (2751, 2751), (2753, 2753), (2755, 2755), (2757, 2757),
    (2759, 2759), (2761, 2761), (2763, 2763), (2765, 2765), (2767, 2767),
    (2769, 2769), (2771, 2771), (2773, 2773), (2775, 2775), (2777, 2777),
    (2779, 2779), (2781, 2781), (2783, 2783), (2785, 2785), (2787, 2787),
    (2789, 2789), (2791, 2791), (2793, 2793), (2795, 2795), (2797, 2797),
    (2799, 2799), (2801, 2801), (2803, 2803), (2805, 2805), (2807, 2807),
    (2809, 2809), (2811, 2811), (2813, 2813), (2815, 2815), (2817, 2817),
    (2819, 2819), (2821, 2821), (2823, 2823), (2825, 2825), (2827, 2827),
    (2829, 2829), (2831, 2831), (2833, 2833), (2835, 2835), (2837, 2837),
    (2839, 2839), (2841, 2841), (2843, 2843), (2845, 2845), (2847, 2847),
    (2849, 2849), (2851, 2851), (2853, 2853), (2855, 2855), (2857, 2857),
    (2859, 2859), (2861, 2861), (2863, 2863), (2865, 2865), (2867, 2867),
    (2869, 2869), (2871, 2871), (2873, 2873), (2875, 2875), (2877, 2877),
    (2879, 2879), (2881, 2881), (2883, 2883), (2885, 2885), (2887, 2887),
    (2889, 2889), (2891, 2891), (2893, 2893), (2895, 2895), (2897, 2897),
    (2899, 2899), (2901, 2901), (2903, 2903), (2905, 2905), (2907, 2907),
    (2909, 2909), (2911, 2911), (2913, 2913), (2915, 2915), (2917, 2917),
    (2919, 2919), (2921, 2921), (2923, 2923), (2925, 2925), (2927, 2927),
    (2929, 2929), (2931, 2931), (2933, 2933), (2935, 2935), (2937, 2937),
    (2939, 2939), (2941, 2941), (2943, 2943), (2945, 2945), (2947, 2947),
    (2949, 2949), (2951, 2951), (2953, 2953), (2955, 2955), (2957, 2957),
    (2959, 2959), (2961, 2961), (2963, 2963), (2965, 2965), (2967, 2967),
    (2969, 2969), (2971, 2971), (2973, 2973), (2975, 2975), (2977, 2977),
    (2979, 2979), (2981, 2981), (2983, 2983), (2985, 2985), (2987, 2987),
    (2989, 2989), (2991, 2991), (2993, 2993), (2995, 2995), (2997, 2997),
    (2999, 2999), (3001, 3001), (3003, 3003), (3005, 3005), (3007, 3007),
    (3009, 3009), (3011, 3011), (3013, 3013), (3015, 3015), (3017, 3017),
    (3019, 3019), (3021, 3021), (3023, 3023), (3025, 3025), (3027, 3027),
    (3029, 3029), (3031, 3031), (3033, 3033), (3035, 3035), (3037, 3037),
    (3039, 3039), (3041, 3041), (3043, 3043), (3045, 3045), (3047, 3047),
    (3049, 3049), (3051, 3051), (3053, 3053), (3055, 3055), (3057, 3057),
    (3059, 3059), (3061, 3061), (3063, 3063), (3065, 3065), (3067, 3067),
    (3069, 3069), (3071, 3071), (3073, 3073), (3075, 3075), (3077, 3077),
    (3079, 3079), (3081, 3081), (3083, 3083), (3085, 3085), (3087, 3087),
    (3089, 3089), (3091, 3091), (3093, 3093), (3095, 3095), (3097, 3097),
    (3099, 3099), (3101, 3101), (3103, 3103), (3105, 3105), (3107, 3107),
    (3109, 3109), (3111, 3111), (3113, 3113), (3115, 3115), (3117, 3117),
    (3119, 3119), (3121, 3121), (3123, 3123), (3125, 3125), (3127, 3127),
    (3129, 3129), (3131, 3131), (3133, 3133), (3135, 3135), (3137, 3137),
    (3139, 3139), (3141, 3141), (3143, 3143), (3145, 3145), (3147, 3147),
    (3149, 3149), (3151, 3151), (3153, 3153), (3155, 3155), (3157, 3157),
    (3159, 3159), (3161, 3161), (3163, 3163), (3165, 3165), (3167, 3167),
    (3169, 3169), (3171, 3171), (3173, 3173), (3175, 3175), (3177, 3177),
    (3179, 3179), (3181, 3181), (3183, 3183), (3185, 3185), (3187, 3187),
    (3189, 3189), (3191, 3191), (3193, 3193), (3195, 3195), (3197, 3197),
    (3199, 3199), (3201, 3201), (3203, 3203), (3205, 3205), (3207, 3207),
    (3209, 3209), (3211, 3211), (3213, 3213), (3215, 3215), (3217, 3217),
    (3219, 3219), (3221, 3221), (3223, 3223), (3225, 3225), (3227, 3227),
    (3229, 3229), (3231, 3231), (3233, 3233), (3235, 3235), (3237, 3237),
    (3239, 3239), (3241, 3241), (3243, 3243), (3245, 3245), (3247, 3247),
    (3249, 3249), (3251, 3251), (3253, 3253), (3255, 3255), (3257, 3257),
    (3259, 3259), (3261, 3261), (3263, 3263), (3265, 3265), (3267, 3267),
    (3269, 3269), (3271, 3271), (3273, 3273), (3275, 3275), (3277, 3277),
    (3279, 3279), (3281, 3281), (3283, 3283), (3285, 3285), (3287, 3287),
    (3289, 3289), (3291, 3291), (3293, 3293), (3295, 3295), (3297, 3297),
    (3299, 3299), (3301, 3301), (3303, 3303), (3305, 3305), (3307, 3307),
    (3309, 3309), (3311, 3311), (3313, 3313), (3315, 3315), (3317, 3317),
    (3319, 3319), (3321, 3321), (3323, 3323), (3325, 3325), (3327, 3327),
    (3329, 3329), (3331, 3331), (3333, 3333), (3335, 3335), (3337, 3337),
    (3339, 3339), (3341, 3341), (3343, 3343), (3345, 3345), (3347, 3347),
    (3349, 3349), (3351, 3351), (3353, 3353), (3355, 3355), (3357, 3357),
    (3359, 3359), (3361, 3361), (3363, 3363), (3365, 3365), (3367, 3367),
    (3369, 3369), (3371, 3371), (3373, 3373), (3375, 3375), (3377, 3377),
    (3379, 3379), (3381, 3381), (3383, 3383), (3385, 3385), (3387, 3387),
    (3389, 3389), (3391, 3391), (3393, 3393), (3395, 3395), (3397, 3397),
    (3399, 3399), (3401, 3401), (3403, 3403), (3405, 3405), (3407, 3407),
    (3409, 3409), (3411, 3411), (3413, 3413), (3415, 3415), (3417, 3417),
    (3419, 3419), (3421, 3421), (3423, 3423), (3425, 3425), (3427, 3427),
    (3429, 3429), (3431, 3431), (3433, 3433), (3435, 3435), (3437, 3437),
    (3439, 3439), (3441, 3441), (3443, 3443), (3445, 3445), (3447, 3447),
    (3449, 3449), (3451, 3451), (3453, 3453), (3455, 3455), (3457, 3457),
    (3459, 3459), (3461, 3461), (3463, 3463), (3465, 3465), (3467, 3467),
    (3469, 3469), (3471, 3471), (3473, 3473), (3475, 3475), (3477, 3477),
    (3479, 3479), (3481, 3481), (3483, 3483), (3485, 3485), (3487, 3487),
    (3489, 3489), (3491, 3491), (3493, 3493), (3495, 3495), (3497, 3497),
    (3499, 3499), (3501, 3501), (3503, 3503), (3505, 3505), (3507, 3507),
    (3509, 3509), (3511, 3511), (3513, 3513), (3515, 3515), (3517, 3517),
    (3519, 3519), (3521, 3521), (3523, 3523), (3525, 3525), (3527, 3527),
    (3529, 3529), (3531, 3531), (3533, 3533), (3535, 3535), (3537, 3537),
    (3539, 3539), (3541, 3541), (3543, 3543), (3545, 3545), (3547, 3547),
    (3549, 3549), (3551, 3551), (3553, 3553), (3555, 3555), (3557, 3557),
    (3559, 3559), (3561, 3561), (3563, 3563), (3565, 3565), (3567, 3567),
    (3569, 3569), (3571, 3571), (3573, 3573), (3575, 3575), (3577, 3577),
    (3579, 3579), (3581, 3581), (3583, 3583), (3585, 3585), (3587, 3587),
    (3589, 3589), (3591, 3591), (3593, 3593), (3595, 3595), (3597, 3597),
    (3599, 3599), (3601, 3601), (3603, 3603), (3605, 3605), (3607, 3607),
    (3609, 3609), (3611, 3611), (3613, 3613), (3615, 3615), (3617, 3617),
    (3619, 3619), (3621, 3621), (3623, 3623), (3625, 3625), (3627, 3627),
    (3629, 3629), (3631, 3631), (3633, 3633), (3635, 3635), (3637, 3637),
    (3639, 3639), (3641, 3641), (3643, 3643), (3645, 3645), (3647, 3647),
    (3649, 3649), (3651, 3651), (3653, 3653), (3655, 3655), (3657, 3657),
    (3659, 3659), (3661, 3661), (3663, 3663), (3665, 3665), (3667, 3667),
    (3669, 3669), (3671, 3671), (3673, 3673), (3675, 3675), (3677, 3677),
    (3679, 3679), (3681, 3681), (3683, 3683), (3685, 3685), (3687, 3687),
    (3689, 3689), (3691, 3691), (3693, 3693), (3695, 3695), (3697, 3697),
    (3699, 3699), (3701, 3701), (3703, 3703), (3705, 3705), (3707, 3707),
    (3709, 3709), (3711, 3711), (3713, 3713), (3715, 3715), (3717, 3717),
    (3719, 3719), (3721, 3721), (3723, 3723), (3725, 3725), (3727, 3727),
    (3729, 3729), (3731, 3731), (3733, 3733), (3735, 3735), (3737, 3737),
    (3739, 3739), (3741, 3741), (3743, 3743), (3745, 3745), (3747, 3747),
    (3749, 3749), (3751, 3751), (3753, 3753), (3755, 3755), (3757, 3757),
    (3759, 3759), (3761, 3761), (3763, 3763), (3765, 3765), (3767, 3767),
    (3769, 3769), (3771, 3771), (3773, 3773), (3775, 3775), (3777, 3777),
    (3779, 3779), (3781, 3781), (3783, 3783), (3785, 3785), (3787, 3787),
    (3789, 3789), (3791, 3791), (3793, 3793), (3795, 3795), (3797, 3797),
    (3799, 3799), (4092, 4092), (4094, 4094), (4096, 4096), (4098, 4098),
    (4100, 4100), (4102, 4102), (4104, 4104), (4106, 4106), (4108, 4108),
    (4110, 4110), (4112, 4112), (4114, 4114), (4116, 4116), (4118, 4118),
    (4120, 4120), (4122, 4122), (4124, 4124), (4126, 4126), (4128, 4128),
    (4130, 4130), (4132, 4132), (4134, 4134), (4136, 4136), (4138, 4138),
    (4140, 4140), (4142, 4142), (4144, 4144), (4146, 4146), (4148, 4148),
    (4150, 4150), (4152, 4152), (4154, 4154), (4156, 4156), (4158, 4158),
    (4160, 4160), (4162, 4162), (4164, 4164), (4166, 4166), (4168, 4168),
    (4170, 4170), (4172, 4172), (4174, 4174), (4176, 4176), (4178, 4178),
    (4180, 4180), (4182, 4182), (4184, 4184), (4186, 4186), (4188, 4188),
    (4190, 4190), (4192, 4192), (4194, 4194), (4196, 4196), (4198, 4198),
    (4200, 4200), (4202, 4202), (4204, 4204), (4206, 4206), (4208, 4208),
    (4210, 4210), (4212, 4212), (4214, 4214), (4216, 4216), (4218, 4218),
    (4220, 4220), (4222, 4222), (4224, 4224), (4226, 4226), (4228, 4228),
    (4230, 4230), (4232, 4232), (4234, 4234), (4236, 4236), (4238, 4238),
    (4240, 4240), (4242, 4242), (4244, 4244), (4246, 4246), (4248, 4248),
    (4250, 4250), (4252, 4252), (4254, 4254), (4256, 4256), (4258, 4258),
    (4260, 4260), (4262, 4262), (4264, 4264), (4266, 4266), (4268, 4268),
    (4270, 4270), (4272, 4272), (4274, 4274), (4276, 4276), (4278, 4278),
    (4280, 4280), (4282, 4282), (4284, 4284), (4286, 4286), (4288, 4288),
    (4290, 4290), (4292, 4292), (4294, 4294), (4296, 4296), (4298, 4298),
    (4300, 4300), (4302, 4302), (4304, 4304), (4306, 4306), (4308, 4308),
    (4310, 4310), (4312, 4312), (4314, 4314), (4316, 4316), (4318, 4318),
    (4320, 4320), (4322, 4322), (4324, 4324), (4326, 4326), (4328, 4328),
    (4330, 4330), (4332, 4332), (4334, 4334), (4336, 4336), (4338, 4338),
    (4340, 4340), (4342, 4342), (4344, 4344), (4346, 4346), (4348, 4348),
    (4350, 4350), (4352, 4352), (4354, 4354), (4356, 4356), (4358, 4358),
    (4360, 4360), (4362, 4362), (4364, 4364), (4366, 4366), (4368, 4368),
    (4370, 4370), (4372, 4372), (4374, 4374), (4376, 4376), (4378, 4378),
    (4380, 4380), (4382, 4382), (4384, 4384), (4386, 4386), (4388, 4388),
    (4390, 4390), (4392, 4392), (4394, 4394), (4396, 4396), (4398, 4398),
    (4400, 4400), (4402, 4402), (4404, 4404), (4406, 4406), (4408, 4408),
    (4410, 4410), (4412, 4412), (4414, 4414), (4416, 4416), (4418, 4418),
    (4420, 4420), (4422, 4422), (4424, 4424), (4426, 4426), (4428, 4428),
    (4430, 4430), (4432, 4432), (4434, 4434), (4436, 4436), (4438, 4438),
    (4440, 4440), (4442, 4442), (4444, 4444), (4446, 4446), (4448, 4448),
    (4450, 4450), (4452, 4452), (4454, 4454), (4456, 4456), (4458, 4458),
    (4460, 4460), (4462, 4462), (4464, 4464), (4466, 4466), (4468, 4468),
    (4470, 4470), (4472, 4472), (4474, 4474), (4476, 4476), (4478, 4478),
    (4480, 4480), (4482, 4482), (4484, 4484), (4486, 4486), (4488, 4488),
    (4490, 4490), (4492, 4492), (4494, 4494), (4496, 4496), (4498, 4498),
    (4500, 4500), (4502, 4502), (4504, 4504), (4506, 4506), (4508, 4508),
    (4510, 4510), (4512, 4512), (4514, 4514), (4516, 4516), (4518, 4518),
    (4520, 4520), (4522, 4522), (4524, 4524), (4526, 4526), (4528, 4528),
    (4530, 4530), (4532, 4532), (4534, 4534), (4536, 4536), (4538, 4538),
    (4540, 4540), (4542, 4542), (4544, 4544), (4546, 4546), (4548, 4548),
    (4550, 4550), (4552, 4552), (4554, 4554), (4556, 4556), (4558, 4558),
    (4560, 4560), (4562, 4562), (4564, 4564), (4566, 4566), (4568, 4568),
    (4570, 4570), (4572, 4572), (4574, 4574), (4576, 4576), (4578, 4578),
    (4580, 4580), (4582, 4582), (4584, 4584), (4586, 4586), (4588, 4588),
    (4590, 4590), (4592, 4592), (4594, 4594), (4596, 4596), (4598, 4598),
    (4600, 4600), (4602, 4602), (4604, 4604), (4606, 4606), (4608, 4608),
    (4610, 4610), (4612, 4612), (4614, 4614), (4616, 4616), (4618, 4618),
    (4620, 4620), (4622, 4622), (4624, 4624), (4626, 4626), (4628, 4628),
    (4630, 4630), (4632, 4632), (4634, 4634), (4636, 4636), (4638, 4638),
    (4640, 4640), (4642, 4642), (4644, 4644), (4646, 4646), (4648, 4648),
    (4650, 4650), (4652, 4652), (4654, 4654), (4656, 4656), (4658, 4658),
    (4660, 4660), (4662, 4662), (4664, 4664), (4666, 4666), (4668, 4668),
    (4670, 4670), (4672, 4672), (4674, 4674), (4676, 4676), (4678, 4678),
    (4680, 4680), (4682, 4682), (4684, 4684), (4686, 4686), (4688, 4688),
    (4690, 4690), (4692, 4692), (4694, 4694), (4696, 4696), (4698, 4698),
    (4700, 4700), (4702, 4702), (4704, 4704), (4706, 4706), (4708, 4708),
    (4710, 4710), (4712, 4712), (4714, 4714), (4716, 4716), (4718, 4718),
    (4720, 4720), (4722, 4722), (4724, 4724), (4726, 4726), (4728, 4728),
    (4730, 4730), (4732, 4732), (4734, 4734), (4736, 4736), (4738, 4738),
    (4740, 4740), (4742, 4742), (4744, 4744), (4746, 4746), (4748, 4748),
    (4750, 4750), (4752, 4752), (4754, 4754), (4756, 4756), (4758, 4758),
    (4760, 4760), (4762, 4762), (4764, 4764), (4766, 4766), (4768, 4768),
    (4770, 4770), (4772, 4772), (4774, 4774), (4776, 4776), (4778, 4778),
    (4780, 4780), (4782, 4782), (4784, 4784), (4786, 4786), (4788, 4788),
    (4790, 4790), (4792, 4792), (4794, 4794), (4796, 4796), (4798, 4798),
    (4800, 4800), (4802, 4802), (4804, 4804), (4806, 4806), (4808, 4808),
    (4810, 4810), (4812, 4812), (4814, 4814), (4816, 4816), (4818, 4818),
    (4820, 4820), (4822, 4822), (4824, 4824), (4826, 4826), (4828, 4828),
    (4830, 4830), (4832, 4832), (4834, 4834), (4836, 4836), (4838, 4838),
    (4840, 4840), (4842, 4842), (4844, 4844), (4846, 4846), (4848, 4848),
    (4850, 4850), (4852, 4852), (4854, 4854), (4856, 4856), (4858, 4858),
    (4860, 4860), (4862, 4862), (4864, 4864), (4866, 4866), (4868, 4868),
    (4870, 4870), (4872, 4872), (4874, 4874), (4876, 4876), (4878, 4878),
    (4880, 4880), (4882, 4882), (4884, 4884), (4886, 4886), (4888, 4888),
    (4890, 4890), (4892, 4892), (4894, 4894), (4896, 4896), (4898, 4898),
    (4900, 4900), (4902, 4902), (4904, 4904), (4906, 4906), (4908, 4908),
    (4910, 4910), (4912, 4912), (4914, 4914), (4916, 4916), (4918, 4918),
    (4920, 4920), (4922, 4922), (5463, 5463), (5465, 5465), (5467, 5467),
    (5469, 5469), (5471, 5471), (5473, 5473), (5475, 5475), (5477, 5477),
    (5479, 5479), (5481, 5481), (5483, 5483), (5485, 5485), (5487, 5487),
    (5489, 5489), (5491, 5491), (5493, 5493), (5495, 5495), (5497, 5497),
    (5499, 5499), (5501, 5501), (5503, 5503), (5505, 5505), (5507, 5507),
    (5509, 5509), (5511, 5511), (5513, 5513), (5515, 5515), (5517, 5517),
    (5519, 5519), (5521, 5521), (5523, 5523), (5525, 5525), (5527, 5527),
    (5529, 5529), (5531, 5531), (5533, 5533), (5535, 5535), (5537, 5537),
    (5539, 5539), (5541, 5541), (5543, 5543), (5545, 5545), (5547, 5547),
    (5549, 5549), (5551, 5551), (5553, 5553), (5555, 5555), (5557, 5557),
    (5559, 5559), (5561, 5561), (5563, 5563), (5565, 5565), (6891, 6891),
    (6893, 6893), (6895, 6895), (6897, 6897), (6899, 6899), (6901, 6901),
    (6903, 6903), (6905, 6905), (6907, 6907), (6909, 6909), (6911, 6911),
    (6913, 6913), (6915, 6915), (6917, 6917), (6919, 6919), (6921, 6921),
    (6923, 6923), (6925, 6925), (6927, 6927), (6929, 6929), (6931, 6931),
    (6933, 6933), (6935, 6935), (6937, 6937), (6939, 6939), (6941, 6941),
    (6943, 6943), (6945, 6945), (6947, 6947), (6949, 6949), (6951, 6951),
    (6953, 6953), (6955, 6955), (6957, 6957), (6959, 6959), (6961, 6961),
    (6963, 6963), (6965, 6965), (6967, 6967), (6969, 6969), (6971, 6971),
    (6973, 6973), (6975, 6975), (6977, 6977), (6979, 6979), (6981, 6981),
    (6983, 6983), (6985, 6985), (6987, 6987), (6989, 6989), (6991, 6991),
    (6993, 6993), (6995, 6995), (6997, 6997), (6999, 6999), (7001, 7001),
    (7003, 7003), (7005, 7005), (7007, 7007), (7009, 7009), (7011, 7011),
    (7013, 7013), (7015, 7015), (7017, 7017), (7019, 7019), (7021, 7021),
    (7023, 7023), (7025, 7025), (7027, 7027), (7029, 7029), (7031, 7031),
    (7033, 7033), (7035, 7035), (7037, 7037), (7039, 7039), (7041, 7041),
    (7043, 7043), (7045, 7045), (7047, 7047), (7049, 7049), (7051, 7051),
    (7053, 7053), (7055, 7055), (7057, 7057), (7059, 7059), (7061, 7061),
    (7063, 7063), (7065, 7065), (7067, 7067), (7069, 7069), (7071, 7071),
    (7073, 7073), (7075, 7075), (7077, 7077), (7079, 7079), (7081, 7081),
    (7083, 7083), (7085, 7085), (7087, 7087), (7089, 7089), (7091, 7091),
    (7093, 7093), (7095, 7095), (7097, 7097), (7099, 7099), (7101, 7101),
    (7103, 7103), (7105, 7105), (7107, 7107), (7109, 7109), (7111, 7111),
    (7113, 7113), (7115, 7115), (7117, 7117), (7119, 7119), (7121, 7121),
    (7123, 7123), (7125, 7125), (7127, 7127), (7129, 7129), (7131, 7131),
    (7133, 7133), (7135, 7135), (7137, 7137), (7139, 7139), (7141, 7141),
    (7143, 7143), (7145, 7145), (7147, 7147), (7149, 7149), (7151, 7151),
    (7153, 7153), (7155, 7155), (7157, 7157), (7159, 7159), (7161, 7161),
    (7163, 7163), (7165, 7165), (7167, 7167), (7169, 7169), (7171, 7171),
    (7173, 7173), (7175, 7175), (7177, 7177), (7179, 7179), (7181, 7181),
    (7183, 7183), (7185, 7185), (7187, 7187), (7189, 7189), (7191, 7191),
    (7193, 7193), (7195, 7195), (7197, 7197), (7199, 7199), (7201, 7201),
    (7203, 7203), (7205, 7205), (7207, 7207), (7209, 7209), (7211, 7211),
    (7213, 7213), (7215, 7215), (7217, 7217), (7219, 7219), (7221, 7221),
    (7223, 7223), (7225, 7225), (7227, 7227), (7229, 7229), (7231, 7231),
    (7233, 7233), (7235, 7235), (7237, 7237), (7239, 7239), (7241, 7241),
    (7307, 7307), (7309, 7309), (7311, 7311), (7313, 7313), (7315, 7315),
    (7317, 7317), (7319, 7319), (7321, 7321), (7323, 7323), (7325, 7325),
    (7327, 7327), (7329, 7329), (7331, 7331), (7333, 7333), (7335, 7335),
    (7337, 7337), (7339, 7339), (7341, 7341), (7343, 7343), (7345, 7345),
    (7347, 7347), (7349, 7349), (7351, 7351), (7353, 7353), (7355, 7355),
    (7357, 7357), (7359, 7359), (7361, 7361), (7363, 7363), (7365, 7365),
    (7367, 7367), (7369, 7369), (7371, 7371), (7373, 7373), (7375, 7375),
    (7377, 7377), (7379, 7379), (7381, 7381), (7383, 7383), (7385, 7385),
    (7387, 7387), (7389, 7389), (7391, 7391), (7393, 7393), (7395, 7395),
    (7397, 7397), (7399, 7399), (7401, 7401), (7403, 7403), (7405, 7405),
    (7407, 7407), (7409, 7409), (7411, 7411), (7413, 7413), (7415, 7415),
    (7417, 7417), (7419, 7419), (7421, 7421), (7423, 7423), (7425, 7425),
    (7427, 7427), (7429, 7429), (7431, 7431), (7433, 7433), (7435, 7435),
    (7437, 7437), (7439, 7439), (7441, 7441), (7443, 7443), (7445, 7445),
    (7447, 7447), (7449, 7449), (7451, 7451), (7453, 7453), (7455, 7455),
    (7457, 7457), (7459, 7459), (7461, 7461), (7463, 7463), (7465, 7465),
    (7467, 7467), (7469, 7469), (7471, 7471), (7473, 7473), (7475, 7475),
    (7477, 7477), (7479, 7479), (7481, 7481), (7483, 7483), (7485, 7485),
    (7487, 7487), (7489, 7489), (7491, 7491), (7493, 7493), (7495, 7495),
    (7497, 7497), (7499, 7499), (7501, 7501), (7503, 7503), (7505, 7505),
    (7507, 7507), (7509, 7509), (7511, 7511), (7513, 7513), (7515, 7515),
    (7517, 7517), (7519, 7519), (7521, 7521), (7523, 7523), (7525, 7525),
    (7527, 7527), (7529, 7529), (7531, 7531), (7533, 7533), (7535, 7535),
    (7537, 7537), (7539, 7539), (7541, 7541), (7543, 7543), (7545, 7545),
    (7547, 7547), (7549, 7549), (7551, 7551), (7553, 7553), (7555, 7555),
    (7557, 7557), (7559, 7559), (7561, 7561), (7563, 7563), (7565, 7565),
    (7567, 7567), (7569, 7569), (7571, 7571), (7573, 7573), (7575, 7575),
    (7577, 7577), (7579, 7579), (7581, 7581), (7583, 7583), (7585, 7585),
    (7587, 7587), (7589, 7589), (7591, 7591), (7593, 7593), (7595, 7595),
    (7597, 7597), (7599, 7599), (7601, 7601), (7603, 7603), (7605, 7605),
    (7607, 7607), (7609, 7609), (7611, 7611), (7613, 7613), (7615, 7615),
    (7617, 7617), (7619, 7619), (7621, 7621), (7623, 7623), (7625, 7625),
    (7627, 7627), (7629, 7629), (7631, 7631), (7633, 7633), (7635, 7635),
    (7637, 7637), (7639, 7639), (7641, 7641), (7643, 7643), (7645, 7645),
    (7647, 7647), (7649, 7649), (7651, 7651), (7653, 7653), (7655, 7655),
    (7657, 7657), (7659, 7659), (7661, 7661), (7663, 7663), (7665, 7665),
    (7667, 7667), (7669, 7669), (7671, 7671), (7673, 7673), (7675, 7675),
    (7677, 7677), (7679, 7679), (7681, 7681), (7683, 7683), (7685, 7685),
    (7687, 7687), (7689, 7689), (7691, 7691), (7693, 7693), (7695, 7695),
    (7697, 7697), (7699, 7699), (7701, 7701), (7703, 7703), (7705, 7705),
    (7707, 7707), (7709, 7709), (7711, 7711), (7713, 7713), (7715, 7715),
    (7717, 7717), (7719, 7719), (7721, 7721), (7723, 7723), (7725, 7725),
    (7727, 7727), (7729, 7729), (7731, 7731), (7733, 7733), (7735, 7735),
    (7737, 7737), (7739, 7739), (7741, 7741), (7743, 7743), (7745, 7745),
    (7747, 7747), (7749, 7749), (7751, 7751), (7753, 7753), (7755, 7755),
    (7757, 7757), (7759, 7759), (7761, 7761), (7763, 7763), (7765, 7765),
    (7767, 7767), (7769, 7769), (7771, 7771), (7773, 7773), (7775, 7775),
    (7777, 7777), (7779, 7779), (7781, 7781), (7783, 7783), (7785, 7785),
    (7787, 7787), (7789, 7789), (7791, 7791), (7793, 7793), (7795, 7795),
    (7797, 7797), (7799, 7799), (7801, 7801), (7803, 7803), (7805, 7805),
    (7807, 7807), (7809, 7809), (7811, 7811), (7813, 7813), (7815, 7815),
    (7817, 7817), (7819, 7819), (7821, 7821), (7823, 7823), (7825, 7825),
    (7827, 7827), (7829, 7829), (7831, 7831), (7833, 7833), (7835, 7835),
    (7837, 7837), (7839, 7839), (7841, 7841), (7843, 7843), (7845, 7845),
    (7847, 7847), (7849, 7849), (7851, 7851), (7853, 7853), (7855, 7855),
    (7857, 7857), (7859, 7859), (7861, 7861), (7863, 7863), (7865, 7865),
    (7867, 7867), (7869, 7869), (7871, 7871), (7873, 7873), (7875, 7875),
    (7877, 7877), (7879, 7879), (7881, 7881), (7883, 7883), (7885, 7885),
    (7887, 7887), (7889, 7889), (7891, 7891), (7893, 7893), (7895, 7895),
    (7897, 7897), (7899, 7899), (7901, 7901), (7903, 7903), (7905, 7905),
    (7907, 7907), (7909, 7909), (7911, 7911), (7913, 7913), (7915, 7915),
    (7917, 7917), (7919, 7919), (7921, 7921), (7923, 7923), (7925, 7925),
    (7927, 7927), (7929, 7929), (7931, 7931), (7933, 7933), (7935, 7935),
    (7937, 7937), (7939, 7939), (7941, 7941), (7943, 7943), (7945, 7945),
    (7947, 7947), (7949, 7949), (7951, 7951), (7953, 7953), (7955, 7955),
    (7957, 7957), (7959, 7959), (7961, 7961), (7963, 7963), (7965, 7965),
    (7967, 7967), (7969, 7969), (7971, 7971), (7973, 7973), (7975, 7975),
    (7977, 7977), (7979, 7979), (7981, 7981), (7983, 7983), (7985, 7985),
    (7987, 7987), (7989, 7989), (7991, 7991), (7993, 7993), (7995, 7995),
    (7997, 7997), (7999, 7999), (8001, 8001), (8003, 8003), (8005, 8005),
    (8007, 8007), (8009, 8009), (8011, 8011), (8013, 8013), (8015, 8015),
    (8017, 8017), (8019, 8019), (8021, 8021), (8023, 8023), (8025, 8025),
    (8027, 8027), (8029, 8029), (8031, 8031), (8033, 8033), (8035, 8035),
    (8037, 8037), (8039, 8039), (8041, 8041), (8043, 8043), (8045, 8045),
    (8047, 8047), (8049, 8049), (8051, 8051), (8053, 8053), (8055, 8055),
    (8057, 8057), (8059, 8059), (8061, 8061), (8063, 8063), (8065, 8065),
    (8067, 8067), (8069, 8069), (8071, 8071), (8073, 8073), (8075, 8075),
    (8077, 8077), (8079, 8079), (8081, 8081), (8083, 8083), (8085, 8085),
    (8087, 8087), (8089, 8089), (8091, 8091), (8093, 8093), (8095, 8095),
    (8097, 8097), (8099, 8099), (8101, 8101), (8103, 8103), (8105, 8105),
    (8107, 8107), (8109, 8109), (8111, 8111), (8113, 8113), (8115, 8115),
    (8117, 8117), (8119, 8119), (8121, 8121), (8123, 8123), (8125, 8125),
    (8127, 8127), (8129, 8129), (8131, 8131), (8133, 8133), (8135, 8135),
    (8137, 8137), (8139, 8139), (8141, 8141), (8143, 8143), (8145, 8145),
    (8147, 8147), (8149, 8149), (8151, 8151), (8153, 8153), (8155, 8155),
    (8157, 8157), (8159, 8159), (8161, 8161), (8163, 8163), (8165, 8165),
    (8167, 8167), (8169, 8169), (8171, 8171), (8173, 8173), (8175, 8175),
    (8177, 8177), (8179, 8179), (8181, 8181), (8183, 8183), (8185, 8185),
    (8187, 8187), (8189, 8189), (8191, 8191), (8193, 8193), (8195, 8195),
    (8197, 8197), (8199, 8199), (8201, 8201), (8203, 8203), (8205, 8205),
    (8207, 8207), (8209, 8209), (8211, 8211), (8213, 8213), (8215, 8215),
    (8217, 8217), (8219, 8219), (8221, 8221), (8223, 8223), (8225, 8225),
    (8227, 8227), (8229, 8229), (8231, 8231), (8233, 8233), (8235, 8235),
    (8237, 8237), (8239, 8239), (8241, 8241), (8243, 8243), (8245, 8245),
    (8247, 8247), (8249, 8249), (8251, 8251), (8253, 8253), (8255, 8255),
    (8257, 8257), (8259, 8259), (8261, 8261), (8263, 8263), (8265, 8265),
    (8267, 8267), (8269, 8269), (8271, 8271), (8273, 8273), (8275, 8275),
    (8277, 8277), (8279, 8279), (8281, 8281), (8283, 8283), (8285, 8285),
    (8287, 8287), (8289, 8289), (8291, 8291), (8293, 8293), (8295, 8295),
    (8297, 8297), (8299, 8299), (8301, 8301), (8303, 8303), (8305, 8305),
    (8307, 8307), (8309, 8309), (8311, 8311), (8313, 8313), (8315, 8315),
    (8317, 8317), (8319, 8319), (8321, 8321), (8323, 8323), (8325, 8325),
    (8327, 8327), (8329, 8329), (8331, 8331), (8333, 8333), (8335, 8335),
    (8337, 8337), (8339, 8339), (8341, 8341), (8343, 8343), (8345, 8345),
    (8347, 8347), (8349, 8349), (8351, 8351), (8353, 8353), (8355, 8355),
    (8357, 8357), (8359, 8359), (8361, 8361), (8363, 8363), (8365, 8365),
    (8367, 8367), (8369, 8369), (8371, 8371), (8373, 8373), (8375, 8375),
    (8377, 8377), (8379, 8379), (8381, 8381), (8383, 8383), (8385, 8385),
    (8387, 8387), (8389, 8389), (8391, 8391), (8393, 8393), (8395, 8395),
    (8397, 8397), (8399, 8399), (8401, 8401), (8403, 8403), (8405, 8405),
    (8407, 8407), (8409, 8409), (8411, 8411), (8413, 8413), (8415, 8415),
    (8417, 8417), (8419, 8419), (8421, 8421), (8423, 8423), (8425, 8425),
    (8427, 8427), (8429, 8429), (8431, 8431), (8433, 8433), (8435, 8435),
    (8437, 8437), (8635, 8636), (8639, 8640), (8643, 8644), (8647, 8648),
    (8651, 8652), (8655, 8656), (8659, 8660), (8663, 8664), (8784, 8784),
    (8786, 8786), (8788, 8788), (8790, 8790), (8792, 8792), (8794, 8794),
    (8796, 8796), (8798, 8798), (8800, 8800), (8802, 8802), (8804, 8804),
    (8806, 8806), (8808, 8808), (8810, 8810), (8812, 8812), (8814, 8814),
    (8816, 8816), (8818, 8818), (8820, 8820), (8822, 8822), (8824, 8824),
    (8826, 8826), (8828, 8828), (8830, 8830), (8832, 8832), (8834, 8834),
    (8836, 8836), (8838, 8838), (8840, 8840), (8842, 8842), (8844, 8844),
    (8846, 8846), (8848, 8848), (8850, 8850), (8852, 8852), (8854, 8854),
    (8856, 8856), (8858, 8858), (8860, 8860), (8862, 8862), (8864, 8864),
    (8866, 8866), (8868, 8868), (8870, 8870), (8872, 8872), (8874, 8874),
    (8876, 8876), (8878, 8878), (8880, 8880), (8882, 8882), (8884, 8884),
    (8886, 8886), (8888, 8888), (8890, 8890), (8892, 8892), (8894, 8894),
    (8896, 8896), (8898, 8898), (8900, 8900), (8902, 8902), (8904, 8904),
    (8906, 8906), (8908, 8908), (8910, 8910), (8912, 8912), (8914, 8914),
    (8916, 8916), (8918, 8918), (8920, 8920), (8922, 8922), (8924, 8924),
    (8926, 8926), (8928, 8928), (8930, 8930), (8932, 8932), (8934, 8934),
    (8936, 8936), (8938, 8938), (8940, 8940), (8942, 8942), (8944, 8944),
    (8946, 8946), (8948, 8948), (8950, 8950), (8952, 8952), (8954, 8954),
    (8956, 8956), (8958, 8958), (8960, 8960), (8962, 8962), (8964, 8964),
    (8966, 8966), (8968, 8968), (8970, 8970), (8972, 8972), (8974, 8974),
    (8976, 8976), (8978, 8978), (8980, 8980), (8982, 8982), (8984, 8984),
    (8986, 8986), (8988, 8988), (8990, 8990), (8992, 8992), (8994, 8994),
    (8996, 8996), (8998, 8998), (9000, 9000), (9002, 9002), (9004, 9004),
    (9006, 9006), (9008, 9008), (9010, 9010), (9012, 9012), (9014, 9014),
    (9016, 9016), (9018, 9018), (9020, 9020), (9022, 9022), (9024, 9024),
    (9026, 9026), (9028, 9028), (9030, 9030), (9032, 9032), (9034, 9034),
    (9036, 9036), (9038, 9038), (9040, 9040), (9042, 9042), (9044, 9044),
    (9046, 9046), (9048, 9048), (9050, 9050), (9052, 9052), (9054, 9054),
    (9056, 9056), (9058, 9058), (9060, 9060), (9062, 9062), (9064, 9064),
    (9066, 9066), (9068, 9068), (9070, 9070), (9072, 9072), (9074, 9074),
    (9076, 9076), (9078, 9078), (9080, 9080), (9082, 9082), (9084, 9084),
    (9086, 9086), (9088, 9088), (9090, 9090), (9092, 9092), (9094, 9094),
    (9096, 9096), (9098, 9098), (9100, 9100), (9102, 9102), (9104, 9104),
    (9106, 9106), (9108, 9108), (9110, 9110), (9112, 9112), (9114, 9114),
    (9116, 9116), (9118, 9118), (9120, 9120), (9122, 9122), (9124, 9124),
    (9126, 9126), (9128, 9128), (9130, 9130), (9132, 9132), (9134, 9134),
    (9136, 9136), (9138, 9138), (9140, 9140), (9142, 9142), (9144, 9144),
    (9146, 9146), (9148, 9148), (9150, 9150), (9152, 9152), (9154, 9154),
    (9156, 9156), (9158, 9158), (9160, 9160), (9162, 9162), (9164, 9164),
    (9166, 9166), (9168, 9168), (9170, 9170), (9172, 9172), (9174, 9174),
    (9176, 9176), (9178, 9178), (9180, 9180), (9182, 9182), (9184, 9184),
    (9186, 9186), (9188, 9188), (9190, 9190), (9192, 9192), (9194, 9194),
    (9196, 9196), (9198, 9198), (9200, 9200), (9202, 9202), (9204, 9204),
    (9206, 9206), (9208, 9208), (9210, 9210), (9212, 9212), (9214, 9214),
    (9216, 9216), (9218, 9218), (9220, 9220), (9222, 9222), (9224, 9224),
    (9226, 9226), (9228, 9228), (9230, 9230), (9232, 9232), (9234, 9234),
    (9236, 9236), (9238, 9238), (9240, 9240), (9242, 9242), (9244, 9244),
    (9246, 9246), (9248, 9248), (9250, 9250), (9252, 9252), (9254, 9254),
    (9256, 9256), (9258, 9258), (9260, 9260), (9262, 9262), (9264, 9264),
    (9266, 9266), (9268, 9268), (9270, 9270), (9272, 9272), (9274, 9274),
    (9276, 9276), (9278, 9278), (9280, 9280), (9282, 9282), (9284, 9284),
    (9286, 9286), (9288, 9288), (9290, 9290), (9292, 9292), (9294, 9294),
    (9296, 9296), (9298, 9298), (9300, 9300), (9302, 9302), (9304, 9304),
    (9306, 9306), (9308, 9308), (9310, 9310), (9312, 9312), (9314, 9314),
    (9316, 9316), (9318, 9318), (9320, 9320), (9322, 9322), (9324, 9324),
    (9326, 9326), (9328, 9328), (9330, 9330), (9332, 9332), (9334, 9334),
    (9336, 9336), (9338, 9338), (9340, 9340), (9342, 9342), (9344, 9344),
    (9346, 9346), (9348, 9348), (9350, 9350), (9352, 9352), (9354, 9354),
    (9356, 9356), (9358, 9358), (9360, 9360), (9362, 9362), (9364, 9364),
    (9366, 9366), (9368, 9368), (9370, 9370), (9372, 9372), (9374, 9374),
    (9376, 9376), (9378, 9378), (9380, 9380), (9382, 9382), (9384, 9384),
    (9386, 9386), (9388, 9388), (9390, 9390), (9392, 9392), (9394, 9394),
    (9396, 9396), (9398, 9398), (9400, 9400), (9402, 9402), (9404, 9404),
    (9406, 9406), (9408, 9408), (9410, 9410), (9412, 9412), (9414, 9414),
    (9416, 9416), (9418, 9418), (9420, 9420), (9422, 9422), (9424, 9424),
    (9426, 9426), (9428, 9428), (9430, 9430), (9432, 9432), (9434, 9434),
    (9436, 9436), (9438, 9438), (9440, 9440), (9442, 9442), (9444, 9444),
    (9446, 9446), (9448, 9448), (9450, 9450), (9452, 9452), (9454, 9454),
    (9456, 9456), (9458, 9458), (9460, 9460), (9462, 9462), (9464, 9464),
    (9466, 9466), (9468, 9468), (9470, 9470), (9472, 9472), (9474, 9474),
    (9476, 9476), (9478, 9478), (9480, 9480), (9482, 9482), (9484, 9484),
    (9486, 9486), (9692, 9693), (9696, 9697), (9700, 9701), (9704, 9705),
    (9708, 9709), (9712, 9713), (9716, 9717), (9720, 9721), (9724, 9725),
    (9728, 9729), (9732, 9733), (9736, 9737), (9740, 9741), (9744, 9745),
    (9748, 9749), (9752, 9753), (9756, 9757), (9760, 9761), (9764, 9765),
    (9768, 9769), (9772, 9773), (9776, 9777), (9780, 9781), (9784, 9785),
    (9788, 9789), (9792, 9793), (9796, 9797), (9800, 9801), (9804, 9805),
    (9808, 9809), (9812, 9813), (9816, 9817), (9820, 9821), (9824, 9825),
    (9828, 9829), (9832, 9833), (9836, 9837), (9840, 9841), (9844, 9845),
    (9848, 9849), (9852, 9853), (9856, 9857), (9860, 9861), (9864, 9865),
    (9868, 9869), (9872, 9873), (9876, 9877), (9880, 9881), (9884, 9885),
    (9888, 9889), (9892, 9893), (9896, 9897), (9900, 9901), (9904, 9905),
    (9908, 9909), (9912, 9913), (9916, 9917), (9920, 9921), (9924, 9925),
    (9928, 9929), (9932, 9933), (9936, 9937), (9940, 9941), (9944, 9945),
    (9948, 9949), (9952, 9953), (9956, 9957), (9960, 9961), (9964, 9965),
    (9968, 9969), (9972, 9973), (9976, 9977), (9980, 9980), (9982, 9982),
    (9984, 9984), (9986, 9986), (9988, 9988), (9990, 9990), (9992, 9992),
    (9994, 9994), (9996, 9996), (9998, 9998), (10000, 10000), (10002, 10002),
    (10004, 10004), (10006, 10006), (10008, 10008), (10010, 10010), (10012, 10012),
    (10014, 10014), (10016, 10016), (10018, 10018), (10020, 10020), (10022, 10022),
    (10024, 10024), (10026, 10026), (10028, 10028), (10030, 10030), (10032, 10032),
    (10034, 10035), (10038, 10039), (10042, 10043), (10046, 10047), (10050, 10051),
    (10054, 10055), (10058, 10059), (10062, 10063), (10124, 10125), (10128, 10129),
    (10132, 10133), (10136, 10137), (10140, 10141), (10144, 10145), (10148, 10149),
    (10152, 10153), (10156, 10157), (10160, 10161), (10164, 10165), (10168, 10169),
    (10172, 10173), (10176, 10177), (10180, 10181), (10184, 10185), (10188, 10189),
    (10192, 10193), (10196, 10197), (10200, 10201), (10204, 10205), (10208, 10209),
    (10212, 10213), (10216, 10217), (10220, 10221), (10224, 10225), (10228, 10229),
    (10232, 10233), (10236, 10237), (10240, 10241), (10244, 10245), (10248, 10249),
    (10252, 10253), (10256, 10257), (10260, 10261), (10264, 10265), (10268, 10269),
    (10272, 10273), (10276, 10277), (10280, 10281), (10284, 10285), (10288, 10289),
    (10292, 10293), (10296, 10297), (10300, 10301), (10304, 10305), (10308, 10309),
    (10312, 10313), (10316, 10317), (10320, 10321), (10324, 10325), (10328, 10329),
    (10332, 10333), (10336, 10337), (10340, 10341), (10344, 10345), (10348, 10349),
    (10352, 10353), (10356, 10357), (10360, 10361), (10364, 10365), (10368, 10369),
    (10372, 10373), (10376, 10377), (10412, 10412), (10414, 10414), (10416, 10416),
    (10418, 10418), (10420, 10420), (10422, 10422), (10424, 10424), (10426, 10426),
    (10428, 10428), (10430, 10430), (10432, 10432), (10434, 10434), (10436, 10436),
    (10438, 10438), (10440, 10440), (10442, 10442), (10444, 10444), (10446, 10446),
    (10448, 10448), (10450, 10450), (10452, 10452), (10454, 10454), (10456, 10456),
    (10458, 10458), (10460, 10460), (10462, 10462), (10464, 10464), (10466, 10466),
    (10468, 10468), (10470, 10470), (10472, 10472), (10474, 10474), (10476, 10476),
    (10478, 10478), (10480, 10480), (10482, 10482), (10484, 10484), (10486, 10486),
    (10488, 10488), (10490, 10490), (10492, 10492), (10494, 10494), (10496, 10496),
    (10498, 10498), (10500, 10500), (10502, 10502), (10504, 10504), (10506, 10506),
    (10508, 10508), (10510, 10510), (10512, 10512), (10514, 10514), (10516, 10516),
    (10518, 10518), (10520, 10520), (10522, 10522), (10524, 10524), (10526, 10526),
    (10528, 10528), (10530, 10530), (10532, 10532), (10534, 10534), (10536, 10536),
    (10538, 10538), (10540, 10540), (10542, 10542), (10544, 10544), (10546, 10546),
    (10548, 10548), (10550, 10550), (10552, 10552), (10554, 10554), (10556, 10556),
    (10558, 10558), (10560, 10560), (10562, 10562), (10564, 10564), (10566, 10566),
    (10568, 10568), (10570, 10570), (10572, 10572), (10574, 10574), (10576, 10576),
    (10578, 10578), (10580, 10580), (10582, 10582), (10584, 10584), (10586, 10586),
    (10588, 10588), (10590, 10590), (10592, 10592), (10594, 10594), (10596, 10596),
    (10598, 10598), (10600, 10600), (10602, 10602), (10604, 10604), (10606, 10606),
    (10608, 10608), (10610, 10610), (10612, 10612), (10614, 10614), (10616, 10616),
    (10618, 10618), (10620, 10620), (10622, 10622), (10624, 10624), (10626, 10626),
    (10628, 10628), (10630, 10630), (10632, 10632), (10634, 10634), (10636, 10636),
    (10638, 10638), (10640, 10640), (10642, 10642), (10644, 10644), (10646, 10646),
    (10648, 10648), (10650, 10650), (10657, 10657), (10659, 10659), (10661, 10661),
    (10663, 10663), (10665, 10665), (10667, 10667), (10669, 10669), (10671, 10671),
    (10673, 10673), (10675, 10675), (10677, 10677), (10679, 10679), (10681, 10681),
    (10683, 10683), (10685, 10685), (10687, 10687), (10689, 10689), (10691, 10691),
    (10693, 10693), (10695, 10695), (10697, 10697), (10699, 10699), (10701, 10701),
    (10703, 10703), (10705, 10705), (10707, 10707), (10709, 10709), (10711, 10711),
    (10713, 10713), (10715, 10715), (10717, 10717), (10719, 10719), (10721, 10721),
    (10723, 10723), (10725, 10725), (10727, 10727), (10729, 10729), (10731, 10731),
    (10733, 10733), (10735, 10735), (10737, 10737), (10739, 10739), (10741, 10741),
    (10743, 10745), (10749, 10751), (10755, 10757), (10761, 10763), (10767, 10769),
    (10773, 10775), (10779, 10781), (10785, 10787), (10791, 10793), (10797, 10799),
    (10803, 10805), (10809, 10811), (10815, 10817), (10821, 10823), (10827, 10829),
    (10833, 10835), (10839, 10841), (10845, 10847), (10851, 10853), (10857, 10859),
    (10863, 10865), (10869, 10871), (10875, 10877), (10881, 10883), (10887, 10889),
    (10893, 10895), (10899, 10901), (10905, 10907), (10911, 10913), (10917, 10919),
    (10923, 10925), (10929, 10931), (10935, 10937), (10941, 10943), (10947, 10949),
    (10953, 10955), (10959, 10961), (10965, 10967), (10971, 10973), (10977, 10979),
    (10983, 10985), (10989, 10991), (10995, 10997), (11001, 11003), (11007, 11009),
    (11013, 11015), (11019, 11021), (11025, 11027), (11031, 11033), (11037, 11039),
    (11043, 11045), (11049, 11051), (11055, 11057), (11061, 11063), (11069, 11070),
    (11073, 11074), (11077, 11078), (11081, 11082), (11085, 11086), (11089, 11090),
    (11093, 11094), (11097, 11098), (11101, 11101), (11103, 11103), (11105, 11105),
    (11107, 11107), (11109, 11109), (11111, 11111), (11113, 11113), (11115, 11115),
    (11117, 11117), (11119, 11119), (11121, 11121), (11123, 11123), (11125, 11125),
    (11127, 11127), (11129, 11129), (11131, 11131), (11133, 11133), (11135, 11135),
    (11137, 11137), (11139, 11139), (11141, 11141), (11143, 11143), (11145, 11145),
    (11147, 11147), (11149, 11149), (11151, 11151), (11153, 11153), (11155, 11155),
    (11157, 11157), (11159, 11159), (11161, 11161), (11163, 11163), (11165, 11165),
    (11167, 11167), (11169, 11169), (11171, 11171), (11173, 11173), (11175, 11175),
    (11177, 11177), (11179, 11179), (11235, 11235), (11237, 11237), (11239, 11239),
    (11241, 11241), (11243, 11243), (11245, 11245), (11247, 11247), (11249, 11249),
    (11251, 11251), (11253, 11253), (11255, 11255), (11257, 11257), (11259, 11259),
    (11261, 11261), (11263, 11263), (11265, 11265), (11267, 11267), (11269, 11269),
    (11271, 11271), (11273, 11273), (11275, 11275), (11277, 11277), (11279, 11279),
    (11281, 11281), (11283, 11283), (11285, 11285), (11287, 11287), (11289, 11289),
    (11291, 11291), (11293, 11293), (11295, 11295), (11297, 11297), (11299, 11299),
    (11301, 11301), (11303, 11303), (11305, 11305), (11307, 11307), (11309, 11309),
    (11311, 11311), (11313, 11313), (11317, 11317), (11319, 11319), (11321, 11321),
    (11323, 11323), (11470, 11470), (11472, 11472), (11474, 11474), (11476, 11476),
    (11478, 11478), (11480, 11480), (11482, 11482), (11484, 11484), (11486, 11486),
    (11488, 11488), (11490, 11490), (11492, 11492), (11494, 11494), (11496, 11496),
    (11498, 11498), (11500, 11500), (11502, 11502), (11504, 11504), (11506, 11506),
    (11508, 11508), (11510, 11510), (11512, 11512), (11514, 11514), (11516, 11516),
    (11518, 11518), (11520, 11520), (11522, 11522), (11524, 11524), (11526, 11526),
    (11528, 11528), (11530, 11530), (11532, 11532), (11534, 11534), (11536, 11536),
    (11538, 11538), (11540, 11540), (11542, 11542), (11544, 11544), (11546, 11546),
    (11548, 11548), (11550, 11550), (11552, 11552), (11554, 11554), (11556, 11556),
    (11558, 11558), (11560, 11560), (11562, 11562), (11564, 11564), (11566, 11566),
    (11568, 11568), (11570, 11570), (11572, 11572), (11574, 11574), (11576, 11576),
    (11578, 11578), (11580, 11580), (11582, 11582), (11584, 11584), (11586, 11586),
    (11588, 11588), (11590, 11590), (11592, 11592), (11594, 11594), (11596, 11596),
    (11598, 11598), (11600, 11600), (11602, 11602), (11604, 11604), (11606, 11606),
    (11608, 11608), (11610, 11610), (11612, 11612), (11614, 11614), (11616, 11616),
    (11618, 11618), (11620, 11620), (11622, 11622), (11624, 11624), (11626, 11626),
    (11628, 11628), (11630, 11630), (11632, 11632), (11634, 11634), (11636, 11636),
    (11638, 11638), (11640, 11640), (11642, 11642), (11644, 11644), (11646, 11646),
    (11648, 11648), (11650, 11650), (11652, 11652), (11654, 11654), (11656, 11656),
    (11658, 11658), (11660, 11660), (11662, 11662), (11664, 11664), (11666, 11666),
    (11668, 11668), (11670, 11670), (11672, 11672), (11674, 11674), (11676, 11676),
    (11678, 11678), (11680, 11680), (11682, 11682), (11684, 11684), (11686, 11686),
    (11688, 11688), (11690, 11690), (11692, 11692), (11694, 11694), (11696, 11696),
    (11698, 11698), (11700, 11700), (11702, 11702), (11704, 11704), (11706, 11706),
    (11708, 11708), (11723, 11725), (11729, 11731), (11735, 11737), (11741, 11743),
    (11747, 11749), (11753, 11755), (11759, 11761), (11765, 11767), (11771, 11773),
    (11777, 11779), (11783, 11785), (11789, 11791), (11795, 11797), (11801, 11803),
    (11807, 11809), (11813, 11815), (11819, 11821), (11825, 11827), (11831, 11833),
    (11837, 11839), (11843, 11845), (11849, 11851), (11855, 11857), (11861, 11863),
    (11867, 11869), (11873, 11875), (11879, 11881), (11885, 11887), (11891, 11893),
    (11897, 11899), (11903, 11905), (11909, 11911), (11915, 11917), (11921, 11923),
    (11927, 11929), (11933, 11935), (11939, 11941), (11945, 11947), (11951, 11953),
    (11957, 11959), (11963, 11965), (11969, 11971), (11975, 11977), (11981, 11983),
    (11987, 11989), (11993, 11995), (11999, 12001), (12005, 12007), (12011, 12013),
    (12017, 12019), (12023, 12025), (12029, 12031), (12035, 12037), (12041, 12043),
    (12047, 12049), (12053, 12055), (12059, 12061), (12065, 12067), (12071, 12073),
    (12077, 12079), (12083, 12085), (12089, 12091), (12095, 12097), (12101, 12103),
    (12107, 12109), (12113, 12115), (12119, 12121), (12125, 12127), (12131, 12133),
    (12137, 12139), (12143, 12145), (12149, 12151), (12155, 12157), (12161, 12163),
    (12167, 12169), (12173, 12175), (12179, 12181), (12185, 12187), (12191, 12193),
    (12197, 12199), (12203, 12205), (12209, 12211), (12215, 12217), (12221, 12223),
    (12227, 12229), (12233, 12235), (12239, 12241), (12245, 12247), (12251, 12253),
    (12257, 12259), (12263, 12265), (12269, 12271), (12275, 12277), (12281, 12283),
    (12287, 12289), (12293, 12295), (12299, 12301), (12305, 12307), (12311, 12313),
    (12317, 12319), (12323, 12325), (12329, 12331), (12335, 12337), (12341, 12343),
    (12347, 12349), (12353, 12355), (12359, 12361), (12365, 12367), (12974, 12974),
    (12976, 12976), (12978, 12978), (12980, 12980), (12982, 12982), (12984, 12984),
    (12986, 12986), (12988, 12988), (12990, 12990), (12992, 12992), (12994, 12994),
    (12996, 12996), (13095, 13095), (13097, 13097), (13099, 13099), (13101, 13101),
    (13103, 13103), (13105, 13105), (13107, 13107), (13109, 13109), (13111, 13111),
    (13113, 13113), (13115, 13115), (13117, 13117), (13119, 13119), (13121, 13121),
    (13123, 13123), (13125, 13125), (13127, 13127), (13129, 13129), (13131, 13131),
    (13133, 13133), (13135, 13135), (13137, 13137), (13139, 13139), (13141, 13141),
    (13143, 13143), (13145, 13145), (13147, 13147), (13149, 13149), (13151, 13151),
    (13153, 13153), (13155, 13155), (13157, 13157), (13159, 13159), (13161, 13161),
    (13163, 13163), (13165, 13165), (13167, 13167), (13169, 13169), (13171, 13171),
    (13173, 13173), (13175, 13175), (13177, 13177), (13179, 13179), (13181, 13181),
    (13183, 13183), (13185, 13185), (13187, 13187), (13189, 13189), (13191, 13191),
    (13193, 13193), (13195, 13195), (13197, 13197), (13227, 13228), (13231, 13232),
    (13235, 13236), (13239, 13240), (13243, 13244), (13247, 13248), (13251, 13252),
    (13255, 13256), (13259, 13260), (13263, 13264), (13267, 13268), (13271, 13272),
    (13275, 13276), (13279, 13280), (13283, 13284), (13287, 13288), (13291, 13292),
    (13295, 13296), (13299, 13300), (13303, 13304), (13307, 13308), (13311, 13312),
    (13315, 13316), (13319, 13320), (13323, 13324), (13327, 13328), (13331, 13332),
    (13335, 13336), (13339, 13340), (13343, 13344), (13347, 13348), (13351, 13352),
    (13355, 13356), (13359, 13360), (13363, 13364), (13367, 13368), (13371, 13372),
    (13375, 13376), (13379, 13380), (13383, 13384), (13387, 13388), (13391, 13392),
    (13395, 13396), (13399, 13400), (13403, 13404), (13407, 13408), (13411, 13412),
    (13415, 13416), (13419, 13420), (13423, 13424), (13427, 13428), (13431, 13432),
    (13435, 13436), (13439, 13440), (13443, 13444), (13447, 13448), (13451, 13452),
    (13455, 13456), (13459, 13460), (13463, 13464), (13467, 13468), (13471, 13472),
    (13475, 13476), (13479, 13480), (13483, 13484), (13487, 13488), (13491, 13492),
    (13495, 13496), (13499, 13500), (13503, 13504), (13507, 13508), (13511, 13512),
    (13515, 13516), (13519, 13520), (13523, 13524), (13527, 13528), (13531, 13532),
    (13535, 13536), (13539, 13540), (13543, 13544), (13547, 13548), (13551, 13552),
    (13555, 13556), (13559, 13560), (13563, 13564), (13567, 13568), (13571, 13572),
    (13575, 13576), (13579, 13580), (13583, 13584), (13587, 13588), (13591, 13592),
    (13595, 13596), (13599, 13600), (13603, 13604), (13607, 13608), (13611, 13612),
    (13615, 13616), (13619, 13620), (13623, 13624), (13627, 13628), (13631, 13632),
    (13635, 13636), (13639, 13640), (13643, 13644), (13647, 13648), (13651, 13652),
    (13655, 13656), (13659, 13660), (13663, 13664), (13667, 13668), (13671, 13672),
    (13675, 13676), (13679, 13680), (13683, 13684), (13687, 13688), (13691, 13692),
    (13695, 13696), (13699, 13700), (13703, 13704), (13707, 13708), (13711, 13712),
    (13715, 13716), (13719, 13720), (13723, 13724), (13727, 13728), (13731, 13732),
    (13735, 13736), (13739, 13739), (13741, 13741), (13743, 13743), (13745, 13745),
    (13747, 13747), (13749, 13749), (13751, 13751), (13753, 13753), (13755, 13755),
    (13757, 13757), (13759, 13759), (13761, 13761), (13763, 13763), (13765, 13765),
    (13767, 13767), (13769, 13769), (13771, 13771), (13773, 13773), (13775, 13775),
    (13777, 13777), (13779, 13779), (13781, 13781), (13783, 13783), (13785, 13785),
    (13787, 13787), (13789, 13789), (13791, 13791), (13793, 13793), (13795, 13795),
    (13797, 13797), (13799, 13799), (13801, 13801), (13803, 13803), (13805, 13805),
    (13807, 13807), (13809, 13809), (13811, 13811), (13813, 13813), (13815, 13815),
    (13817, 13817), (13819, 13819), (13821, 13821), (13823, 13823), (13825, 13825),
    (13827, 13827), (13829, 13829), (13831, 13831), (13833, 13833), (13835, 13835),
    (13837, 13837), (13839, 13839), (13841, 13841), (13843, 13843), (13845, 13845),
    (13847, 13847), (13849, 13849), (13851, 13851), (13853, 13853), (13855, 13855),
    (13857, 13857), (13859, 13859), (13861, 13861), (13863, 13863), (13865, 13865),
    (13867, 13867), (13869, 13869), (13871, 13871), (13873, 13873), (13875, 13875),
    (13877, 13877), (13879, 13879), (13881, 13881), (13883, 13883), (13885, 13885),
    (13887, 13887), (13889, 13889), (13891, 13891), (13893, 13893), (13895, 13895),
    (13897, 13897), (13899, 13899), (13901, 13901), (13903, 13903), (13905, 13905),
    (13907, 13907), (13909, 13909), (13911, 13911), (13913, 13913), (13915, 13915),
    (13917, 13917), (13919, 13919), (13921, 13921), (13923, 13923), (13925, 13925),
    (13927, 13927), (13929, 13929), (13931, 13931), (13933, 13933), (13935, 13935),
    (13937, 13937), (13939, 13939), (13941, 13941), (13943, 13943), (13945, 13945),
    (13947, 13947), (13949, 13949), (13951, 13951), (13953, 13953), (13955, 13955),
    (13957, 13957), (13959, 13959), (13961, 13961), (13963, 13963), (13965, 13965),
    (13967, 13967), (13969, 13969), (13971, 13971), (13973, 13973), (13975, 13975),
    (13977, 13977), (13979, 13979), (13981, 13981), (13983, 13983), (13985, 13985),
    (13987, 13987), (13989, 13989), (13991, 13991), (13993, 13993), (13995, 13995),
    (13997, 13997), (13999, 13999), (14001, 14001), (14003, 14003), (14005, 14005),
    (14007, 14007), (14009, 14009), (14011, 14011), (14013, 14013), (14015, 14015),
    (14017, 14017), (14019, 14019), (14021, 14021), (14023, 14023), (14025, 14025),
    (14027, 14027), (14029, 14029), (14031, 14031), (14033, 14033), (14035, 14035),
    (14037, 14037), (14039, 14039), (14041, 14041), (14043, 14043), (14045, 14045),
    (14047, 14047), (14049, 14049), (14051, 14051), (14053, 14053), (14055, 14055),
    (14057, 14057), (14059, 14059), (14061, 14061), (14063, 14063), (14065, 14065),
    (14067, 14067), (14069, 14069), (14071, 14071), (14073, 14073), (14075, 14075),
    (14077, 14077), (14079, 14079), (14081, 14081), (14083, 14083), (14085, 14085),
    (14087, 14087), (14089, 14089), (14091, 14091), (14093, 14093), (14095, 14095),
    (14097, 14097), (14099, 14099), (14101, 14101), (14103, 14103), (14105, 14105),
    (14107, 14107), (14109, 14109), (14111, 14111), (14113, 14113), (14115, 14115),
    (14117, 14117), (14119, 14119), (14121, 14121), (14123, 14123), (14125, 14125),
    (14127, 14127), (14129, 14129), (14131, 14131), (14133, 14133), (14135, 14135),
    (14137, 14137), (14139, 14139), (14141, 14141), (14143, 14143), (14145, 14145),
    (14147, 14147), (14149, 14149), (14151, 14151), (14153, 14153), (14155, 14155),
    (14157, 14157), (14159, 14159), (14161, 14161), (14163, 14163), (14165, 14165),
    (14167, 14167), (14169, 14169), (14171, 14171), (14173, 14173), (14175, 14175),
    (14177, 14177), (14179, 14179), (14181, 14181), (14183, 14183), (14185, 14185),
    (14187, 14187), (14189, 14189), (14191, 14191), (14193, 14193), (14195, 14195),
    (14197, 14197), (14199, 14199), (14201, 14201), (14203, 14203), (14205, 14205),
    (14207, 14207), (14209, 14209), (14211, 14211), (14213, 14213), (14215, 14215),
    (14217, 14217), (14219, 14219), (14221, 14221), (14223, 14223), (14225, 14225),
    (14227, 14227), (14229, 14229), (14231, 14231), (14233, 14233), (14235, 14235),
    (14237, 14237), (14239, 14239), (14241, 14241), (14243, 14243), (14245, 14245),
    (14247, 14247), (14249, 14249), (14251, 14251), (14253, 14253), (14255, 14255),
    (14257, 14257), (14259, 14259), (14261, 14261), (14263, 14263), (14265, 14265),
    (14267, 14267), (14269, 14269), (14271, 14271), (14273, 14273), (14275, 14275),
    (14277, 14277), (14279, 14279), (14281, 14281), (14283, 14283), (14285, 14285),
    (14287, 14287), (14289, 14289), (14291, 14291), (14293, 14293), (14295, 14295),
    (14297, 14297), (14299, 14299), (14301, 14301), (14303, 14303), (14305, 14305),
    (14307, 14307), (14309, 14309), (14311, 14311), (14313, 14313), (14315, 14315),
    (14317, 14317), (14319, 14319), (14321, 14321), (14323, 14323), (14325, 14325),
    (14327, 14327), (14329, 14329), (14331, 14331), (14333, 14333), (14335, 14335),
    (14337, 14337), (14339, 14339), (14341, 14341), (14343, 14343), (14345, 14345),
    (14347, 14347), (14349, 14349), (14351, 14351), (14353, 14353), (14355, 14355),
    (14357, 14357), (14359, 14359), (14361, 14361), (14363, 14363), (14365, 14365),
    (14367, 14367), (14369, 14369), (14371, 14371), (14373, 14373), (14375, 14375),
    (14377, 14377), (14380, 14380), (14382, 14382), (14384, 14384), (14386, 14386),
    (14388, 14388), (14390, 14390), (14392, 14392), (14394, 14394), (14396, 14396),
    (14398, 14398), (14400, 14400), (14402, 14402), (14404, 14404), (14406, 14406),
    (14408, 14408), (14410, 14410), (14412, 14412), (14414, 14414), (14416, 14416),
    (14418, 14418), (14420, 14420), (14422, 14422), (14424, 14424), (14426, 14426),
    (14428, 14428), (14430, 14430), (14432, 14432), (14434, 14434), (14436, 14436),
    (14438, 14438), (14440, 14440), (14442, 14442), (14444, 14444), (14446, 14446),
    (14448, 14448), (14450, 14450), (14452, 14452), (14454, 14454), (14456, 14456),
    (14458, 14458), (14460, 14460), (14462, 14462), (14464, 14464), (14466, 14466),
    (14468, 14468), (14470, 14470), (14472, 14472), (14474, 14474), (14476, 14476),
    (14481, 14481), (14483, 14483), (14485, 14485), (14487, 14487), (14489, 14489),
    (14491, 14491), (14493, 14493), (14495, 14495), (14497, 14497), (14499, 14499),
    (14501, 14501), (14503, 14503), (14505, 14505), (14507, 14507), (14509, 14509),
    (14511, 14511), (14513, 14513), (14515, 14515), (14517, 14517), (14519, 14519),
    (14521, 14521), (14523, 14523), (14525, 14525), (14527, 14527), (14529, 14529),
    (14531, 14531), (14533, 14533), (14535, 14535), (14537, 14537), (14539, 14539),
    (14541, 14541), (14543, 14543), (14545, 14545), (14547, 14547), (14549, 14549),
    (14551, 14551), (14553, 14553), (14555, 14555), (14557, 14557), (14559, 14559),
    (14561, 14561), (14563, 14563), (14565, 14565), (14567, 14567), (14569, 14569),
    (14571, 14571), (14573, 14573), (14575, 14575), (14577, 14577), (14579, 14579),
    (14581, 14581), (14583, 14583), (14585, 14585), (14587, 14587), (14589, 14589),
    (14591, 14591), (14593, 14593), (14595, 14595), (14597, 14597), (14599, 14599),
    (14601, 14601), (14603, 14603), (14605, 14605), (14607, 14607), (14609, 14609),
    (14611, 14611), (14613, 14613), (14615, 14615), (14617, 14617), (14619, 14619),
    (14621, 14621), (14623, 14623), (14625, 14625), (14627, 14627), (14629, 14629),
    (14631, 14631), (14633, 14633), (14635, 14635), (14637, 14637), (14639, 14639),
    (14641, 14641), (14643, 14643), (14645, 14645), (14647, 14647), (14649, 14649),
    (14651, 14651), (14653, 14653), (14655, 14655), (14657, 14657), (14659, 14659),
    (14661, 14661), (14663, 14663), (14665, 14665), (14667, 14667), (14669, 14669),
    (14671, 14671), (14673, 14673), (14675, 14675), (14677, 14677), (14679, 14679),
    (14681, 14681), (14683, 14683), (14685, 14685), (14687, 14687), (14689, 14689),
    (14691, 14691), (14693, 14693), (14695, 14695), (14697, 14697), (14699, 14699),
    (14701, 14701), (14703, 14703), (14705, 14705), (14707, 14707), (14709, 14709),
    (14711, 14711), (14713, 14713), (14715, 14715), (14717, 14717), (14719, 14719),
    (14721, 14721), (14723, 14723), (14725, 14725), (14727, 14727), (14729, 14729),
    (14731, 14731), (14733, 14733), (14735, 14735), (14737, 14737), (15097, 15097),
    (15099, 15099), (15101, 15101), (15103, 15103), (15105, 15105), (15107, 15107),
    (15109, 15109), (15111, 15111), (15113, 15113), (15115, 15115), (15117, 15117),
    (15119, 15119), (15121, 15121), (15123, 15123), (15125, 15125), (15127, 15127),
    (15129, 15129), (15131, 15131), (15133, 15133), (15135, 15135), (15137, 15137),
    (15139, 15139), (15141, 15141), (15143, 15143), (15145, 15145), (15147, 15147),
    (15149, 15149), (15151, 15151), (15153, 15153), (15155, 15155), (15157, 15157),
    (15159, 15159), (15161, 15161), (15163, 15163), (15165, 15165), (15167, 15167),
    (15169, 15169), (15171, 15171), (15173, 15173), (15175, 15175), (15177, 15177),
    (15179, 15179), (15181, 15181), (15183, 15183), (15185, 15185), (15187, 15187),
    (15189, 15189), (15191, 15191), (15193, 15193), (15195, 15195), (15197, 15197),
    (15199, 15199), (15201, 15201), (15203, 15203), (15205, 15205), (15207, 15207),
    (15209, 15209), (15211, 15211), (15213, 15213), (15215, 15215), (15217, 15217),
    (15219, 15219), (15221, 15221), (15223, 15223), (15225, 15225), (15227, 15227),
    (15229, 15229), (15231, 15231), (15233, 15233), (15235, 15235), (15237, 15237),
    (15239, 15239), (15241, 15241), (15243, 15243), (15245, 15245), (15247, 15247),
    (15249, 15249), (15251, 15251), (15253, 15253), (15255, 15255), (15257, 15257),
    (15259, 15259), (15261, 15261), (15263, 15263), (15265, 15265), (15267, 15267),
    (15269, 15269), (15271, 15271), (15273, 15273), (15275, 15275), (15277, 15277),
    (15279, 15279), (15281, 15281), (15283, 15283), (15285, 15285), (15287, 15287),
    (15289, 15289), (15291, 15291), (15293, 15293), (15295, 15295), (15297, 15297),
    (15299, 15299), (15301, 15301), (15303, 15303), (15305, 15305), (15307, 15307),
    (15309, 15309), (15311, 15311), (15313, 15313), (15315, 15315), (15317, 15317),
    (15319, 15319), (15322, 15322), (15324, 15324), (15326, 15326), (15651, 15652),
    (15655, 15656), (15659, 15660), (15663, 15664), (15667, 15668), (15671, 15672),
    (15675, 15676), (15679, 15680), (15683, 15684), (15687, 15688), (15691, 15692),
    (15695, 15696), (15699, 15700), (15703, 15704), (15707, 15708), (15711, 15712),
    (15715, 15716), (15719, 15720), (15723, 15724), (15727, 15728), (15731, 15732),
    (15735, 15736), (15739, 15740), (15743, 15744), (15747, 15748), (15751, 15752),
    (15755, 15756), (15759, 15760), (15763, 15764), (15767, 15768), (15771, 15772),
    (15775, 15776), (15779, 15780), (15783, 15784), (15787, 15788), (15791, 15792),
    (15795, 15796), (15799, 15800), (15803, 15804), (15807, 15808), (15811, 15812),
    (15815, 15816), (15819, 15820), (15823, 15824), (15827, 15828), (15831, 15832),
    (15835, 15836), (15839, 15840), (15843, 15844), (15847, 15848), (15851, 15852),
    (15855, 15856), (15859, 15860), (15863, 15864), (15867, 15868), (15871, 15872),
    (15875, 15876), (15879, 15880), (15883, 15884), (15887, 15888), (15891, 15892),
    (15895, 15896), (15899, 15900), (15903, 15904), (15907, 15908), (15911, 15912),
    (15915, 15916), (15919, 15920), (15923, 15924), (15927, 15928), (15931, 15932),
    (15935, 15936), (15939, 15940), (15943, 15944), (15947, 15948), (15951, 15952),
    (15955, 15956), (15959, 15960), (15963, 15964), (15967, 15968), (16688, 16688),
    (16690, 16690), (16692, 16692), (16697, 16697), (16699, 16699), (16701, 16701),
    (16703, 16703), (16705, 16705), (16707, 16707), (16709, 16709), (16711, 16711),
    (16713, 16713), (16715, 16715), (16717, 16717), (16719, 16719), (16721, 16721),
    (16723, 16723), (16725, 16725), (16727, 16727), (16729, 16729), (16731, 16731),
    (16733, 16733), (16735, 16735), (16737, 16737), (16739, 16739), (16741, 16741),
    (16743, 16743), (16745, 16745), (16747, 16747), (16749, 16749), (16751, 16751),
    (16753, 16753), (16755, 16755), (16757, 16757), (16759, 16759), (16761, 16761),
    (16763, 16763), (16765, 16765), (16767, 16767), (16769, 16769), (16771, 16771),
    (16773, 16773), (16775, 16775), (17027, 17027), (17029, 17029), (17031, 17031),
    (17033, 17033), (17035, 17035), (17037, 17037), (17039, 17039), (17041, 17041),
    (17043, 17043), (17045, 17045), (17047, 17047), (17049, 17049), (17051, 17051),
    (17053, 17053), (17055, 17055), (17057, 17057), (17059, 17059), (17061, 17061),
    (17063, 17063), (17065, 17065), (17067, 17067), (17069, 17069), (17071, 17071),
    (17073, 17073), (17075, 17075), (17077, 17077), (17079, 17079), (17081, 17081),
    (17083, 17083), (17085, 17085), (17087, 17087), (17089, 17089), (17091, 17091),
    (17093, 17093), (17095, 17095), (17097, 17097), (17099, 17099), (17101, 17101),
    (17103, 17103), (17105, 17105), (17107, 17107), (17109, 17109), (17111, 17111),
    (17113, 17113), (17115, 17115), (17117, 17117), (17119, 17119), (17121, 17121),
    (17123, 17123), (17125, 17125), (17127, 17127), (17129, 17129), (17131, 17131),
    (17133, 17133), (17135, 17135), (17137, 17137), (17139, 17139), (17141, 17141),
    (17143, 17143), (17145, 17145), (17147, 17147), (17149, 17149), (17151, 17151),
    (17153, 17153), (17155, 17155), (17157, 17157), (17159, 17159), (17161, 17161),
    (17163, 17163), (17165, 17165), (17167, 17167), (17169, 17169), (17171, 17171),
    (17173, 17173), (17175, 17175), (17177, 17177), (17179, 17179), (17181, 17181),
    (17183, 17183), (17185, 17185), (17187, 17187), (17189, 17189), (17191, 17191),
    (17193, 17193), (17195, 17195), (17197, 17197), (17199, 17199), (17201, 17201),
    (17203, 17203), (17205, 17205), (17207, 17207), (17209, 17209), (17211, 17211),
    (17213, 17213), (17215, 17215), (17217, 17217), (17219, 17219), (17221, 17221),
    (17223, 17223), (17225, 17225), (17227, 17227), (17229, 17229), (17231, 17231),
    (17233, 17233), (17235, 17235), (17237, 17237), (17239, 17239), (17241, 17241),
    (17243, 17243), (17245, 17245), (17247, 17247), (17249, 17249), (17251, 17251),
    (17253, 17253), (17255, 17255), (17257, 17257), (17259, 17259), (17261, 17261),
    (17263, 17263), (17265, 17265), (17267, 17267), (17269, 17269), (17271, 17271),
    (17273, 17273), (17275, 17275), (17277, 17277), (17279, 17279), (17281, 17281),
    (17283, 17283), (17285, 17285), (17287, 17287), (17289, 17289), (17291, 17291),
    (17293, 17293), (17295, 17295), (17297, 17297), (17299, 17299), (17301, 17301),
    (17303, 17303), (17305, 17305), (17307, 17307), (17309, 17309), (17311, 17311),
    (17313, 17313), (17315, 17315), (17317, 17317), (17319, 17319), (17321, 17321),
    (17323, 17323), (17325, 17325), (17327, 17327), (17329, 17329), (17331, 17331),
    (17333, 17333), (17335, 17335), (17337, 17337), (17339, 17339), (17341, 17341),
    (17343, 17343), (17345, 17345), (17347, 17347), (17349, 17349), (17351, 17351),
    (17353, 17353), (17355, 17355), (17357, 17357), (17359, 17359), (17361, 17361),
    (17363, 17363), (17365, 17365), (17367, 17367), (17369, 17369), (17371, 17371),
    (17373, 17373), (17375, 17375), (17377, 17377), (17379, 17379), (17381, 17381),
    (17383, 17383), (17385, 17385), (17387, 17387), (17389, 17389), (17391, 17391),
    (17393, 17393), (17395, 17395), (17397, 17397), (17399, 17399), (17401, 17401),
    (17403, 17403), (17405, 17405), (17407, 17407), (17409, 17409), (17411, 17411),
    (17413, 17413), (17415, 17415), (17417, 17417), (17419, 17419), (17421, 17421),
    (17423, 17423), (17425, 17425), (17427, 17427), (17429, 17429), (17431, 17431),
    (17433, 17433), (17435, 17435), (17437, 17437), (17439, 17439), (17441, 17441),
    (17443, 17443), (17445, 17445), (17447, 17447), (17449, 17449), (17451, 17451),
    (17453, 17453), (17455, 17455), (17457, 17457), (17459, 17459), (17461, 17461),
    (17463, 17463), (17465, 17465), (17467, 17467), (17469, 17469), (17471, 17471),
    (17473, 17473), (17475, 17475), (17477, 17477), (17479, 17479), (17481, 17481),
    (17483, 17483), (17485, 17485), (17487, 17487), (17489, 17489), (17491, 17491),
    (17493, 17493), (17495, 17495), (17497, 17497), (17499, 17499), (17501, 17501),
    (17503, 17503), (17505, 17505), (17507, 17507), (17509, 17509), (17511, 17511),
    (17513, 17513), (17515, 17515), (17517, 17517), (17519, 17519), (17521, 17521),
    (17523, 17523), (17525, 17525), (17527, 17527), (17529, 17529), (17531, 17531),
    (17533, 17533), (17535, 17535), (17537, 17537), (17539, 17539), (17541, 17541),
    (17543, 17543), (17545, 17545), (17547, 17547), (17549, 17549), (17551, 17551),
    (17553, 17553), (17555, 17555), (17557, 17557), (17559, 17559), (17561, 17561),
    (17563, 17563), (17565, 17565), (17567, 17567), (17569, 17569), (17571, 17571),
    (17573, 17573), (17575, 17575), (17577, 17577), (17579, 17579), (17581, 17581),
    (17583, 17583), (17585, 17585), (17587, 17587), (17589, 17589), (17591, 17591),
    (17593, 17593), (17595, 17595), (17597, 17597), (17599, 17599), (17601, 17601),
    (17603, 17603), (17605, 17605), (17607, 17607), (17609, 17609), (17611, 17611),
    (17613, 17613), (17615, 17615), (17617, 17617), (17619, 17619), (17621, 17621),
    (17623, 17623), (17625, 17625), (17627, 17627), (17629, 17629), (17631, 17631),
    (17633, 17633), (17635, 17635), (17637, 17637), (17639, 17639), (17641, 17641),
    (17643, 17643), (17645, 17645), (17647, 17647), (17649, 17649), (17651, 17651),
    (17653, 17653), (17655, 17655), (17657, 17657), (17659, 17659), (17661, 17661),
    (17663, 17663), (17665, 17665), (17667, 17667), (17669, 17669), (17671, 17671),
    (17673, 17673), (17675, 17675), (17677, 17677), (17679, 17679), (17681, 17681),
    (17683, 17683), (17685, 17685), (17687, 17687), (17689, 17689), (17691, 17691),
    (17693, 17693), (17695, 17695), (17697, 17697), (17699, 17699), (17701, 17701),
    (17703, 17703), (17705, 17705), (17707, 17707), (17709, 17709), (17711, 17711),
    (17713, 17713), (17715, 17715), (17717, 17717), (17719, 17719), (17721, 17721),
    (17723, 17723), (17725, 17725), (17727, 17727), (17729, 17729), (17731, 17731),
    (17733, 17733), (17735, 17735), (17737, 17737), (17739, 17739), (17741, 17741),
    (17743, 17743), (17745, 17745), (17747, 17747), (17749, 17749), (17751, 17751),
    (17753, 17753), (17755, 17755), (17757, 17757), (17759, 17759), (17761, 17761),
    (17763, 17763), (17765, 17765), (17767, 17767), (17769, 17769), (17771, 17771),
    (17773, 17773), (17775, 17775), (17777, 17777), (17779, 17779), (17781, 17781),
    (17783, 17783), (17785, 17785), (17787, 17787), (17789, 17789), (17791, 17791),
    (17793, 17793), (17795, 17795), (17797, 17797), (17799, 17799), (17801, 17801),
    (17803, 17803), (17805, 17805), (17807, 17807), (17809, 17809), (17811, 17811),
    (17813, 17813), (17815, 17815), (17817, 17817), (17819, 17819), (17821, 17821),
    (17823, 17823), (17825, 17825), (17827, 17827), (17829, 17829), (17831, 17831),
    (17833, 17833), (17835, 17835), (17837, 17837), (17839, 17839), (17841, 17841),
    (17843, 17843), (17845, 17845), (17847, 17847), (17849, 17849), (17851, 17851),
    (17853, 17853), (17855, 17855), (17857, 17857), (17859, 17859), (17861, 17861),
    (17863, 17863), (17865, 17865), (17867, 17867), (17869, 17869), (17871, 17871),
    (17873, 17873), (17875, 17875), (17877, 17877), (17879, 17879), (17881, 17881),
    (17883, 17883), (17885, 17885), (17887, 17887), (17889, 17889), (17891, 17891),
    (17893, 17893), (17895, 17895), (17897, 17897), (17899, 17899), (17901, 17901),
    (17903, 17903), (17905, 17905), (17907, 17907), (17909, 17909), (17911, 17911),
    (17913, 17913), (17915, 17915), (17917, 17917), (17919, 17919), (17921, 17921),
    (17923, 17923), (17925, 17925), (17927, 17927), (17929, 17929), (17931, 17931),
    (17933, 17933), (17935, 17935), (17937, 17937), (17939, 17939), (17941, 17941),
    (17943, 17943), (17945, 17945), (17947, 17947), (17949, 17949), (17951, 17951),
    (17953, 17953), (17955, 17955), (17957, 17957), (17959, 17959), (17961, 17961),
    (17963, 17963), (17965, 17965), (17967, 17967), (17969, 17969), (17971, 17971),
    (17973, 17973), (17975, 17975), (17977, 17977), (17979, 17979), (17981, 17981),
    (17983, 17983), (17985, 17985), (17987, 17987), (17989, 17989), (17991, 17991),
    (17993, 17993), (17995, 17995), (17997, 17997), (17999, 17999), (18001, 18001),
    (18003, 18003), (18005, 18005), (18007, 18007), (18009, 18009), (18011, 18011),
    (18013, 18013), (18015, 18015), (18017, 18017), (18019, 18019), (18021, 18021),
    (18023, 18023), (18025, 18025), (18027, 18027), (18029, 18029), (18031, 18031),
    (18033, 18033), (18035, 18035), (18037, 18037), (18039, 18039), (18041, 18041),
    (18043, 18043), (18045, 18045), (18047, 18047), (18049, 18049), (18051, 18051),
    (18053, 18053), (18055, 18055), (18057, 18057), (18059, 18059), (18061, 18061),
    (18063, 18063), (18065, 18065), (18067, 18067), (18069, 18069), (18071, 18071),
    (18073, 18073), (18075, 18075), (18077, 18077), (18079, 18079), (18081, 18081),
    (18083, 18083), (18085, 18085), (18087, 18087), (18089, 18089), (18091, 18091),
    (18093, 18093), (18095, 18095), (18097, 18097), (18099, 18099), (18101, 18101),
    (18103, 18103), (18105, 18105), (18107, 18107), (18109, 18109), (18111, 18111),
    (18113, 18113), (18115, 18115), (18117, 18117), (18119, 18119), (18121, 18121),
    (18123, 18123), (18125, 18125), (18127, 18127), (18129, 18129), (18131, 18131),
    (18133, 18133), (18135, 18135), (18137, 18137), (18139, 18139), (18141, 18141),
    (18143, 18143), (18145, 18145), (18147, 18147), (18149, 18149), (18151, 18151),
    (18153, 18153), (18155, 18155), (18157, 18157), (18159, 18159), (18161, 18161),
    (18163, 18163), (18165, 18165), (18167, 18167), (18169, 18169), (18171, 18171),
    (18173, 18173), (18175, 18175), (18177, 18177), (18179, 18179), (18181, 18181),
    (18183, 18183), (18185, 18185), (18187, 18187), (18189, 18189), (18191, 18191),
    (18193, 18193), (18195, 18195), (18197, 18197), (18199, 18199), (18201, 18201),
    (18203, 18203), (18205, 18205), (18207, 18207), (18209, 18209), (18211, 18211),
    (18213, 18213), (18215, 18215), (18217, 18217), (18219, 18219), (18221, 18221),
    (18223, 18223), (18225, 18225), (18227, 18227), (18229, 18229), (18231, 18231),
    (18233, 18233), (18235, 18235), (18237, 18237), (18239, 18239), (18241, 18241),
    (18243, 18243), (18245, 18245), (18247, 18247), (18249, 18249), (18251, 18251),
    (18253, 18253), (18255, 18255), (18257, 18257), (18259, 18259), (18261, 18261),
    (18263, 18263), (18265, 18265), (18267, 18267), (18269, 18269), (18271, 18271),
    (18273, 18273), (18275, 18275), (18277, 18277), (18279, 18279), (18281, 18281),
    (18283, 18283), (18285, 18285), (18287, 18287), (18289, 18289), (18291, 18291),
    (18293, 18293), (18295, 18295), (18297, 18297), (18299, 18299), (18301, 18301),
    (18303, 18303), (18305, 18305), (18307, 18307), (18309, 18309), (18311, 18311),
    (18313, 18313), (18315, 18315), (18317, 18317), (18319, 18319), (18321, 18321),
    (18323, 18323), (18325, 18325), (18327, 18327), (18329, 18329), (18331, 18331),
    (18333, 18333), (18335, 18335), (18337, 18337), (18339, 18339), (18341, 18341),
    (18343, 18343), (18345, 18345), (18347, 18347), (18349, 18349), (18351, 18351),
    (18353, 18353), (18355, 18355), (18357, 18357), (18359, 18359), (18361, 18361),
    (18363, 18363), (18365, 18365), (18367, 18367), (18369, 18369), (18371, 18371),
    (18373, 18373), (18375, 18375), (18377, 18377), (18379, 18379), (18381, 18381),
    (18383, 18383), (18385, 18385), (18387, 18387), (18389, 18389), (18391, 18391),
    (18393, 18393), (18395, 18395), (18397, 18397), (18399, 18399), (18401, 18401),
    (18419, 18445), (18462, 18462), (18464, 18464), (18466, 18466), (18468, 18468),
    (18470, 18470), (18472, 18472), (18474, 18474), (18476, 18476), (18478, 18478),
    (18480, 18480), (18482, 18482), (18484, 18484), (18486, 18486), (18488, 18488),
    (18490, 18490), (18492, 18492), (18504, 18504), (18506, 18506), (18508, 18508),
    (18510, 18510), (18512, 18512), (18514, 18514), (18516, 18516), (18518, 18518),
    (18520, 18520), (18522, 18522), (18524, 18524), (18526, 18526), (18528, 18528),
    (18530, 18530), (18532, 18532), (18534, 18534), (18536, 18536), (18538, 18538),
    (18540, 18540), (18542, 18542), (18544, 18544), (18546, 18546), (18548, 18548),
    (18550, 18550), (18552, 18552), (18554, 18554), (18556, 18556), (18558, 18558),
    (18560, 18560), (18562, 18562), (18564, 18564), (18566, 18566), (18568, 18568),
    (18570, 18570), (18572, 18572), (18574, 18574), (18576, 18576), (18578, 18578),
    (18580, 18580), (18582, 18582), (18584, 18584), (18586, 18586), (18588, 18588),
    (18590, 18590), (18592, 18592), (18594, 18594), (18596, 18596), (18598, 18598),
    (18600, 18600), (18602, 18602), (18604, 18604), (18606, 18606), (18608, 18608),
    (18610, 18610), (18612, 18612), (18614, 18614), (18616, 18616), (18618, 18618),
    (18620, 18620), (18622, 18622), (18624, 18624), (18626, 18626), (18628, 18628),
    (18630, 18630), (18633, 18633), (18651, 18653), (18655, 18655), (18657, 18657),
    (18659, 18659), (18661, 18661), (18663, 18663), (18665, 18665), (18667, 18667),
    (18669, 18669), (18671, 18671), (18673, 18673), (18675, 18675), (18677, 18677),
    (18679, 18679), (18681, 18681), (18683, 18683), (18685, 18685), (18687, 18687),
    (18689, 18689), (18691, 18691), (18693, 18693), (18695, 18695), (18697, 18697),
    (18699, 18699), (18701, 18701), (18703, 18703), (18705, 18705), (18707, 18707),
    (18709, 18709), (18711, 18711), (18713, 18713), (18715, 18715), (18717, 18717),
    (18719, 18719), (18721, 18721), (18723, 18723), (18725, 18725), (18727, 18727),
    (18729, 18729), (18731, 18731), (18733, 18733), (18735, 18735), (18737, 18737),
    (18739, 18739), (18741, 18741), (18743, 18743), (18745, 18745), (18747, 18747),
    (18749, 18749), (18751, 18751), (18753, 18753), (18755, 18755), (18757, 18757),
    (18759, 18759), (18761, 18761), (18763, 18763), (18765, 18765), (18767, 18767),
    (18769, 18769), (18771, 18771), (18773, 18773), (18775, 18775), (18777, 18777),
    (18779, 18779), (18781, 18781), (18783, 18783), (18785, 18785), (18787, 18787),
    (18789, 18789), (18791, 18791), (18793, 18793), (18795, 18795), (18797, 18797),
    (18799, 18799), (18801, 18801), (18803, 18803), (18805, 18805), (18807, 18807),
    (18809, 18809), (18811, 18811), (18813, 18813), (18815, 18815), (18817, 18817),
    (18819, 18819), (18821, 18821), (18823, 18823), (18825, 18825), (18827, 18827),
    (18829, 18829), (18831, 18831), (18833, 18833), (18835, 18835), (18837, 18837),
    (18839, 18839), (18841, 18841), (18843, 18843), (18845, 18845), (18847, 18847),
    (18849, 18849), (18851, 18851), (18853, 18853), (18855, 18855), (18857, 18857),
    (18859, 18859), (18861, 18861), (18863, 18863), (18865, 18865), (18867, 18867),
    (18869, 18869), (18871, 18871), (18873, 18873), (18875, 18875), (18877, 18877),
    (18879, 18879), (18881, 18881), (18883, 18883), (18885, 18885), (18887, 18887),
    (18889, 18889), (18891, 18891), (18893, 18893), (18895, 18895), (18897, 18897),
    (18899, 18899), (18901, 18901), (18903, 18903), (18905, 18905), (18907, 18907),
    (18909, 18909), (18911, 18911), (18913, 18913), (18915, 18915), (18917, 18917),
    (18919, 18919), (18921, 18921), (18923, 18923), (18925, 18925), (18927, 18927),
    (18929, 18929), (18931, 18931), (18933, 18933), (18935, 18935), (18937, 18937),
    (18939, 18939), (18941, 18941), (18943, 18943), (18945, 18945), (18947, 18947),
    (18949, 18949), (18951, 18951), (18953, 18953), (18955, 18955), (18957, 18957),
    (18959, 18959), (18961, 18961), (18963, 18963), (18965, 18965), (18967, 18967),
    (18969, 18969), (18971, 18971), (18973, 18973), (18975, 18975), (18977, 18977),
    (18979, 18979), (18981, 18981), (18983, 18983), (18985, 18985), (18987, 18987),
    (18989, 18989), (18991, 18991), (18993, 18993), (18995, 18995), (18997, 18997),
    (18999, 18999), (19001, 19001), (19003, 19003), (19005, 19005), (19007, 19007),
    (19009, 19009), (19011, 19011), (19013, 19013), (19015, 19015), (19017, 19017),
    (19019, 19019), (19021, 19021), (19023, 19023), (19025, 19025), (19027, 19027),
    (19029, 19029), (19031, 19031), (19033, 19033), (19035, 19035), (19037, 19037),
    (19039, 19039), (19041, 19041), (19043, 19043), (19045, 19045), (19047, 19047),
    (19049, 19049), (19051, 19051), (19053, 19053), (19055, 19055), (19057, 19057),
    (19059, 19059), (19061, 19061), (19063, 19063), (19065, 19065), (19067, 19067),
    (19069, 19069), (19071, 19071), (19073, 19073), (19075, 19075), (19077, 19077),
    (19079, 19079), (19081, 19081), (19083, 19083), (19085, 19085), (19087, 19087),
    (19089, 19089), (19091, 19091), (19093, 19093), (19095, 19095), (19097, 19097),
    (19099, 19099), (19101, 19101), (19103, 19103), (19105, 19105), (19107, 19107),
    (19109, 19109), (19111, 19111), (19113, 19113), (19115, 19115), (19117, 19117),
    (19119, 19119), (19121, 19121), (19123, 19123), (19125, 19125), (19127, 19127),
    (19129, 19129), (19131, 19131), (19133, 19133), (19135, 19135), (19137, 19137),
    (19139, 19139), (19141, 19141), (19143, 19143), (19145, 19145), (19147, 19147),
    (19149, 19149), (19151, 19151), (19153, 19153), (19155, 19155), (19157, 19157),
    (19159, 19159), (19161, 19161), (19163, 19163), (19165, 19165), (19167, 19167),
    (19169, 19169), (19171, 19171), (19173, 19173), (19175, 19175), (19177, 19177),
    (19179, 19179), (19181, 19181), (19183, 19183), (19185, 19185), (19187, 19187),
    (19189, 19189), (19191, 19191), (19193, 19193), (19195, 19195), (19197, 19197),
    (19199, 19199), (19201, 19201), (19203, 19203), (19205, 19205), (19207, 19207),
    (19209, 19209), (19211, 19211), (19213, 19213), (19215, 19215), (19217, 19217),
    (19219, 19219), (19221, 19221), (19223, 19223), (19225, 19225), (19227, 19227),
    (19229, 19229), (19231, 19231), (19233, 19233), (19235, 19235), (19237, 19237),
    (19239, 19239), (19241, 19241), (19243, 19243), (19245, 19245), (19247, 19247),
    (19249, 19249), (19251, 19251), (19253, 19253), (19255, 19255), (19257, 19257),
    (19259, 19259), (19261, 19261), (19263, 19263), (19265, 19265), (19267, 19267),
    (19269, 19269), (19271, 19271), (19273, 19273), (19275, 19275), (19277, 19277),
    (19279, 19279), (19281, 19281), (19283, 19283), (19285, 19285), (19287, 19287),
    (19289, 19289), (19291, 19291), (19293, 19293), (19295, 19295), (19297, 19297),
    (19299, 19299), (19301, 19301), (19303, 19303), (19305, 19305), (19307, 19307),
    (19309, 19309), (19311, 19311), (19313, 19313), (19315, 19315), (19317, 19317),
    (19319, 19319), (19321, 19321), (19323, 19323), (19325, 19325), (19327, 19327),
    (19329, 19329), (19331, 19331), (19333, 19333), (19335, 19335), (19337, 19337),
    (19339, 19339), (19341, 19341), (19343, 19343), (19345, 19345), (19347, 19347),
    (19349, 19349), (19351, 19351), (19353, 19353), (19355, 19355), (19357, 19357),
    (19359, 19359), (19361, 19361), (19363, 19363), (19365, 19365), (19367, 19367),
    (19369, 19369), (19371, 19371), (19373, 19373), (19375, 19375), (19377, 19377),
    (19379, 19379), (19381, 19381), (19383, 19383), (19385, 19385), (19387, 19387),
    (19389, 19389), (19391, 19391), (19393, 19393), (19395, 19395), (19397, 19397),
    (19399, 19399), (19401, 19401), (19403, 19403), (19405, 19405), (19407, 19407),
    (19409, 19409), (19411, 19411), (19413, 19413), (19415, 19415), (19417, 19417),
    (19419, 19419), (19421, 19421), (19423, 19423), (19425, 19425), (19427, 19427),
    (19429, 19429), (19431, 19431), (19433, 19433), (19435, 19435), (19437, 19437),
    (19439, 19439), (19441, 19441), (19443, 19443), (19445, 19445), (19447, 19447),
    (19449, 19449), (19451, 19451), (19453, 19453), (19455, 19455), (19457, 19457),
    (19459, 19459), (19461, 19461), (19463, 19463), (19465, 19465), (19467, 19467),
    (19469, 19469), (19471, 19471), (19473, 19473), (19475, 19475), (19477, 19477),
    (19479, 19479), (19481, 19481), (19483, 19483), (19485, 19485), (19487, 19487),
    (19489, 19489), (19491, 19491), (19493, 19493), (19495, 19495), (19497, 19497),
    (19499, 19499), (19501, 19501), (19503, 19503), (19505, 19505), (19507, 19507),
    (19509, 19509), (19511, 19511), (19513, 19513), (19515, 19515), (19517, 19517),
    (19519, 19519), (19521, 19521), (19523, 19523), (19525, 19525), (19527, 19527),
    (19529, 19529), (19531, 19531), (19533, 19533), (19535, 19535), (19537, 19537),
    (19539, 19539), (19541, 19541), (19543, 19543), (19545, 19545), (19547, 19547),
    (19549, 19549), (19551, 19551), (19553, 19553), (19555, 19555), (19557, 19557),
    (19559, 19559), (19561, 19561), (19563, 19563), (19565, 19565), (19567, 19567),
    (19569, 19569), (19571, 19571), (19573, 19573), (19575, 19575), (19577, 19577),
    (19579, 19579), (19581, 19581), (19583, 19583), (19585, 19585), (19587, 19587),
    (19589, 19589), (19591, 19591), (19593, 19593), (19595, 19595), (19597, 19597),
    (19599, 19599), (19601, 19601), (19603, 19603), (19605, 19605), (19607, 19607),
    (19609, 19609), (19611, 19611), (19613, 19613), (19615, 19615), (19617, 19617),
    (19619, 19619), (19621, 19621), (19623, 19623), (19625, 19625), (19627, 19627),
    (19629, 19629), (19631, 19631), (19633, 19633), (19635, 19635), (19637, 19637),
    (19639, 19639), (19641, 19641), (19643, 19643), (19645, 19645), (19647, 19647),
    (19649, 19649), (19651, 19651), (19653, 19653), (19655, 19655), (19657, 19657),
    (19659, 19659), (19661, 19661), (19663, 19663), (19665, 19665), (19667, 19667),
    (19669, 19669), (19671, 19671), (19673, 19673), (19675, 19675), (19677, 19677),
    (19679, 19679), (19681, 19681), (19683, 19683), (19685, 19685), (19687, 19687),
    (19689, 19689), (19691, 19691), (19693, 19693), (19695, 19695), (19697, 19697),
    (19699, 19699), (19701, 19701), (19703, 19703), (19705, 19705), (19707, 19707),
    (19709, 19709), (19711, 19711), (19713, 19713), (19715, 19715), (19717, 19717),
    (19719, 19719), (19721, 19721), (19723, 19723), (19725, 19725), (19727, 19727),
    (19729, 19729), (19731, 19731), (19733, 19733), (19735, 19735), (19737, 19737),
    (19739, 19739), (19741, 19741), (19743, 19743), (19745, 19745), (19747, 19747),
    (19749, 19749), (19751, 19751), (19753, 19753), (19755, 19755), (19757, 19757),
    (19759, 19759), (19761, 19761), (19763, 19763), (19765, 19765), (19767, 19767),
    (19769, 19769), (19771, 19771), (19773, 19773), (19775, 19775), (19777, 19777),
    (19779, 19779), (19781, 19781), (19783, 19783), (19785, 19785), (19787, 19787),
    (19789, 19789), (19791, 19791), (19793, 19793), (19795, 19795), (19797, 19797),
    (19799, 19799), (19801, 19801), (19803, 19803), (19805, 19805), (19807, 19807),
    (19809, 19809), (19811, 19811), (19813, 19813), (19815, 19815), (19817, 19817),
    (19819, 19819), (19821, 19821), (19823, 19823), (19825, 19825), (19827, 19827),
    (19829, 19829), (19831, 19831), (19833, 19833), (19835, 19835), (19837, 19837),
    (19839, 19839), (19841, 19841), (19843, 19843), (19845, 19845), (19847, 19847),
    (19849, 19849), (19851, 19853), (19857, 19859), (19863, 19865), (19869, 19871),
    (19875, 19877), (19881, 19883), (19887, 19889), (19893, 19895), (19899, 19901),
    (19905, 19907), (19911, 19913), (19917, 19919), (19923, 19925), (19929, 19931),
    (19935, 19937), (19941, 19943), (19947, 19949), (19953, 19955), (19959, 19961),
    (19965, 19967), (19971, 19973), (19977, 19979), (19983, 19985), (19989, 19991),
    (19995, 19997), (20001, 20003), (20007, 20009), (20013, 20015), (20019, 20021),
    (20025, 20027), (20031, 20033), (20037, 20039), (20043, 20045), (20049, 20051),
    (20055, 20057), (20061, 20063), (20067, 20069), (20073, 20075), (20079, 20081),
    (20085, 20087), (20091, 20093), (20097, 20099), (20103, 20105), (20109, 20111),
    (20115, 20117), (20121, 20123), (20127, 20129), (20133, 20135), (20139, 20141),
    (20145, 20147), (20151, 20153), (20157, 20159), (20163, 20165), (20169, 20171),
    (20175, 20177), (20181, 20183), (20187, 20189), (20193, 20195), (20199, 20201),
    (20205, 20207), (20211, 20213), (20217, 20219), (20223, 20225), (20229, 20231),
    (20235, 20237), (20241, 20243), (20247, 20249), (20253, 20255), (20259, 20261),
    (20265, 20267), (20271, 20273), (20277, 20279), (20283, 20285), (20289, 20291),
    (20295, 20297), (20301, 20303), (20307, 20309), (20313, 20315), (20319, 20321),
    (20325, 20327), (20331, 20333), (20337, 20339), (20343, 20345), (20349, 20351),
    (20355, 20357), (20361, 20363), (20367, 20369), (20373, 20375), (20379, 20381),
    (20385, 20387), (20391, 20393), (20397, 20399), (20403, 20405), (20409, 20411),
    (20415, 20417), (20421, 20423), (20427, 20429), (20433, 20435), (20439, 20441),
    (20445, 20447), (20451, 20453), (20457, 20459), (20463, 20465), (20469, 20471),
    (20475, 20477), (20481, 20483), (20487, 20489), (20493, 20495), (20499, 20501),
    (20505, 20507), (20511, 20513), (20517, 20519), (20523, 20525), (20529, 20531),
    (20535, 20537), (20541, 20543), (20547, 20549), (20553, 20555), (20559, 20561),
    (20565, 20567), (20571, 20573), (20577, 20579), (20583, 20585), (20589, 20591),
    (20595, 20597), (20601, 20603), (20607, 20609), (20613, 20615), (20619, 20621),
    (20625, 20627), (20631, 20633), (20637, 20639), (20643, 20645), (20649, 20651),
    (20655, 20657), (20661, 20663), (20667, 20669), (20673, 20675), (20679, 20681),
    (20685, 20687), (20691, 20693), (20697, 20699), (20703, 20705), (20709, 20711),
    (20715, 20717), (20721, 20723), (20727, 20729), (20733, 20735), (20739, 20741),
    (20745, 20747), (20751, 20753), (20757, 20759), (20763, 20765), (20769, 20771),
    (20775, 20777), (20781, 20783), (20787, 20789), (20793, 20795), (20799, 20801),
    (20805, 20807), (20811, 20813), (20817, 20819), (20823, 20825), (20829, 20831),
    (20835, 20837), (20841, 20843), (20847, 20849), (20853, 20855), (20859, 20861),
    (20865, 20867), (20871, 20873), (20877, 20879), (20883, 20885), (20889, 20891),
    (20895, 20897), (20901, 20903), (20907, 20909), (20913, 20915), (20919, 20921),
    (20925, 20927), (20931, 20933), (20937, 20939), (20943, 20945), (20949, 20951),
    (20955, 20957), (20961, 20963), (20967, 20969), (20973, 20975), (20979, 20981),
    (20985, 20987), (20991, 20993), (20997, 20999), (21003, 21005), (21009, 21011),
    (21015, 21017), (21021, 21023), (21027, 21029), (21033, 21035), (21039, 21041),
    (21045, 21047), (21051, 21053), (21057, 21059), (21063, 21065), (21069, 21071),
    (21075, 21077), (21081, 21083), (21087, 21089), (21093, 21095), (21099, 21101),
    (21105, 21107), (21111, 21113), (21117, 21119), (21123, 21125), (21129, 21131),
    (21135, 21137), (21141, 21143), (21147, 21149), (21153, 21155), (21159, 21161),
    (21165, 21167), (21171, 21173), (21177, 21179), (21183, 21185), (21189, 21191),
    (21195, 21197), (21201, 21203), (21207, 21209), (21213, 21215), (21219, 21221),
    (21225, 21227), (21231, 21233), (21237, 21239), (21243, 21245), (21249, 21251),
    (21255, 21257), (21261, 21263), (21267, 21269), (21273, 21275), (21279, 21281),
    (21285, 21287), (21291, 21293), (21297, 21299), (21303, 21305), (21309, 21311),
    (21315, 21317), (21321, 21323), (21327, 21329), (21333, 21335), (21339, 21341),
    (21345, 21347), (21351, 21353), (21357, 21359), (21363, 21365), (21369, 21371),
    (21375, 21377), (21381, 21383), (21387, 21389), (21393, 21395), (21399, 21401),
    (21405, 21407), (21411, 21413), (21417, 21419), (21423, 21425), (21429, 21431),
    (21435, 21437), (21441, 21443), (21447, 21449), (21453, 21455), (21459, 21461),
    (21465, 21467), (21471, 21473), (21477, 21479), (21483, 21485), (21489, 21491),
    (21495, 21497), (21501, 21503), (21507, 21509), (21513, 21515), (21519, 21521),
    (21525, 21527), (21531, 21533), (21537, 21539), (21543, 21545), (21549, 21551),
    (21555, 21557), (21561, 21563), (21567, 21569), (21573, 21575), (21579, 21581),
    (21585, 21587), (21591, 21593), (21597, 21599), (21603, 21605), (21609, 21611),
    (21615, 21617), (21621, 21623), (21627, 21629), (21633, 21635), (21639, 21641),
    (21645, 21647), (21651, 21653), (21657, 21659), (21663, 21665), (21669, 21671),
    (21675, 21677), (21681, 21683), (21687, 21689), (21693, 21695), (21699, 21701),
    (21705, 21707), (21711, 21713), (21717, 21719), (21723, 21725), (21729, 21731),
    (21735, 21737), (21741, 21743), (21747, 21749), (21753, 21755), (21759, 21761),
    (21765, 21767), (21771, 21773), (21777, 21779), (21783, 21785), (21789, 21791),
    (21795, 21797), (21801, 21803), (21807, 21809), (21813, 21815), (21819, 21821),
    (21825, 21827), (21831, 21833), (21837, 21839), (21843, 21845), (21849, 21851),
    (21855, 21857), (21861, 21863), (21867, 21869), (21873, 21875), (21879, 21881),
    (21885, 21887), (21891, 21893), (21897, 21899), (21903, 21905), (21909, 21911),
    (21915, 21917), (21921, 21923), (21927, 21929), (21933, 21935), (21939, 21941),
    (21945, 21947), (21951, 21953), (21957, 21959), (21963, 21965), (21969, 21971),
    (21975, 21977), (21981, 21983), (21987, 21989), (21993, 21995), (21999, 22001),
    (22005, 22007), (22011, 22013), (22017, 22019), (22023, 22025), (22029, 22031),
    (22035, 22037), (22041, 22043), (22047, 22049), (22053, 22055), (22059, 22061),
    (22065, 22067), (22071, 22073), (22077, 22079), (22083, 22085), (22089, 22091),
    (22095, 22097), (22101, 22103), (22107, 22109), (22113, 22115), (22119, 22121),
    (22125, 22127), (22131, 22133), (22137, 22139), (22143, 22145), (22149, 22151),
    (22155, 22157), (22161, 22163), (22167, 22169), (22173, 22175), (22179, 22181),
    (22185, 22187), (22191, 22193), (22197, 22199), (22203, 22205), (22209, 22211),
    (22215, 22217), (22221, 22223), (22227, 22229), (22233, 22235), (22239, 22241),
    (22245, 22247), (22251, 22253), (22257, 22259), (22263, 22265), (22269, 22271),
    (22275, 22277), (22281, 22283), (22287, 22289), (22293, 22295), (22299, 22301),
    (22305, 22307), (22311, 22313), (22317, 22319), (22323, 22325), (22329, 22331),
    (22335, 22337), (22341, 22343), (22347, 22349), (22353, 22355), (22359, 22361),
    (22365, 22367), (22371, 22373), (22377, 22379), (22383, 22385), (22389, 22391),
    (22395, 22397), (22401, 22403), (22407, 22409), (22413, 22415), (22419, 22421),
    (22425, 22427), (22431, 22433), (22437, 22439), (22443, 22445), (22449, 22451),
    (22455, 22457), (22461, 22463), (22467, 22469), (22473, 22475), (22479, 22481),
    (22485, 22487), (22491, 22493), (22497, 22499), (22503, 22505), (22509, 22511),
    (22515, 22517), (22521, 22523), (22527, 22529), (22533, 22535), (22539, 22541),
    (22545, 22547), (22551, 22553), (22557, 22559), (22563, 22565), (22569, 22571),
    (22575, 22577), (22581, 22583), (22587, 22589), (22593, 22595), (22599, 22601),
    (22605, 22607), (22611, 22613), (22617, 22619), (22623, 22625), (22629, 22631),
    (22635, 22637), (22641, 22643), (22647, 22649), (22653, 22655), (22659, 22661),
    (22665, 22667), (22671, 22673), (22677, 22679), (22683, 22685), (22689, 22691),
    (22695, 22697), (22701, 22703), (22707, 22709), (22713, 22715), (22719, 22721),
    (22725, 22727), (22731, 22733), (22737, 22739), (22743, 22745), (22749, 22751),
    (22755, 22757), (22761, 22763), (22767, 22769), (22773, 22775), (22779, 22781),
    (22785, 22787), (22791, 22793), (22797, 22799), (22803, 22805), (22809, 22811),
    (22815, 22817), (22821, 22823), (22827, 22829), (22833, 22835), (22839, 22841),
    (22845, 22847), (22851, 22853), (22857, 22859), (22863, 22865), (22869, 22871),
    (22875, 22877), (22881, 22883), (22887, 22889), (22893, 22895), (22899, 22901),
    (22905, 22907), (22911, 22913), (22917, 22919), (22923, 22925), (22929, 22931),
    (22935, 22937), (22941, 22943), (22947, 22949), (22953, 22955), (22959, 22961),
    (22965, 22967), (22971, 22973), (22977, 22979), (22983, 22985), (22989, 22991),
    (22995, 22997), (23001, 23003), (23007, 23009), (23013, 23015), (23019, 23021),
    (23025, 23027), (23031, 23033), (23037, 23039), (23043, 23045), (23049, 23051),
    (23055, 23057), (23061, 23063), (23067, 23069), (23073, 23075), (23079, 23081),
    (23085, 23087), (23091, 23093), (23097, 23099), (23103, 23105), (23109, 23111),
    (23115, 23117), (23121, 23123), (23127, 23129), (23133, 23135), (23139, 23141),
    (23145, 23147), (23151, 23153), (23157, 23159), (23163, 23165), (23169, 23171),
    (23175, 23177), (23181, 23183), (23187, 23189), (23193, 23195), (23199, 23201),
    (23205, 23207), (23211, 23213), (23217, 23219), (23223, 23225), (23229, 23231),
    (23235, 23237), (23241, 23243), (23247, 23249), (23253, 23255), (23259, 23261),
    (23265, 23267), (23271, 23273), (23277, 23279), (23283, 23285), (23289, 23291),
    (23295, 23297), (23301, 23303), (23307, 23309), (23313, 23315), (23319, 23321),
    (23325, 23327), (23331, 23333), (23337, 23339), (23343, 23345), (23349, 23351),
    (23355, 23357), (23361, 23363), (23367, 23369), (23373, 23375), (23379, 23381),
    (23385, 23387), (23391, 23393), (23397, 23399), (23403, 23405), (23409, 23411),
    (23415, 23417), (23421, 23423), (23427, 23429), (23433, 23435), (23439, 23441),
    (23445, 23447), (23451, 23453), (23457, 23459), (23463, 23465), (23469, 23471),
    (23475, 23477), (23481, 23483), (23487, 23489), (23493, 23495), (23499, 23501),
    (23505, 23507), (23511, 23513), (23517, 23519), (23523, 23525), (23529, 23531),
    (23535, 23537), (23541, 23543), (23547, 23549), (23553, 23555), (23559, 23561),
    (23565, 23567), (23571, 23573), (23577, 23579), (23583, 23585), (23589, 23591),
    (23595, 23597), (23601, 23603), (23607, 23609), (23613, 23615), (23619, 23621),
    (23625, 23627), (23631, 23633), (23637, 23639), (23643, 23645), (23649, 23651),
    (23655, 23657), (23661, 23663), (23667, 23669), (23673, 23675), (23679, 23681),
    (23685, 23687), (23691, 23693), (23697, 23699), (23703, 23705), (23709, 23711),
    (23715, 23717), (23721, 23723), (23727, 23729), (23733, 23735), (23739, 23741),
    (23745, 23747), (23751, 23753), (23757, 23759), (23763, 23765), (23769, 23771),
    (23775, 23777), (23781, 23783), (23787, 23789), (23793, 23795), (23799, 23801),
    (23805, 23807), (23811, 23813), (23817, 23819), (23823, 23825), (23829, 23831),
    (23835, 23837), (23841, 23843), (23847, 23849), (23853, 23855), (23859, 23861),
    (23865, 23867), (23871, 23873), (23877, 23879), (23883, 23885), (23889, 23891),
    (23895, 23897), (23901, 23903), (23907, 23909), (23913, 23915), (23919, 23921),
    (23925, 23927), (23931, 23933), (23937, 23939), (23943, 23945), (23949, 23951),
    (23955, 23957), (23961, 23963), (23967, 23969), (23973, 23975), (23979, 23981),
    (23985, 23987), (23991, 23993), (23997, 23999), (24003, 24005), (24009, 24011),
    (24015, 24017), (24021, 24023), (24027, 24029), (24033, 24035), (24039, 24041),
    (24045, 24047), (24051, 24053), (24057, 24059), (24063, 24063), (24065, 24065),
    (24067, 24067), (24069, 24069), (24071, 24071), (24073, 24073), (24075, 24075),
    (24077, 24077), (24079, 24079), (24081, 24081), (24083, 24083), (24085, 24085),
    (24087, 24087), (24089, 24089), (24091, 24091), (24093, 24093), (24194, 24194),
    (24196, 24196), (24198, 24198), (24200, 24200), (24202, 24202), (24204, 24204),
    (24206, 24206), (24208, 24208), (24210, 24210), (24212, 24212), (24214, 24214),
    (24216, 24216), (24218, 24218), (24220, 24220), (24222, 24222), (24224, 24224),
    (24226, 24226), (24228, 24228), (24230, 24230), (24232, 24232), (24234, 24234),
    (24236, 24236), (24238, 24238), (24240, 24240), (24242, 24242), (24244, 24244),
    (24246, 24246), (24248, 24248), (24250, 24250), (24252, 24252), (24254, 24254),
    (24256, 24256), (24258, 24258), (24260, 24260), (24262, 24262), (24264, 24264),
    (24266, 24266), (24268, 24268), (24270, 24270), (24272, 24272), (24274, 24274),
    (24276, 24276), (24278, 24278), (24280, 24280), (24282, 24282), (24284, 24284),
    (24286, 24286), (24288, 24288), (24290, 24290), (24292, 24292), (24294, 24294),
    (24296, 24296), (24391, 24391), (24393, 24393), (24395, 24395), (24397, 24397),
    (24399, 24399), (24401, 24401), (24407, 24408), (24411, 24412), (24415, 24416),
    (24419, 24420), (24423, 24424), (24427, 24428), (24431, 24432), (24435, 24436),
    (24439, 24440), (24443, 24444), (24447, 24448), (24451, 24452), (24455, 24456),
    (24459, 24460), (24463, 24464), (24467, 24468), (24471, 24471), (24473, 24473),
    (24475, 24475), (24477, 24477), (24479, 24479), (24481, 24481), (24483, 24483),
    (24485, 24485), (24487, 24487), (24489, 24489), (24491, 24491), (24493, 24493),
    (24495, 24495), (24497, 24497), (24499, 24499), (24501, 24501), (24503, 24503),
    (24505, 24505), (24507, 24507), (24509, 24509), (24511, 24511), (24513, 24513),
    (24515, 24515), (24517, 24517), (24519, 24519), (24521, 24521), (24523, 24523),
    (24525, 24525), (24527, 24527), (24529, 24529), (24531, 24531), (24533, 24533),
    (24535, 24535), (24537, 24537), (24539, 24539), (24541, 24541), (24543, 24543),
    (24545, 24545), (24547, 24547), (24549, 24549), (24551, 24551), (24553, 24553),
    (24555, 24555), (24557, 24557), (24559, 24559), (24561, 24561), (24563, 24563),
    (24565, 24565), (24567, 24567), (24569, 24569), (24571, 24571), (24573, 24573),
    (24575, 24575), (24577, 24577), (24579, 24579), (24581, 24581), (24583, 24583),
    (24585, 24585), (24587, 24587), (24589, 24589), (24591, 24591), (24593, 24593),
    (24595, 24595), (24597, 24597), (24663, 24663), (24665, 24665), (24667, 24667),
    (24669, 24669), (24671, 24671), (24673, 24673), (24675, 24675), (24677, 24677),
    (24679, 24679), (24681, 24681), (24683, 24683), (24685, 24685), (24687, 24687),
    (24689, 24689), (24691, 24691), (24693, 24693), (24695, 24695), (24697, 24697),
    (24699, 24699), (24701, 24701), (24703, 24703), (24705, 24705), (24707, 24707),
    (24709, 24709), (24711, 24711), (24713, 24713), (24715, 24715), (24717, 24717),
    (24719, 24719), (24721, 24721), (24723, 24723), (24725, 24725), (24727, 24727),
    (24729, 24729), (24731, 24731), (24733, 24733), (24735, 24735), (24737, 24737),
    (24739, 24739), (24741, 24741), (24743, 24743), (24745, 24745), (24747, 24747),
    (24749, 24749), (24751, 24751), (24753, 24753), (24755, 24755), (24757, 24757),
    (24759, 24759), (24761, 24761), (24763, 24763), (24765, 24765), (24767, 24767),
    (24769, 24769), (24771, 24771), (24773, 24773), (24775, 24775), (24777, 24777),
    (24779, 24779), (24781, 24781), (24783, 24783), (24785, 24785), (24787, 24787),
    (24789, 24789), (24791, 24791), (24793, 24793), (24795, 24795), (24797, 24797),
    (24799, 24799), (24801, 24801), (24803, 24803), (24805, 24805), (24807, 24807),
    (24809, 24809), (24811, 24811), (24813, 24813), (24815, 24815), (24817, 24817),
    (24819, 24819), (24821, 24821), (24999, 24999), (25001, 25001), (25003, 25003),
    (25005, 25005), (25007, 25007), (25009, 25009), (25011, 25011), (25013, 25013),
    (25015, 25015), (25017, 25017), (25019, 25019), (25021, 25021), (25023, 25023),
    (25025, 25025), (25027, 25027), (25029, 25029), (25031, 25031), (25033, 25033),
    (25035, 25035), (25037, 25037), (25039, 25039), (25041, 25041), (25043, 25043),
    (25045, 25045), (25047, 25047), (25049, 25049), (25051, 25051), (25053, 25053),
    (25055, 25055), (25057, 25057), (25059, 25059), (25061, 25061), (25063, 25063),
    (25065, 25065), (25067, 25067), (25069, 25069), (25071, 25071), (25073, 25073),
    (25075, 25075), (25077, 25077), (25189, 25189), (25191, 25191), (25193, 25193),
    (25195, 25195), (25197, 25197), (25199, 25199), (25201, 25201), (25203, 25203),
    (25205, 25205), (25207, 25207), (25209, 25209), (25211, 25211), (25213, 25213),
    (25215, 25215), (25217, 25217), (25219, 25219), (25221, 25221), (25223, 25223),
    (25225, 25225), (25227, 25227), (25229, 25229), (25231, 25231), (25233, 25233),
    (25235, 25235), (25237, 25237), (25239, 25239), (25241, 25241), (25243, 25243),
    (25245, 25245), (25247, 25247), (25249, 25249), (25251, 25251), (25253, 25253),
    (25255, 25255), (25257, 25257), (25259, 25259), (25261, 25261), (25263, 25263),
    (25265, 25265), (25267, 25267), (25269, 25271), (25275, 25277), (25281, 25283),
    (25287, 25289), (25293, 25295), (25299, 25301), (25305, 25307), (25311, 25313),
    (25317, 25319), (25323, 25325), (25329, 25331), (25335, 25337), (25341, 25343),
    (25347, 25349), (25353, 25355), (25359, 25361), (25365, 25367), (25371, 25373),
    (25377, 25379), (25383, 25385), (25389, 25391), (25395, 25397), (25401, 25403),
    (25407, 25409), (25413, 25415), (25419, 25421), (25425, 25427), (25431, 25433),
    (25437, 25439), (25443, 25445), (25449, 25451), (25455, 25457), (25461, 25463),
    (25467, 25469), (25473, 25475), (25479, 25481), (25485, 25487), (25491, 25493),
    (25497, 25499), (25503, 25505), (25509, 25511), (25515, 25517), (25521, 25523),
    (25527, 25529), (25533, 25535), (25539, 25541), (25545, 25547), (25551, 25553),
    (25557, 25559), (25563, 25565), (25569, 25571), (25575, 25577), (25581, 25583),
    (25587, 25589), (25593, 25593), (25595, 25595), (25597, 25597), (25603, 25603),
    (25605, 25605), (25607, 25607), (25609, 25609), (25611, 25611), (25613, 25613),
    (25615, 25615), (25617, 25617), (25619, 25619), (25621, 25621), (25623, 25623),
    (25625, 25625), (25627, 25627), (25629, 25629), (25631, 25631), (25633, 25633),
    (25635, 25635), (25637, 25637), (25639, 25639), (25641, 25641), (25643, 25643),
    (25645, 25645), (25647, 25647), (25649, 25649), (25651, 25651), (25653, 25653),
    (25655, 25655), (25657, 25657), (25659, 25659), (25661, 25661), (25663, 25663),
    (25665, 25665), (25667, 25667), (25669, 25669), (25671, 25671), (25673, 25673),
    (25675, 25675), (25677, 25677), (25679, 25679), (25681, 25681), (25683, 25683),
    (25685, 25685), (25687, 25687), (25689, 25691), (25695, 25697), (25701, 25703),
    (25707, 25709), (25713, 25715), (25719, 25721), (25725, 25727), (25731, 25733),
    (25737, 25739), (25743, 25745), (25749, 25751), (25755, 25757), (25761, 25763),
    (25767, 25769), (25773, 25775), (25779, 25781), (25785, 25787), (25791, 25793),
    (25797, 25799), (25803, 25805), (25809, 25811), (25815, 25817), (25821, 25823),
    (25827, 25829), (25833, 25835), (25839, 25841), (25845, 25847), (25851, 25853),
    (25857, 25859), (25863, 25865), (25869, 25871), (25875, 25877), (25881, 25883),
    (25887, 25889), (25893, 25895), (25899, 25901), (25905, 25907), (25911, 25913),
    (25917, 25919), (25923, 25925), (25929, 25931), (25935, 25937), (25941, 25943),
    (25947, 25949), (25953, 25955), (25959, 25961), (25965, 25967), (25971, 25973),
    (25977, 25979), (25983, 25985), (25989, 25991), (25995, 25997), (26001, 26003),
    (26007, 26009), (26014, 26014), (26016, 26016), (26018, 26018), (26020, 26020),
    (26022, 26022), (26024, 26024), (26026, 26026), (26028, 26028), (26030, 26030),
    (26032, 26032), (26034, 26034), (26036, 26036), (26038, 26038), (26040, 26040),
    (26042, 26042), (26044, 26044), (26046, 26046), (26048, 26048), (26050, 26050),
    (26052, 26052), (26054, 26054), (26056, 26056), (26058, 26058), (26060, 26060),
    (26062, 26062), (26064, 26064), (26066, 26066), (26068, 26068), (26070, 26070),
    (26072, 26072), (26074, 26074), (26076, 26076), (26078, 26078), (26080, 26080),
    (26082, 26082), (26084, 26084), (26086, 26086), (26088, 26088), (26090, 26090),
    (26092, 26092), (26094, 26094), (26096, 26096), (26098, 26098), (26126, 26128),
    (26132, 26134), (26138, 26140), (26144, 26146), (26150, 26152), (26156, 26158),
    (26162, 26164), (26168, 26170), (26174, 26176), (26180, 26182), (26186, 26188),
    (26192, 26194), (26198, 26200), (26204, 26206), (26210, 26212), (26216, 26218),
    (26222, 26224), (26228, 26230), (26234, 26236), (26240, 26242), (26246, 26248),
    (26252, 26254), (26258, 26260), (26264, 26266), (26270, 26272), (26276, 26278),
    (26282, 26284), (26288, 26290), (26294, 26296), (26300, 26302), (26306, 26308),
    (26312, 26314), (26318, 26320), (26324, 26326), (26330, 26332), (26336, 26338),
    (26342, 26344), (26348, 26350), (26354, 26356), (26360, 26362), (26366, 26368),
    (26372, 26374), (26378, 26380), (26384, 26386), (26390, 26392), (26396, 26398),
    (26402, 26404), (26408, 26410), (26414, 26416), (26420, 26422), (26426, 26428),
    (26432, 26434), (26438, 26440), (26444, 26446), (26453, 26453), (26455, 26455),
    (26457, 26457), (26459, 26459), (26461, 26461), (26463, 26463), (26465, 26465),
    (26467, 26467), (26469, 26469), (26471, 26471), (26473, 26473), (26475, 26475),
    (26477, 26477), (26479, 26479), (26481, 26481), (26483, 26483), (26485, 26485),
    (26487, 26487), (26489, 26489), (26491, 26491), (26493, 26493), (26495, 26495),
    (26497, 26497), (26499, 26499), (26501, 26501), (26503, 26503), (26505, 26505),
    (26507, 26507), (26509, 26509), (26511, 26511), (26513, 26513), (26515, 26515),
    (26517, 26517), (26519, 26519), (26521, 26521), (26523, 26523), (26525, 26525),
    (26527, 26527), (26529, 26529), (26531, 26531), (26533, 26533), (26535, 26535),
    (26537, 26537), (26539, 26539), (26541, 26541), (26543, 26543), (26545, 26545),
    (26547, 26547), (26549, 26549), (26551, 26551), (26553, 26553), (26555, 26555),
    (26557, 26557), (26559, 26559), (26561, 26561), (26563, 26563), (26565, 26565),
    (26567, 26567), (26569, 26569), (26571, 26571), (26573, 26573), (26575, 26575),
    (26577, 26577), (26579, 26579), (26581, 26581), (26583, 26583), (26585, 26585),
    (26587, 26587), (26589, 26589), (26591, 26591), (26593, 26593), (26595, 26595),
    (26597, 26597), (26599, 26599), (26601, 26601), (26603, 26603), (26605, 26605),
    (26607, 26607), (26609, 26609), (26611, 26611), (26613, 26613), (26615, 26615),
    (26617, 26617), (26619, 26619), (26621, 26621), (26623, 26623), (26625, 26625),
    (26627, 26627), (26629, 26629), (26631, 26631), (26633, 26633), (26635, 26635),
    (26637, 26637), (26639, 26639), (26641, 26641), (26643, 26643), (26645, 26645),
    (26647, 26647), (26649, 26649), (26651, 26651), (26653, 26653), (26655, 26655),
    (26657, 26657), (26659, 26659), (26661, 26661), (26663, 26663), (26665, 26665),
    (26667, 26667), (26669, 26669), (26671, 26671), (26673, 26673), (26675, 26675),
    (26677, 26677), (26679, 26679), (26681, 26681), (26683, 26683), (26685, 26685),
    (26687, 26687), (26689, 26689), (26691, 26691), (26693, 26693), (26695, 26695),
    (26697, 26697), (26699, 26699), (26701, 26701), (26703, 26703), (26705, 26705),
    (26707, 26707), (26709, 26709), (26711, 26711), (26713, 26713), (26715, 26715),
    (26717, 26717), (26719, 26719), (26721, 26721), (26723, 26723), (26761, 26761),
    (26763, 26763), (26765, 26765), (26767, 26767), (26769, 26769), (26771, 26771),
    (26773, 26773), (26775, 26775), (26777, 26777), (26779, 26779), (26781, 26781),
    (26783, 26783), (26785, 26785), (26787, 26787), (26789, 26789), (26791, 26791),
    (26793, 26793), (26795, 26795), (26797, 26797), (26799, 26799), (26801, 26801),
    (26803, 26803), (26805, 26805), (26807, 26807), (26810, 26810), (26812, 26812),
    (26814, 26814), (26816, 26816), (26818, 26818), (26820, 26820), (26822, 26822),
    (26824, 26824), (26826, 26826), (26828, 26828), (26830, 26830), (26832, 26832),
    (26834, 26834), (26836, 26836), (26838, 26838), (26840, 26840), (26842, 26842),
    (26844, 26844), (26846, 26846), (26848, 26848), (26850, 26850), (26852, 26852),
    (26854, 26854), (26856, 26856), (26858, 26858), (26860, 26860), (26862, 26862),
    (26864, 26864), (26866, 26866), (26868, 26868), (26870, 26870), (26872, 26872),
    (26874, 26874), (26876, 26876), (26878, 26878), (26880, 26880), (26882, 26882),
    (26884, 26884), (26886, 26886), (26888, 26888), (26890, 26890), (26892, 26892),
    (26894, 26894), (26896, 26898), (26902, 26904), (26908, 26910), (26914, 26916),
    (26920, 26922), (26926, 26928), (26932, 26934), (26938, 26940), (26944, 26946),
    (26950, 26952), (26956, 26958), (26962, 26964), (26968, 26970), (26974, 26976),
    (26980, 26982), (26986, 26988), (26992, 26994), (26998, 27000), (27004, 27006),
    (27010, 27012), (27016, 27018), (27022, 27024), (27028, 27030), (27034, 27036),
    (27040, 27042), (27046, 27048), (27052, 27054), (27058, 27060), (27064, 27066),
    (27070, 27072), (27076, 27078), (27082, 27084), (27088, 27090), (27094, 27096),
    (27100, 27102), (27106, 27108), (27112, 27114), (27118, 27120), (27124, 27126),
    (27130, 27132), (27136, 27138), (27142, 27144), (27148, 27150), (27154, 27156),
    (27160, 27162), (27166, 27168), (27172, 27174), (27178, 27180), (27184, 27186),
    (27190, 27192), (27196, 27198), (27202, 27204), (27208, 27210), (27214, 27216),
    (27221, 27221), (27223, 27223), (27225, 27225), (27227, 27227), (27229, 27229),
    (27231, 27231), (27233, 27233), (27235, 27235), (27237, 27237), (27239, 27239),
    (27241, 27241), (27243, 27243), (27245, 27245), (27247, 27247), (27249, 27249),
    (27251, 27251), (27253, 27253), (27255, 27255), (27257, 27257), (27259, 27259),
    (27261, 27261), (27263, 27263), (27265, 27265), (27267, 27267), (27269, 27269),
    (27271, 27271), (27273, 27273), (27275, 27275), (27277, 27277), (27279, 27279),
    (27281, 27281), (27283, 27283), (27285, 27285), (27287, 27287), (27289, 27289),
    (27291, 27291), (27293, 27293), (27295, 27295), (27297, 27297), (27299, 27299),
    (27301, 27301), (27303, 27303), (27305, 27305), (27307, 27309), (27313, 27315),
    (27319, 27321), (27325, 27327), (27331, 27333), (27337, 27339), (27343, 27345),
    (27349, 27351), (27355, 27357), (27361, 27363), (27367, 27369), (27373, 27375),
    (27379, 27381), (27385, 27387), (27391, 27393), (27397, 27399), (27403, 27405),
    (27409, 27411), (27415, 27417), (27421, 27423), (27427, 27429), (27433, 27435),
    (27439, 27441), (27445, 27447), (27451, 27453), (27457, 27459), (27463, 27465),
    (27469, 27471), (27475, 27477), (27481, 27483), (27487, 27489), (27493, 27495),
    (27499, 27501), (27505, 27507), (27511, 27513), (27517, 27519), (27523, 27525),
    (27529, 27531), (27535, 27537), (27541, 27543), (27547, 27549), (27553, 27555),
    (27559, 27561), (27565, 27567), (27571, 27573), (27577, 27579), (27583, 27585),
    (27589, 27591), (27595, 27597), (27601, 27603), (27607, 27609), (27613, 27615),
    (27619, 27621), (27625, 27627), (27633, 27633), (27635, 27635), (27637, 27637),
    (27639, 27639), (27641, 27641), (27643, 27643), (27645, 27645), (27647, 27647),
    (27649, 27649), (27651, 27651), (27653, 27653), (27655, 27655), (27657, 27657),
    (27659, 27659), (27661, 27661), (27663, 27663), (27665, 27665), (27667, 27667),
    (27669, 27669), (27671, 27671), (27673, 27673), (27675, 27675), (27677, 27677),
    (27679, 27679), (27681, 27681), (27683, 27683), (27685, 27685), (27687, 27687),
    (27689, 27689), (27691, 27691), (27693, 27693), (27695, 27695), (27697, 27697),
    (27699, 27699), (27701, 27701), (27703, 27703), (27705, 27705), (27707, 27707),
    (27709, 27709), (27711, 27711), (27713, 27713), (27715, 27715), (27717, 27717),
    (27719, 27721), (27725, 27727), (27731, 27733), (27737, 27739), (27743, 27745),
    (27749, 27751), (27755, 27757), (27761, 27763), (27767, 27769), (27773, 27775),
    (27779, 27781), (27785, 27787), (27791, 27793), (27797, 27799), (27803, 27805),
    (27809, 27811), (27815, 27817), (27821, 27823), (27827, 27829), (27833, 27835),
    (27839, 27841), (27845, 27847), (27851, 27853), (27857, 27859), (27863, 27865),
    (27869, 27871), (27875, 27877), (27881, 27883), (27887, 27889), (27893, 27895),
    (27899, 27901), (27905, 27907), (27911, 27913), (27917, 27919), (27923, 27925),
    (27929, 27931), (27935, 27937), (27941, 27943), (27947, 27949), (27953, 27955),
    (27959, 27961), (27965, 27967), (27971, 27973), (27977, 27979), (27983, 27985),
    (27989, 27991), (27995, 27997), (28001, 28003), (28007, 28009), (28013, 28015),
    (28019, 28021), (28025, 28027), (28031, 28033), (28037, 28039), (28050, 28050),
    (28052, 28052), (28054, 28054), (28056, 28056), (28058, 28058), (28060, 28060),
    (28062, 28062), (28064, 28064), (28066, 28066), (28068, 28068), (28070, 28070),
    (28072, 28072), (28074, 28074), (28076, 28076), (28078, 28078), (28080, 28080),
    (28082, 28082), (28084, 28084), (28086, 28086), (28088, 28088), (28090, 28090),
    (28092, 28092), (28094, 28094), (28096, 28096), (28098, 28098), (28100, 28100),
    (28102, 28102), (28104, 28104), (28106, 28106), (28108, 28108), (28110, 28110),
    (28112, 28112), (28114, 28114), (28116, 28116), (28118, 28118), (28120, 28120),
    (28122, 28122), (28124, 28124), (28126, 28126), (28128, 28128), (28130, 28130),
    (28132, 28132), (28134, 28134), (28136, 28138), (28142, 28144), (28148, 28150),
    (28154, 28156), (28160, 28162), (28166, 28168), (28172, 28174), (28178, 28180),
    (28184, 28186), (28190, 28192), (28196, 28198), (28202, 28204), (28208, 28210),
    (28214, 28216), (28220, 28222), (28226, 28228), (28232, 28234), (28238, 28240),
    (28244, 28246), (28250, 28252), (28256, 28258), (28262, 28264), (28268, 28270),
    (28274, 28276), (28280, 28282), (28286, 28288), (28292, 28294), (28298, 28300),
    (28304, 28306), (28310, 28312), (28316, 28318), (28322, 28324), (28328, 28330),
    (28334, 28336), (28340, 28342), (28346, 28348), (28352, 28354), (28358, 28360),
    (28364, 28366), (28370, 28372), (28376, 28378), (28382, 28384), (28388, 28390),
    (28394, 28396), (28400, 28402), (28406, 28408), (28412, 28414), (28418, 28420),
    (28424, 28426), (28430, 28432), (28436, 28438), (28442, 28444), (28448, 28450),
    (28454, 28456), (28461, 28461), (28463, 28463), (28465, 28465), (28467, 28467),
    (28469, 28469), (28471, 28471), (28473, 28473), (28475, 28475), (28477, 28477),
    (28479, 28479), (28481, 28481), (28483, 28483), (28485, 28485), (28487, 28487),
    (28489, 28489), (28491, 28491), (28493, 28493), (28495, 28495), (28497, 28497),
    (28499, 28499), (28501, 28501), (28503, 28503), (28505, 28505), (28507, 28507),
    (28509, 28509), (28511, 28511), (28513, 28513), (28515, 28515), (28517, 28517),
    (28519, 28519), (28521, 28521), (28523, 28523), (28525, 28525), (28527, 28527),
    (28529, 28529), (28531, 28531), (28533, 28533), (28535, 28535), (28537, 28537),
    (28539, 28539), (28541, 28541), (28543, 28543), (28545, 28545), (28547, 28549),
    (28553, 28555), (28559, 28561), (28565, 28567), (28571, 28573), (28577, 28579),
    (28583, 28585), (28589, 28591), (28595, 28597), (28601, 28603), (28607, 28609),
    (28613, 28615), (28619, 28621), (28625, 28627), (28631, 28633), (28637, 28639),
    (28643, 28645), (28649, 28651), (28655, 28657), (28661, 28663), (28667, 28669),
    (28673, 28675), (28679, 28681), (28685, 28687), (28691, 28693), (28697, 28699),
    (28703, 28705), (28709, 28711), (28715, 28717), (28721, 28723), (28727, 28729),
    (28733, 28735), (28739, 28741), (28745, 28747), (28751, 28753), (28757, 28759),
    (28763, 28765), (28769, 28771), (28775, 28777), (28781, 28783), (28787, 28789),
    (28793, 28795), (28799, 28801), (28805, 28807), (28811, 28813), (28817, 28819),
    (28823, 28825), (28829, 28831), (28835, 28837), (28841, 28843), (28847, 28849),
    (28853, 28855), (28859, 28861), (28865, 28867), (28872, 28872), (28874, 28874),
    (28876, 28876), (28878, 28878), (28880, 28880), (28882, 28882), (28884, 28884),
    (28886, 28886), (28888, 28888), (28890, 28890), (28892, 28892), (28894, 28894),
    (28896, 28896), (28898, 28898), (28900, 28900), (28902, 28902), (28904, 28904),
    (28906, 28906), (28908, 28908), (28910, 28910), (28912, 28912), (28914, 28914),
    (28916, 28916), (28918, 28918), (28920, 28920), (28922, 28922), (28924, 28924),
    (28926, 28926), (28928, 28928), (28930, 28930), (28932, 28932), (28934, 28934),
    (28936, 28936), (28938, 28938), (28940, 28940), (28942, 28942), (28944, 28944),
    (28946, 28946), (28948, 28948), (28950, 28950), (28952, 28952), (28954, 28954),
    (28956, 28956), (28958, 28960), (28964, 28966), (28970, 28972), (28976, 28978),
    (28982, 28984), (28988, 28990), (28994, 28996), (29000, 29002), (29006, 29008),
    (29012, 29014), (29018, 29020), (29024, 29026), (29030, 29032), (29036, 29038),
    (29042, 29044), (29048, 29050), (29054, 29056), (29060, 29062), (29066, 29068),
    (29072, 29074), (29078, 29080), (29084, 29086), (29090, 29092), (29096, 29098),
    (29102, 29104), (29108, 29110), (29114, 29116), (29120, 29122), (29126, 29128),
    (29132, 29134), (29138, 29140), (29144, 29146), (29150, 29152), (29156, 29158),
    (29162, 29164), (29168, 29170), (29174, 29176), (29180, 29182), (29186, 29188),
    (29192, 29194), (29198, 29200), (29204, 29206), (29210, 29212), (29216, 29218),
    (29222, 29224), (29228, 29230), (29234, 29236), (29240, 29242), (29246, 29248),
    (29252, 29254), (29258, 29260), (29264, 29266), (29270, 29272), (29276, 29278),
    (29284, 29284), (29286, 29286), (29288, 29288), (29290, 29290), (29292, 29292),
    (29294, 29294), (29296, 29296), (29298, 29298), (29300, 29300), (29302, 29302),
    (29304, 29304), (29306, 29306), (29308, 29308), (29310, 29310), (29312, 29312),
    (29314, 29314), (29316, 29316), (29318, 29318), (29320, 29320), (29322, 29322),
    (29324, 29324), (29326, 29326), (29328, 29328), (29330, 29330), (29332, 29332),
    (29334, 29334), (29336, 29336), (29338, 29338), (29340, 29340), (29342, 29342),
    (29344, 29344), (29346, 29346), (29348, 29348), (29350, 29350), (29352, 29352),
    (29354, 29354), (29356, 29356), (29358, 29358), (29360, 29360), (29362, 29362),
    (29364, 29364), (29366, 29366), (29368, 29368), (29370, 29372), (29376, 29378),
    (29382, 29384), (29388, 29390), (29394, 29396), (29400, 29402), (29406, 29408),
    (29412, 29414), (29418, 29420), (29424, 29426), (29430, 29432), (29436, 29438),
    (29442, 29444), (29448, 29450), (29454, 29456), (29460, 29462), (29466, 29468),
    (29472, 29474), (29478, 29480), (29484, 29486), (29490, 29492), (29496, 29498),
    (29502, 29504), (29508, 29510), (29514, 29516), (29520, 29522), (29526, 29528),
    (29532, 29534), (29538, 29540), (29544, 29546), (29550, 29552), (29556, 29558),
    (29562, 29564), (29568, 29570), (29574, 29576), (29580, 29582), (29586, 29588),
    (29592, 29594), (29598, 29600), (29604, 29606), (29610, 29612), (29616, 29618),
    (29622, 29624), (29628, 29630), (29634, 29636), (29640, 29642), (29646, 29648),
    (29652, 29654), (29658, 29660), (29664, 29666), (29670, 29672), (29676, 29678),
    (29682, 29684), (29688, 29690), (29695, 29695), (29697, 29697), (29699, 29699),
    (29701, 29701), (29703, 29703), (29705, 29705), (29707, 29707), (29709, 29709),
    (29711, 29711), (29713, 29713), (29715, 29715), (29717, 29717), (29719, 29719),
    (29721, 29721), (29723, 29723), (29725, 29725), (29727, 29727), (29729, 29729),
    (29731, 29731), (29733, 29733), (29735, 29735), (29737, 29737), (29739, 29739),
    (29741, 29741), (29743, 29743), (29745, 29745), (29747, 29747), (29749, 29749),
    (29751, 29751), (29753, 29753), (29755, 29755), (29757, 29757), (29759, 29759),
    (29761, 29761), (29763, 29763), (29765, 29765), (29767, 29767), (29769, 29769),
    (29771, 29771), (29773, 29773), (29775, 29775), (29777, 29777), (29779, 29779),
    (29781, 29783), (29787, 29789), (29793, 29795), (29799, 29801), (29805, 29807),
    (29811, 29813), (29817, 29819), (29823, 29825), (29829, 29831), (29835, 29837),
    (29841, 29843), (29847, 29849), (29853, 29855), (29859, 29861), (29865, 29867),
    (29871, 29873), (29877, 29879), (29883, 29885), (29889, 29891), (29895, 29897),
    (29901, 29903), (29907, 29909), (29913, 29915), (29919, 29921), (29925, 29927),
    (29931, 29933), (29937, 29939), (29943, 29945), (29949, 29951), (29955, 29957),
    (29961, 29963), (29967, 29969), (29973, 29975), (29979, 29981), (29985, 29987),
    (29991, 29993), (29997, 29999), (30003, 30005), (30009, 30011), (30015, 30017),
    (30021, 30023), (30027, 30029), (30033, 30035), (30039, 30041), (30045, 30047),
    (30051, 30053), (30057, 30059), (30063, 30065), (30069, 30071), (30075, 30077),
    (30081, 30083), (30087, 30089), (30093, 30095), (30099, 30101), (30106, 30106),
    (30108, 30108), (30110, 30110), (30112, 30112), (30114, 30114), (30116, 30116),
    (30118, 30118), (30120, 30120), (30122, 30122), (30124, 30124), (30126, 30126),
    (30128, 30128), (30130, 30130), (30132, 30132), (30134, 30134), (30136, 30136),
    (30138, 30138), (30140, 30140), (30142, 30142), (30144, 30144), (30146, 30146),
    (30148, 30148), (30150, 30150), (30152, 30152), (30154, 30154), (30156, 30156),
    (30158, 30158), (30160, 30160), (30162, 30162), (30164, 30164), (30166, 30166),
    (30168, 30168), (30170, 30170), (30172, 30172), (30174, 30174), (30176, 30176),
    (30178, 30178), (30180, 30180), (30182, 30182), (30184, 30184), (30186, 30186),
    (30188, 30188), (30190, 30190), (30192, 30194), (30198, 30200), (30204, 30206),
    (30210, 30212), (30216, 30218), (30222, 30224), (30228, 30230), (30234, 30236),
    (30240, 30242), (30246, 30248), (30252, 30254), (30258, 30260), (30264, 30266),
    (30270, 30272), (30276, 30278), (30282, 30284), (30288, 30290), (30294, 30296),
    (30300, 30302), (30306, 30308), (30312, 30314), (30318, 30320), (30324, 30326),
    (30330, 30332), (30336, 30338), (30342, 30344), (30348, 30350), (30354, 30356),
    (30360, 30362), (30366, 30368), (30372, 30374), (30378, 30380), (30384, 30386),
    (30390, 30392), (30396, 30398), (30402, 30404), (30408, 30410), (30414, 30416),
    (30420, 30422), (30426, 30428), (30432, 30434), (30438, 30440), (30444, 30446),
    (30450, 30452), (30456, 30458), (30462, 30464), (30468, 30470), (30474, 30476),
    (30480, 30482), (30486, 30488), (30492, 30494), (30498, 30500), (30504, 30506),
    (30510, 30512), (30520, 30520), (30522, 30522), (30524, 30524), (30526, 30526),
    (30528, 30528), (30530, 30530), (30532, 30532), (30534, 30534), (30536, 30536),
    (30538, 30538), (30540, 30540), (30542, 30542), (30544, 30544), (30546, 30546),
    (30548, 30548), (30550, 30550), (30552, 30552), (30554, 30554), (30556, 30556),
    (30558, 30558), (30560, 30560), (30562, 30562), (30564, 30564), (30566, 30566),
    (30568, 30568), (30570, 30570), (30572, 30572), (30574, 30574), (30576, 30576),
    (30578, 30578), (30580, 30580), (30582, 30582), (30584, 30584), (30586, 30586),
    (30588, 30588), (30590, 30590), (30592, 30592), (30594, 30594), (30596, 30596),
    (30598, 30598), (30600, 30600), (30602, 30602), (30604, 30604), (30606, 30606),
    (30608, 30608), (30610, 30610), (30612, 30612), (30614, 30614), (30616, 30616),
    (30618, 30618), (30620, 30620), (30622, 30622), (30624, 30624), (30626, 30626),
    (30628, 30628), (30630, 30630), (30632, 30632), (30634, 30634), (30636, 30636),
    (30638, 30638), (30640, 30640), (30642, 30642), (30644, 30644), (30646, 30646),
    (30648, 30648), (30650, 30650), (30652, 30652), (30654, 30654), (30656, 30656),
    (30658, 30658), (30660, 30660), (30662, 30662), (30664, 30664), (30666, 30666),
    (30668, 30668), (30670, 30670), (30672, 30672), (30674, 30674), (30676, 30676),
    (30678, 30678), (30680, 30680), (30682, 30682), (30684, 30684), (30686, 30686),
    (30688, 30688), (30690, 30690), (30692, 30692), (30694, 30694), (30696, 30696),
    (30698, 30698), (30700, 30700), (30702, 30702), (30704, 30704), (30706, 30706),
    (30708, 30708), (30710, 30710), (30712, 30712), (30714, 30714), (30716, 30716),
    (30718, 30718), (30720, 30720), (30722, 30722), (30724, 30724), (30726, 30726),
    (30728, 30728), (30730, 30730), (30732, 30732), (30734, 30734), (30736, 30736),
    (30738, 30738), (30740, 30740), (30742, 30742), (30744, 30744), (30746, 30746),
    (30748, 30748), (30750, 30750), (30752, 30752), (30754, 30754), (30756, 30756),
    (30758, 30758), (30760, 30760), (30762, 30762), (30764, 30764), (30766, 30766),
    (30768, 30768), (30770, 30770), (30772, 30772), (30774, 30774), (30776, 30776),
    (30778, 30778), (30780, 30780), (30782, 30782), (30784, 30784), (30786, 30786),
    (30788, 30788), (30790, 30790), (30792, 30792), (30794, 30794), (30796, 30796),
    (30798, 30798), (30800, 30800), (30802, 30802), (30804, 30804), (30806, 30806),
    (30808, 30808), (30810, 30810), (30812, 30812), (30814, 30814), (30816, 30816),
    (30818, 30818), (30820, 30820), (30822, 30822), (30824, 30824), (30826, 30826),
    (30828, 30828), (30830, 30830), (30832, 30832), (30834, 30834), (30836, 30836),
    (30838, 30838), (30840, 30840), (30842, 30842), (30844, 30844), (30846, 30846),
    (30848, 30848), (30850, 30850), (30852, 30852), (30854, 30854), (30856, 30856),
    (30858, 30858), (30860, 30860), (30862, 30862), (30864, 30864), (30866, 30866),
    (30868, 30868), (30870, 30870), (30872, 30872), (30874, 30874), (30876, 30876),
    (30878, 30878), (30880, 30880), (30882, 30882), (30884, 30884), (30886, 30886),
    (30888, 30888), (30890, 30890), (30892, 30892), (30894, 30894), (30896, 30896),
    (30898, 30898), (30900, 30900), (30902, 30902), (30904, 30904), (30906, 30906),
    (30908, 30908), (30910, 30910), (30912, 30912), (30914, 30914), (30916, 30916),
    (30918, 30918), (30920, 30920), (30922, 30922), (30924, 30924), (30926, 30926),
    (30928, 30928), (30930, 30930), (30932, 30932), (30934, 30934), (30936, 30936),
    (30938, 30938), (30940, 30940), (30942, 30942), (30944, 30944), (30946, 30946),
    (30948, 30948), (30950, 30950), (30952, 30952), (30954, 30954), (30956, 30956),
    (30958, 30958), (30960, 30960), (30962, 30962), (30964, 30964), (30966, 30966),
    (30968, 30968), (30970, 30970), (30972, 30972), (30974, 30974), (30976, 30976),
    (30978, 30978), (30980, 30980), (30982, 30982), (30984, 30984), (30986, 30986),
    (30988, 30988), (30990, 30990), (30992, 30992), (30994, 30994), (30996, 30996),
    (30998, 30998), (31001, 31002), (31005, 31006), (31009, 31010), (31013, 31014),
    (31017, 31018), (31021, 31022), (31025, 31026), (31029, 31030), (31033, 31034),
    (31037, 31038), (31041, 31042), (31045, 31046), (31049, 31050), (31053, 31054),
    (31057, 31058), (31061, 31062), (31065, 31066), (31069, 31070), (31073, 31074),
    (31077, 31078), (31081, 31082), (31085, 31086), (31089, 31090), (31093, 31094),
    (31097, 31098), (31101, 31102), (31105, 31106), (31109, 31110), (31113, 31114),
    (31117, 31118), (31121, 31122), (31125, 31126), (31131, 31131), (31133, 31133),
    (31135, 31135), (31137, 31137), (31165, 31165), (31167, 31167), (31169, 31169),
    (31171, 31171), (31173, 31173), (31175, 31175), (31177, 31177), (31179, 31179),
    (31181, 31181), (31183, 31183), (31185, 31185), (31187, 31187), (31189, 31189),
    (31191, 31191), (31193, 31193), (31195, 31195), (31197, 31197), (31199, 31199),
    (31201, 31201), (31203, 31203), (31205, 31205), (31207, 31207), (31209, 31209),
    (31211, 31211), (31213, 31213), (31215, 31215), (31217, 31217), (31219, 31219),
    (31221, 31221), (31223, 31223), (31225, 31225), (31227, 31227), (31229, 31229),
    (31231, 31231), (31233, 31233), (31235, 31235), (31237, 31237), (31239, 31239),
    (31241, 31241), (31243, 31243), (31245, 31245), (31247, 31247), (31249, 31249),
    (31251, 31251), (31253, 31253), (31255, 31255), (31257, 31257), (31259, 31259),
    (31261, 31261), (31263, 31263), (31265, 31265), (31267, 31267), (31269, 31269),
    (31271, 31271), (31273, 31273), (31275, 31275), (31277, 31277), (31279, 31279),
    (31281, 31281), (31283, 31283), (31285, 31285), (31287, 31287), (31289, 31289),
    (31291, 31291), (31293, 31293), (31295, 31295), (31297, 31297), (31299, 31299),
    (31301, 31301), (31303, 31303), (31305, 31305), (31307, 31307), (31309, 31309),
    (31311, 31311), (31313, 31313), (31315, 31315), (31317, 31317), (31319, 31319),
    (31321, 31321), (31323, 31323), (31325, 31325), (31327, 31327), (31329, 31329),
    (31331, 31331), (31333, 31333), (31335, 31335), (31337, 31337), (31339, 31339),
    (31341, 31341), (31343, 31343), (31345, 31345), (31347, 31347), (31349, 31349),
    (31351, 31351), (31353, 31353), (31355, 31355), (31357, 31357), (31359, 31359),
    (31361, 31361), (31363, 31363), (31365, 31365), (31367, 31367), (31369, 31369),
    (31371, 31371), (31373, 31373), (31375, 31375), (31377, 31377), (31379, 31379),
    (31381, 31381), (31383, 31383), (31385, 31385), (31387, 31387), (31389, 31389),
    (31391, 31391), (31393, 31393), (31395, 31395), (31397, 31397), (31399, 31399),
    (31401, 31401), (31403, 31403), (31405, 31405), (31407, 31407), (31409, 31409),
    (31411, 31411), (31413, 31413), (31415, 31415), (31417, 31417), (31419, 31419),
    (31421, 31421), (31423, 31423), (31425, 31425), (31427, 31427), (31429, 31429),
    (31431, 31431), (31433, 31433), (31435, 31435), (31437, 31437), (31439, 31439),
    (31441, 31441), (31443, 31443), (31445, 31445), (31447, 31447), (31449, 31449),
    (31451, 31451), (31453, 31453), (31455, 31455), (31457, 31457), (31459, 31459),
    (31461, 31461), (31463, 31463), (31465, 31465), (31467, 31467), (31469, 31469),
    (31471, 31471), (31473, 31473), (31475, 31475), (31477, 31477), (31479, 31479),
    (31481, 31481), (31483, 31483), (31485, 31485), (31487, 31487), (31489, 31489),
    (31491, 31491), (31493, 31493), (31495, 31495), (31497, 31497), (31499, 31499),
    (31501, 31501), (31503, 31503), (31505, 31505), (31507, 31507), (31509, 31509),
    (31511, 31511), (31513, 31513), (31515, 31515), (31517, 31517), (31519, 31519),
    (31521, 31521), (31523, 31523), (31525, 31525), (31527, 31527), (31529, 31529),
    (31531, 31531), (31533, 31533), (31535, 31535), (31537, 31537), (31539, 31539),
    (31541, 31541), (31543, 31543), (31545, 31545), (31547, 31547), (31549, 31549),
    (31551, 31551), (31553, 31553), (31555, 31555), (31557, 31557), (31559, 31559),
    (31561, 31561), (31563, 31563), (31565, 31565), (31567, 31567), (31569, 31569),
    (31571, 31571), (31573, 31573), (31575, 31575), (31577, 31577), (31579, 31579),
    (31581, 31581), (31583, 31583), (31585, 31585), (31587, 31587), (31589, 31589),
    (31591, 31591), (31593, 31593), (31595, 31595), (31597, 31597), (31599, 31599),
    (31601, 31601), (31603, 31603), (31605, 31605), (31607, 31607), (31609, 31609),
    (31611, 31611), (31613, 31613), (31615, 31615), (31617, 31617), (31619, 31619),
    (31621, 31621), (31623, 31623), (31625, 31625), (31627, 31627), (31629, 31629),
    (31631, 31631), (31633, 31633), (31635, 31635), (31637, 31637), (31639, 31639),
    (31641, 31641), (31643, 31643), (31645, 31645), (31647, 31647), (31649, 31649),
    (31651, 31651), (31653, 31653), (31655, 31655), (31657, 31657), (31659, 31659),
    (31661, 31661), (31663, 31663), (31665, 31665), (31667, 31667), (31669, 31669),
    (31671, 31671), (31673, 31673), (31675, 31675), (31677, 31677), (31679, 31679),
    (31681, 31681), (31683, 31683), (31685, 31685), (31687, 31687), (31689, 31689),
    (31691, 31691), (31693, 31693), (31695, 31695), (31697, 31697), (31699, 31699),
    (31701, 31701), (31703, 31703), (31705, 31705), (31707, 31707), (31709, 31709),
    (31711, 31711), (31713, 31713), (31715, 31715), (31717, 31717), (31719, 31719),
    (31721, 31721), (31723, 31723), (31725, 31725), (31727, 31727), (31729, 31729),
    (31731, 31731), (31733, 31733), (31735, 31735), (31737, 31737), (31739, 31739),
    (31741, 31741), (31743, 31743), (31745, 31745), (31747, 31747), (31749, 31749),
    (31751, 31751), (31753, 31753), (31755, 31755), (31757, 31757), (31759, 31759),
    (31761, 31761), (31763, 31763), (31765, 31765), (31767, 31767), (31769, 31769),
    (31771, 31771), (31773, 31773), (31775, 31775), (31777, 31777), (31779, 31779),
    (31781, 31781), (31783, 31783), (31785, 31785), (31787, 31787), (31789, 31789),
    (31791, 31791), (31793, 31793), (31795, 31795), (31797, 31797), (31799, 31799),
    (31801, 31801), (31803, 31803), (31805, 31805), (31807, 31807), (31809, 31809),
    (31811, 31811), (31813, 31813), (31815, 31815), (31817, 31817), (31819, 31819),
    (31821, 31821), (31823, 31823), (31825, 31825), (31827, 31827), (31829, 31829),
    (31831, 31831), (31833, 31833), (31835, 31835), (31837, 31837), (31839, 31839),
    (31841, 31841), (31843, 31843), (31845, 31845), (31847, 31847), (31849, 31849),
    (31851, 31851), (32365, 32365), (32367, 32367), (32369, 32369), (32371, 32371),
    (32373, 32373), (32375, 32375), (32377, 32377), (32379, 32379), (32381, 32381),
    (32383, 32383), (32385, 32385), (32387, 32387), (32389, 32389), (32391, 32391),
    (32393, 32393), (32395, 32395), (32397, 32397), (32399, 32399), (32401, 32401),
    (32403, 32403), (32405, 32405), (32407, 32407), (32409, 32409), (32411, 32411),
    (32413, 32413), (32415, 32415), (32417, 32417), (32419, 32419), (32421, 32421),
    (32423, 32423), (32425, 32425), (32427, 32427), (32429, 32429), (32431, 32431),
    (32433, 32433), (32435, 32435), (32437, 32437), (32439, 32439), (32441, 32441),
    (32443, 32443), (32445, 32445), (32447, 32447), (32449, 32449), (32451, 32451),
    (32453, 32453), (32455, 32455), (32457, 32457), (32459, 32459), (32461, 32461),
    (32463, 32463), (32465, 32465), (32467, 32467), (32469, 32469), (32471, 32471),
    (32473, 32473), (32475, 32475), (32477, 32477), (32479, 32479), (32481, 32481),
    (32483, 32483), (32485, 32485), (32487, 32487), (32489, 32489), (32491, 32491),
    (32493, 32493), (32495, 32495), (32497, 32497), (32499, 32499), (32501, 32501),
    (32503, 32503), (32505, 32505), (32507, 32507), (32509, 32509), (32511, 32511),
    (32513, 32513), (32515, 32515), (32517, 32517), (32519, 32519), (32521, 32521),
    (32523, 32523), (32525, 32525), (32527, 32527), (32529, 32529), (32531, 32531),
    (32533, 32533), (32535, 32535), (32537, 32537), (32539, 32539), (32541, 32541),
    (32543, 32543), (32545, 32545), (32547, 32547), (32549, 32549), (32551, 32551),
    (32553, 32553), (32555, 32555), (32557, 32557), (32559, 32559), (32561, 32561),
    (32563, 32563), (32565, 32565), (32567, 32567), (32569, 32569), (32571, 32571),
    (32573, 32573), (32575, 32575), (32577, 32577), (32579, 32579), (32581, 32581),
    (32583, 32583), (32585, 32585), (32587, 32587), (32589, 32589), (32591, 32591),
    (32593, 32593), (32595, 32595), (32597, 32597), (32599, 32599), (32601, 32601),
    (32603, 32603), (32605, 32605), (32607, 32607), (32609, 32609), (32611, 32611),
    (32613, 32613), (32615, 32615), (32617, 32617), (32619, 32619), (32621, 32621),
    (32623, 32623), (32625, 32625), (32627, 32627), (32629, 32629), (32631, 32631),
    (32633, 32633), (32635, 32635), (32637, 32637), (32639, 32639), (32641, 32641),
    (32643, 32643), (32645, 32645), (32647, 32647), (32649, 32649), (32651, 32651),
    (32653, 32653), (32655, 32655), (32657, 32657), (32659, 32659), (32661, 32661),
    (32663, 32663), (32665, 32665), (32667, 32667), (32669, 32669), (32671, 32671),
    (32673, 32673), (32675, 32675), (32677, 32677), (32679, 32679), (32681, 32681),
    (32683, 32683), (32685, 32685), (32687, 32687), (32689, 32689), (32691, 32691),
    (32693, 32693), (32695, 32695), (32697, 32697), (32699, 32699), (32701, 32701),
    (32703, 32703), (32705, 32705), (32707, 32707), (32709, 32709), (32711, 32711),
    (32713, 32713), (32715, 32715), (32717, 32717), (32719, 32719), (32721, 32721),
    (32723, 32723), (32725, 32725), (32727, 32727), (32729, 32729), (32731, 32731),
    (32733, 32733), (32735, 32735), (32737, 32737), (32739, 32739), (32741, 32741),
    (32743, 32743), (32745, 32745), (32747, 32747), (32749, 32749), (32751, 32751),
    (32753, 32753), (32755, 32755), (32757, 32757), (32759, 32759), (32761, 32761),
    (32763, 32763), (32765, 32765), (32767, 32767), (32769, 32769), (32771, 32771),
    (32773, 32773), (32775, 32775), (32777, 32777), (32779, 32779), (32781, 32781),
    (32783, 32783), (32785, 32785), (32787, 32787), (32789, 32789), (32791, 32791),
    (32793, 32793), (32795, 32795), (32797, 32797), (32799, 32799), (32801, 32801),
    (32803, 32803), (32805, 32805), (32807, 32807), (32809, 32809), (32811, 32811),
    (32813, 32813), (32815, 32815), (32817, 32817), (32819, 32819), (32821, 32821),
    (32823, 32823), (32825, 32825), (32827, 32827), (32829, 32829), (32831, 32831),
    (32833, 32833), (32835, 32835), (32837, 32837), (32839, 32839), (32841, 32841),
    (32843, 32843), (32845, 32845), (32847, 32847), (32849, 32849), (32851, 32851),
    (32853, 32853), (32855, 32855), (32857, 32857), (32859, 32859), (32861, 32861),
    (32863, 32863), (32865, 32865), (32867, 32867), (32869, 32869), (32871, 32871),
    (32873, 32873), (32875, 32875), (32877, 32877), (32879, 32879), (32881, 32881),
    (32883, 32883), (32885, 32885), (32887, 32887), (32889, 32889), (32891, 32891),
    (32925, 32925), (32927, 32927), (32929, 32929), (32931, 32931), (32933, 32933),
    (32935, 32935), (32937, 32937), (32939, 32939), (32941, 32941), (32943, 32943),
    (32945, 32945), (32947, 32947), (32949, 32949), (32951, 32951), (32953, 32953),
    (32955, 32955), (32957, 32957), (32959, 32959), (32961, 32961), (32963, 32963),
    (32965, 32965), (32967, 32967), (32969, 32969), (32971, 32971), (32973, 32973),
    (32975, 32975), (32977, 32977), (32979, 32979), (32981, 32981), (32983, 32983),
    (32985, 32985), (32987, 32987), (32989, 32989), (32991, 32991), (32993, 32993),
    (32995, 32995), (32997, 32997), (32999, 32999), (33001, 33001), (33003, 33003),
    (33005, 33005), (33007, 33007), (33009, 33009), (33011, 33011), (33013, 33013),
    (33015, 33015), (33017, 33017), (33019, 33019), (33021, 33021), (33023, 33023),
    (33025, 33025), (33027, 33027), (33029, 33029), (33031, 33031), (33033, 33033),
    (33035, 33035), (33037, 33037), (33039, 33039), (33041, 33041), (33043, 33043),
    (33045, 33045), (33047, 33047), (33049, 33049), (33051, 33051), (33053, 33053),
    (33055, 33055), (33057, 33057), (33059, 33059), (33061, 33061), (33063, 33063),
    (33065, 33065), (33067, 33067), (33069, 33069), (33071, 33071), (33073, 33073),
    (33075, 33075), (33077, 33077), (33079, 33079), (33081, 33081), (33083, 33083),
    (33085, 33085), (33087, 33087), (33089, 33089), (33091, 33091), (33093, 33093),
    (33095, 33095), (33097, 33097), (33099, 33099), (33101, 33101), (33103, 33103),
    (33105, 33105), (33107, 33107), (33109, 33109), (33111, 33111), (33113, 33113),
    (33115, 33115), (33117, 33117), (33119, 33119), (33121, 33121), (33123, 33123),
    (33125, 33125), (33127, 33127), (33129, 33129), (33131, 33131), (33133, 33133),
    (33135, 33135), (33137, 33137), (33139, 33139), (33141, 33141), (33143, 33143),
    (33145, 33145), (33147, 33147), (33149, 33149), (33151, 33151), (33153, 33153),
    (33155, 33155), (33157, 33157), (33159, 33159), (33161, 33161), (33163, 33163),
    (33165, 33165), (33167, 33167), (33169, 33169), (33171, 33171), (33173, 33173),
    (33175, 33175), (33177, 33177), (33179, 33179), (33181, 33181), (33183, 33183),
    (33185, 33185), (33187, 33187), (33189, 33189), (33191, 33191), (33193, 33193),
    (33195, 33195), (33197, 33197), (33199, 33199), (33201, 33201), (33203, 33203),
    (33205, 33205), (33207, 33207), (33209, 33209), (33211, 33211), (33213, 33213),
    (33215, 33215), (33217, 33217), (33219, 33219), (33221, 33221), (33223, 33223),
    (33225, 33225), (33227, 33227), (33229, 33229), (33231, 33231), (33233, 33233),
    (33235, 33235), (33237, 33237), (33239, 33239), (33241, 33241), (33243, 33243),
    (33245, 33245), (33247, 33247), (33249, 33249), (33251, 33251), (33253, 33253),
    (33255, 33255), (33257, 33257), (33259, 33259), (33261, 33261), (33263, 33263),
    (33265, 33265), (33267, 33267), (33269, 33269), (33271, 33271), (33273, 33273),
    (33275, 33275), (33277, 33277), (33279, 33279), (33281, 33281), (33283, 33283),
    (33285, 33285), (33287, 33287), (33289, 33289), (33291, 33291), (33293, 33293),
    (33295, 33295), (33297, 33297), (33299, 33299), (33301, 33301), (33303, 33303),
    (33305, 33305), (33307, 33307), (33309, 33309), (33311, 33311), (33313, 33313),
    (33315, 33315), (33317, 33317), (33319, 33319), (33321, 33321), (33323, 33323),
    (33325, 33325), (33327, 33327), (33329, 33329), (33331, 33331), (33333, 33333),
    (33335, 33335), (33337, 33337), (33339, 33339), (33341, 33341), (33343, 33343),
    (33345, 33345), (33347, 33347), (33349, 33349), (33351, 33351), (33353, 33353),
    (33355, 33355), (33357, 33357), (33359, 33359), (33361, 33361), (33363, 33363),
    (33365, 33365), (33367, 33367), (33369, 33369), (33371, 33371), (33373, 33373),
    (33375, 33375), (33377, 33377), (33379, 33379), (33381, 33381), (33383, 33383),
    (33385, 33385), (33387, 33387), (33389, 33389), (33391, 33391), (33393, 33393),
    (33395, 33395), (33397, 33397), (33399, 33399), (33401, 33401), (33403, 33403),
    (33405, 33405), (33407, 33407), (33409, 33409), (33411, 33411), (33413, 33413),
    (33415, 33415), (33417, 33417), (33419, 33419), (33421, 33421), (33423, 33423),
    (33425, 33425), (33427, 33427), (33429, 33429), (33431, 33431), (33433, 33433),
    (33435, 33435), (33437, 33437), (33439, 33439), (33441, 33441), (33443, 33443),
    (33445, 33445), (33447, 33447), (33449, 33449), (33451, 33451), (33453, 33453),
    (33455, 33455), (33457, 33457), (33459, 33459), (33461, 33461), (33463, 33463),
    (33465, 33465), (33467, 33467), (33469, 33469), (33471, 33471), (33473, 33473),
    (33475, 33475), (33477, 33477), (33479, 33479), (33481, 33481), (33483, 33483),
    (33485, 33485), (33487, 33487), (33489, 33489), (33491, 33491), (33493, 33493),
    (33495, 33495), (33497, 33497), (33499, 33499), (33501, 33501), (33503, 33503),
    (33505, 33505), (33507, 33507), (33509, 33509), (33511, 33511), (33513, 33513),
    (33515, 33515), (33517, 33517), (33519, 33519), (33521, 33521), (33523, 33523),
    (33525, 33525), (33527, 33527), (33529, 33529), (33531, 33531), (33533, 33533),
    (33535, 33535), (33537, 33537), (33539, 33539), (33541, 33541), (33543, 33543),
    (33545, 33545), (33547, 33547), (33549, 33549), (33551, 33551), (33553, 33553),
    (33555, 33555), (33557, 33557), (33559, 33559), (33561, 33561), (33563, 33563),
    (33566, 33566), (33568, 33568), (33570, 33570), (33572, 33572), (33574, 33574),
    (33576, 33576), (33578, 33578), (33580, 33580), (33582, 33582), (33584, 33584),
    (33586, 33586), (33588, 33588), (33590, 33590), (33592, 33592), (33594, 33594),
    (33596, 33596), (33598, 33598), (33600, 33600), (33602, 33602), (33604, 33604),
    (33713, 33713), (33715, 33715), (33717, 33717), (33719, 33719), (33721, 33721),
    (33723, 33723), (33725, 33725), (33727, 33727), (33729, 33729), (33731, 33731),
    (33733, 33733), (33735, 33735), (33737, 33737), (33739, 33739), (33741, 33741),
    (33743, 33743), (33745, 33745), (33747, 33747), (33749, 33749), (33751, 33751),
    (33753, 33753), (33755, 33755), (33757, 33757), (33759, 33759), (33761, 33761),
    (33763, 33763), (33765, 33765), (33767, 33767), (33769, 33769), (33777, 33777),
    (33779, 33779), (33781, 33781), (33783, 33783), (33785, 33785), (33787, 33787),
    (33789, 33789), (33791, 33791), (33793, 33793), (33795, 33795), (33797, 33797),
    (33799, 33799), (33801, 33801), (33803, 33803), (33805, 33805), (33807, 33807),
    (33809, 33809), (33811, 33811), (33813, 33813), (33815, 33815), (33817, 33817),
    (33819, 33819), (33821, 33821), (33823, 33823), (33825, 33825), (33827, 33827),
    (33829, 33829), (33831, 33831), (33833, 33833), (33835, 33835), (33837, 33837),
    (33839, 33839), (33841, 33841), (33843, 33843), (33845, 33845), (33847, 33847),
    (33849, 33849), (33851, 33851), (33853, 33853), (33855, 33855), (33857, 33857),
    (33859, 33859), (33861, 33861), (33863, 33865), (33869, 33871), (33875, 33877),
    (33881, 33883), (33887, 33889), (33893, 33895), (33899, 33901), (33905, 33907),
    (33911, 33913), (33917, 33919), (33923, 33925), (33929, 33931), (33935, 33937),
    (33941, 33943), (33947, 33949), (33953, 33955), (33959, 33961), (33965, 33967),
    (33971, 33973), (33977, 33979), (33983, 33985), (33989, 33991), (33995, 33997),
    (34001, 34003), (34007, 34009), (34013, 34015), (34019, 34021), (34025, 34027),
    (34031, 34033), (34037, 34039), (34043, 34045), (34049, 34051), (34055, 34057),
    (34061, 34063), (34067, 34069), (34073, 34075), (34079, 34081), (34085, 34087),
    (34091, 34093), (34097, 34099), (34103, 34105), (34109, 34111), (34115, 34117),
    (34121, 34123), (34127, 34129), (34133, 34135), (34139, 34141), (34145, 34147),
    (34151, 34153), (34157, 34159), (34163, 34165), (34169, 34171), (34175, 34177),
    (34181, 34183), (34188, 34188), (34190, 34190), (34192, 34192), (34194, 34194),
    (34196, 34196), (34198, 34198), (34200, 34200), (34202, 34202), (34204, 34204),
    (34206, 34206), (34208, 34208), (34210, 34210), (34212, 34212), (34214, 34214),
    (34216, 34216), (34218, 34218), (34220, 34220), (34222, 34222), (34224, 34224),
    (34226, 34226), (34228, 34228), (34230, 34230), (34232, 34232), (34234, 34234),
    (34236, 34236), (34238, 34238), (34240, 34240), (34242, 34242), (34244, 34244),
    (34246, 34246), (34248, 34248), (34250, 34250), (34252, 34252), (34254, 34254),
    (34256, 34256), (34258, 34258), (34260, 34260), (34262, 34262), (34264, 34264),
    (34266, 34266), (34268, 34268), (34270, 34270), (34272, 34272), (34274, 34276),
    (34280, 34282), (34286, 34288), (34292, 34294), (34298, 34300), (34304, 34306),
    (34310, 34312), (34316, 34318), (34322, 34324), (34328, 34330), (34334, 34336),
    (34340, 34342), (34346, 34348), (34352, 34354), (34358, 34360), (34364, 34366),
    (34370, 34372), (34376, 34378), (34382, 34384), (34388, 34390), (34394, 34396),
    (34400, 34402), (34406, 34408), (34412, 34414), (34418, 34420), (34424, 34426),
    (34430, 34432), (34436, 34438), (34442, 34444), (34448, 34450), (34454, 34456),
    (34460, 34462), (34466, 34468), (34472, 34474), (34478, 34480), (34484, 34486),
    (34490, 34492), (34496, 34498), (34502, 34504), (34508, 34510), (34514, 34516),
    (34520, 34522), (34526, 34528), (34532, 34534), (34538, 34540), (34544, 34546),
    (34550, 34552), (34556, 34558), (34562, 34564), (34568, 34570), (34574, 34576),
    (34580, 34582), (34586, 34588), (34592, 34594), (34599, 34599), (34601, 34601),
    (34603, 34603), (34605, 34605), (34607, 34607), (34609, 34609), (34611, 34611),
    (34613, 34613), (34615, 34615), (34617, 34617), (34619, 34619), (34621, 34621),
    (34623, 34623), (34625, 34625), (34627, 34627), (34629, 34629), (34631, 34631),
    (34633, 34633), (34635, 34635), (34637, 34637), (34639, 34639), (34641, 34641),
    (34643, 34643), (34645, 34645), (34647, 34647), (34649, 34649), (34651, 34651),
    (34653, 34653), (34655, 34655), (34657, 34657), (34659, 34659), (34661, 34661),
    (34663, 34663), (34665, 34665), (34667, 34667), (34669, 34669), (34671, 34671),
    (34673, 34673), (34675, 34675), (34677, 34677), (34679, 34679), (34681, 34681),
    (34683, 34683), (34685, 34687), (34691, 34693), (34697, 34699), (34703, 34705),
    (34709, 34711), (34715, 34717), (34721, 34723), (34727, 34729), (34733, 34735),
    (34739, 34741), (34745, 34747), (34751, 34753), (34757, 34759), (34763, 34765),
    (34769, 34771), (34775, 34777), (34781, 34783), (34787, 34789), (34793, 34795),
    (34799, 34801), (34805, 34807), (34811, 34813), (34817, 34819), (34823, 34825),
    (34829, 34831), (34835, 34837), (34841, 34843), (34847, 34849), (34853, 34855),
    (34859, 34861), (34865, 34867), (34871, 34873), (34877, 34879), (34883, 34885),
    (34889, 34891), (34895, 34897), (34901, 34903), (34907, 34909), (34913, 34915),
    (34919, 34921), (34925, 34927), (34931, 34933), (34937, 34939), (34943, 34945),
    (34949, 34951), (34955, 34957), (34961, 34963), (34967, 34969), (34973, 34975),
    (34979, 34981), (34985, 34987), (34991, 34993), (34997, 34999), (35003, 35005),
    (35010, 35010), (35012, 35012), (35014, 35014), (35016, 35016), (35018, 35018),
    (35020, 35020), (35022, 35022), (35024, 35024), (35026, 35026), (35028, 35028),
    (35030, 35030), (35032, 35032), (35034, 35034), (35036, 35036), (35038, 35038),
    (35040, 35040), (35042, 35042), (35044, 35044), (35046, 35046), (35048, 35048),
    (35050, 35050), (35052, 35052), (35054, 35054), (35056, 35056), (35058, 35058),
    (35060, 35060), (35062, 35062), (35064, 35064), (35066, 35066), (35068, 35068),
    (35070, 35070), (35072, 35072), (35074, 35074), (35076, 35076), (35078, 35078),
    (35080, 35080), (35082, 35082), (35084, 35084), (35086, 35086), (35088, 35088),
    (35090, 35090), (35092, 35092), (35094, 35094), (35096, 35098), (35102, 35104),
    (35108, 35110), (35114, 35116), (35120, 35122), (35126, 35128), (35132, 35134),
    (35138, 35140), (35144, 35146), (35150, 35152), (35156, 35158), (35162, 35164),
    (35168, 35170), (35174, 35176), (35180, 35182), (35186, 35188), (35192, 35194),
    (35198, 35200), (35204, 35206), (35210, 35212), (35216, 35218), (35222, 35224),
    (35228, 35230), (35234, 35236), (35240, 35242), (35246, 35248), (35252, 35254),
    (35258, 35260), (35264, 35266), (35270, 35272), (35276, 35278), (35282, 35284),
    (35288, 35290), (35294, 35296), (35300, 35302), (35306, 35308), (35312, 35314),
    (35318, 35320), (35324, 35326), (35330, 35332), (35336, 35338), (35342, 35344),
    (35348, 35350), (35354, 35356), (35360, 35362), (35366, 35368), (35372, 35374),
    (35378, 35380), (35384, 35386), (35390, 35392), (35396, 35398), (35402, 35404),
    (35408, 35410), (35414, 35416), (35443, 35443), (35445, 35445), (35447, 35447),
    (35449, 35449), (35451, 35451), (35453, 35453), (35455, 35455), (35457, 35457),
    (35551, 35551),
];

/// Return whether a Sunrise `26.3` (`777`) block state carries a non-empty vanilla fluid
/// (`water`, `lava`, `kelp`, `kelp_plant`, `seagrass`, `tall_seagrass`, `bubble_column`,
/// or `waterlogged=true`).
#[allow(dead_code)]
#[inline]
pub fn is_fluid_bearing_block_state_777(state_id: u32) -> bool {
    in_sorted_ranges(FLUID_BEARING_RANGES_777, state_id)
}

// ---------------------------------------------------------------------------
// Runtime `registries.json` drift guard & dynamic `777` override (#43)
// ---------------------------------------------------------------------------

struct RuntimeRegistries777 {
    by_registry: HashMap<String, HashMap<String, i32>>,
    static_777_to_runtime: HashMap<String, HashMap<i32, i32>>,
    item_777_to_767: HashMap<i32, Option<i32>>,
    mob_effect_777_to_767: HashMap<i32, Option<i32>>,
}

static HAS_RUNTIME_REGISTRIES: AtomicBool = AtomicBool::new(false);
static RUNTIME_REGISTRIES: RwLock<Option<Arc<RuntimeRegistries777>>> = RwLock::new(None);
static ACTIVE_SESSIONS: AtomicUsize = AtomicUsize::new(0);

#[cfg(test)]
thread_local! {
    static TEST_RUNTIME_REGISTRIES: std::cell::RefCell<Option<Arc<RuntimeRegistries777>>> =
        const { std::cell::RefCell::new(None) };
    static TEST_ACTIVE_SESSIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// RAII guard tracking an active bridged session so runtime registry replacement
/// cannot swap global ID mappings underneath live connections.
pub(crate) struct ActiveSessionGuard;

pub(crate) fn enter_active_session() -> ActiveSessionGuard {
    // Synchronize with any in-flight `RUNTIME_REGISTRIES.write()` check before incrementing.
    let _guard = RUNTIME_REGISTRIES.read();
    ACTIVE_SESSIONS.fetch_add(1, Ordering::AcqRel);
    drop(_guard);
    ActiveSessionGuard
}

impl Drop for ActiveSessionGuard {
    fn drop(&mut self) {
        ACTIVE_SESSIONS.fetch_sub(1, Ordering::AcqRel);
    }
}

#[cfg(test)]
pub(crate) struct RuntimeRegistriesTestGuard;

#[cfg(test)]
impl RuntimeRegistriesTestGuard {
    pub(crate) fn new() -> Self {
        TEST_RUNTIME_REGISTRIES.with(|cell| {
            *cell.borrow_mut() = None;
        });
        Self
    }
}

#[cfg(test)]
impl Drop for RuntimeRegistriesTestGuard {
    fn drop(&mut self) {
        TEST_RUNTIME_REGISTRIES.with(|cell| {
            *cell.borrow_mut() = None;
        });
    }
}

#[cfg(test)]
pub(crate) struct TestActiveSessionGuard;

#[cfg(test)]
impl TestActiveSessionGuard {
    pub(crate) fn new() -> Self {
        TEST_ACTIVE_SESSIONS.with(|c| c.set(c.get() + 1));
        Self
    }
}

#[cfg(test)]
impl Drop for TestActiveSessionGuard {
    fn drop(&mut self) {
        TEST_ACTIVE_SESSIONS.with(|c| c.set(c.get().saturating_sub(1)));
    }
}

#[inline]
fn with_runtime_registries<R>(f: impl FnOnce(&RuntimeRegistries777) -> R) -> Option<R> {
    #[cfg(test)]
    {
        let local = TEST_RUNTIME_REGISTRIES.with(|cell| cell.borrow().clone());
        if let Some(rt) = local {
            return Some(f(&rt));
        }
    }
    if !HAS_RUNTIME_REGISTRIES.load(Ordering::Acquire) {
        return None;
    }
    let guard = RUNTIME_REGISTRIES.read().ok()?;
    guard.as_deref().map(f)
}

#[inline]
fn runtime_name_to_777(registry: &str, path: &str) -> Option<i32> {
    with_runtime_registries(|rt| rt.by_registry.get(registry)?.get(path).copied()).flatten()
}

#[inline]
pub(crate) fn runtime_remap_static_777(registry: &str, static_777: i32) -> i32 {
    with_runtime_registries(|rt| {
        rt.static_777_to_runtime
            .get(registry)
            .and_then(|m| m.get(&static_777))
            .copied()
    })
    .flatten()
    .unwrap_or(static_777)
}

#[inline]
fn runtime_item_777_to_767(item_id_777: i32) -> Option<Option<i32>> {
    with_runtime_registries(|rt| rt.item_777_to_767.get(&item_id_777).copied()).flatten()
}

#[inline]
fn runtime_mob_effect_777_to_767(effect_id_777: i32) -> Option<Option<i32>> {
    with_runtime_registries(|rt| rt.mob_effect_777_to_767.get(&effect_id_777).copied()).flatten()
}

fn normalize_runtime_entry_path<'a>(registry: &str, raw_name: &'a str) -> Option<&'a str> {
    let path = strip_minecraft_prefix(raw_name)?;
    Some(match (registry, path) {
        ("block" | "item", "chain") => "iron_chain",
        ("entity_type", "boat") => "oak_boat",
        ("entity_type", "chest_boat") => "oak_chest_boat",
        ("entity_type", "potion") => "splash_potion",
        ("attribute", p) => p
            .strip_prefix("generic.")
            .or_else(|| p.strip_prefix("player."))
            .or_else(|| p.strip_prefix("zombie."))
            .unwrap_or(p),
        ("command_argument_type", "color") => "team_color",
        (_, p) => p,
    })
}

fn static_id_777_for_drift_check(registry: &str, path: &str) -> Option<i32> {
    match registry {
        "block" => {
            let idx = BLOCK_NAME_TO_777.binary_search_by_key(&path, |&(k, _)| k).ok()?;
            Some(BLOCK_NAME_TO_777[idx].1 as i32)
        }
        "item" => {
            let idx = ITEM_NAME_TO_777.binary_search_by_key(&path, |&(k, _)| k).ok()?;
            Some(ITEM_NAME_TO_777[idx].1)
        }
        "entity_type" => {
            let idx = ENTITY_NAME_TO_777.binary_search_by_key(&path, |&(k, _)| k).ok()?;
            Some(ENTITY_NAME_TO_777[idx].1)
        }
        "fluid" => lookup_name_i32(FLUID_NAME_TO_777, path),
        "menu" => lookup_name_i32(MENU_NAME_TO_777, path),
        "mob_effect" => lookup_name_i32(MOB_EFFECT_NAME_TO_777, path),
        "attribute" => lookup_name_i32(ATTRIBUTE_NAME_TO_777, path),
        "potion" => lookup_name_i32(POTION_NAME_TO_777, path),
        "block_entity_type" => lookup_name_i32(BLOCK_ENTITY_TYPE_NAME_TO_777, path),
        "particle_type" => lookup_name_i32(PARTICLE_NAME_TO_777, path),
        "sound_event" => lookup_name_i32(SOUND_NAME_TO_777, path),
        "command_argument_type" => {
            let id_767 = VANILLA_COMMAND_ARGS_767
                .iter()
                .position(|&entry| {
                    let Some(entry_key) = normalize_command_arg_key(entry) else {
                        return false;
                    };
                    entry_key == path || (path == "team_color" && entry_key == "color")
                })
                .map(|i| i as i32)?;
            if id_767 == 16 {
                Some(16)
            } else {
                lookup_run_i32(COMMAND_ARG_RUNS_767_TO_777, id_767)
            }
        }
        "villager_type" => VILLAGER_TYPES_ALPHA
            .iter()
            .position(|&entry| entry == path)
            .map(|i| i as i32),
        "villager_profession" => VILLAGER_PROFESSIONS_ORDER
            .iter()
            .position(|&entry| entry == path)
            .map(|i| i as i32),
        _ => None,
    }
}

/// Parse a Sunrise prepared `registries.json`, compare against static `777` tables, log any
/// detected ID drift, and install runtime overrides.
pub(crate) fn load_sunrise_registries_json_str(json: &str) -> Result<RegistrySyncReport, String> {
    let parsed = parse_registries_json(json)?;
    let mut report = RegistrySyncReport {
        registries_checked: 0,
        drifted_entries: 0,
        drift_samples: Vec::new(),
    };

    const CHECKED: &[&str] = &[
        "block",
        "item",
        "entity_type",
        "fluid",
        "menu",
        "mob_effect",
        "attribute",
        "potion",
        "block_entity_type",
        "particle_type",
        "sound_event",
        "command_argument_type",
        "villager_type",
        "villager_profession",
    ];

    let mut static_777_to_runtime: HashMap<String, HashMap<i32, i32>> = HashMap::new();
    for &reg_name in CHECKED {
        let Some(entries) = parsed.get(reg_name) else {
            continue;
        };
        report.registries_checked += 1;
        let reg_overrides = static_777_to_runtime
            .entry(reg_name.to_owned())
            .or_default();
        for (path, &runtime_id) in entries {
            if let Some(static_id) = static_id_777_for_drift_check(reg_name, path) {
                reg_overrides.insert(static_id, runtime_id);
                if static_id != runtime_id {
                    report.drifted_entries += 1;
                    if report.drift_samples.len() < 32 {
                        let sample = if path.contains(':') {
                            format!(
                                "minecraft:{reg_name}/{path}: static={static_id} runtime={runtime_id}"
                            )
                        } else {
                            format!(
                                "minecraft:{reg_name}/minecraft:{path}: static={static_id} runtime={runtime_id}"
                            )
                        };
                        report.drift_samples.push(sample);
                    }
                }
            }
        }
    }

    if report.drifted_entries > 0 {
        eprintln!(
            "[nf-bridge] detected {} drifted registry ID(s) in runtime registries.json across {} registries; applying runtime overrides (samples: {})",
            report.drifted_entries,
            report.registries_checked,
            report.drift_samples.join(", ")
        );
    }

    let mut item_777_to_767: HashMap<i32, Option<i32>> = HashMap::new();
    if let Some(items) = parsed.get("item") {
        // Every runtime ID present in the snapshot is authoritative and defaults to unmapped
        // so a 26.3-only item occupying a formerly-vanilla wire ID never falls through to static.
        for &id_777 in items.values() {
            item_777_to_767.insert(id_777, None);
        }
        // Any static wire ID vacated by a drifted vanilla item must also not fall through.
        for (path, &runtime_id) in items {
            if let Some(static_id) = static_id_777_for_drift_check("item", path) {
                if static_id != runtime_id {
                    item_777_to_767.entry(static_id).or_insert(None);
                }
            }
        }
        for (id_767, &full_name) in ITEM_NAMES_767.iter().enumerate() {
            if let Some(path) = normalize_runtime_entry_path("item", full_name) {
                if let Some(&id_777) = items.get(path) {
                    item_777_to_767.insert(id_777, Some(id_767 as i32));
                }
            }
        }
    }

    let mut mob_effect_777_to_767: HashMap<i32, Option<i32>> = HashMap::new();
    if let Some(effects) = parsed.get("mob_effect") {
        for &runtime_777 in effects.values() {
            mob_effect_777_to_767.insert(runtime_777, None);
        }
        for (path, &runtime_id) in effects {
            if let Some(static_id) = static_id_777_for_drift_check("mob_effect", path) {
                if static_id != runtime_id {
                    mob_effect_777_to_767.entry(static_id).or_insert(None);
                }
            }
        }
        for &(name, static_777) in MOB_EFFECT_NAME_TO_777 {
            if let Some(static_767) = lookup_run_i32(MOB_EFFECT_RUNS_777_TO_767, static_777) {
                if let Some(&runtime_777) = effects.get(name) {
                    mob_effect_777_to_767.insert(runtime_777, Some(static_767));
                }
            }
        }
    }

    let snapshot = Arc::new(RuntimeRegistries777 {
        by_registry: parsed,
        static_777_to_runtime,
        item_777_to_767,
        mob_effect_777_to_767,
    });

    #[cfg(test)]
    {
        if TEST_ACTIVE_SESSIONS.with(|c| c.get()) > 0 {
            return Err(
                "cannot replace Sunrise runtime registries while bridged session(s) are active; load registries before connecting"
                    .to_owned(),
            );
        }
        TEST_RUNTIME_REGISTRIES.with(|cell| {
            *cell.borrow_mut() = Some(snapshot);
        });
    }
    #[cfg(not(test))]
    {
        let mut guard = RUNTIME_REGISTRIES
            .write()
            .map_err(|_| "runtime registries lock poisoned".to_owned())?;
        if ACTIVE_SESSIONS.load(Ordering::Acquire) > 0 {
            return Err(
                "cannot replace Sunrise runtime registries while bridged session(s) are active; load registries before connecting"
                    .to_owned(),
            );
        }
        *guard = Some(snapshot);
        HAS_RUNTIME_REGISTRIES.store(true, Ordering::Release);
    }
    Ok(report)
}

/// Minimal zero-dependency parser for Mojang/Sunrise `registries.json`:
/// `{ "<registry>": { "entries": { "<entry>": { "protocol_id": <i32> } } } }`.
fn parse_registries_json(input: &str) -> Result<HashMap<String, HashMap<String, i32>>, String> {
    let mut p = JsonScanner::new(input);
    let mut out = HashMap::new();
    p.skip_ws();
    p.expect_byte(b'{')?;
    p.skip_ws();
    if p.consume_byte(b'}') {
        return Ok(out);
    }
    loop {
        p.skip_ws();
        let reg_key = p.parse_string()?;
        p.skip_ws();
        p.expect_byte(b':')?;
        let norm_reg = strip_minecraft_prefix(&reg_key);
        let allow_brigadier = norm_reg == Some("command_argument_type");
        let entries = parse_registry_object(&mut p, allow_brigadier)?;
        if let Some(norm_reg) = norm_reg {
            if !entries.is_empty() {
                out.insert(norm_reg.to_owned(), entries);
            }
        }
        p.skip_ws();
        if p.consume_byte(b',') {
            continue;
        }
        p.expect_byte(b'}')?;
        break;
    }
    Ok(out)
}

fn parse_registry_object(
    p: &mut JsonScanner<'_>,
    allow_brigadier: bool,
) -> Result<HashMap<String, i32>, String> {
    let mut entries = HashMap::new();
    p.skip_ws();
    p.expect_byte(b'{')?;
    p.skip_ws();
    if p.consume_byte(b'}') {
        return Ok(entries);
    }
    loop {
        p.skip_ws();
        let key = p.parse_string()?;
        p.skip_ws();
        p.expect_byte(b':')?;
        if key == "entries" {
            entries = parse_entries_object(p, allow_brigadier)?;
        } else {
            p.skip_value()?;
        }
        p.skip_ws();
        if p.consume_byte(b',') {
            continue;
        }
        p.expect_byte(b'}')?;
        break;
    }
    Ok(entries)
}

fn parse_entries_object(
    p: &mut JsonScanner<'_>,
    allow_brigadier: bool,
) -> Result<HashMap<String, i32>, String> {
    let mut entries = HashMap::new();
    p.skip_ws();
    p.expect_byte(b'{')?;
    p.skip_ws();
    if p.consume_byte(b'}') {
        return Ok(entries);
    }
    loop {
        p.skip_ws();
        let entry_key = p.parse_string()?;
        p.skip_ws();
        p.expect_byte(b':')?;
        let protocol_id = parse_entry_protocol_id(p)?;
        let normalized = if allow_brigadier {
            normalize_command_arg_key(&entry_key)
        } else {
            strip_minecraft_prefix(&entry_key)
        };
        if let (Some(path), Some(id)) = (normalized, protocol_id) {
            entries.insert(path.to_owned(), id);
        }
        p.skip_ws();
        if p.consume_byte(b',') {
            continue;
        }
        p.expect_byte(b'}')?;
        break;
    }
    Ok(entries)
}

fn parse_entry_protocol_id(p: &mut JsonScanner<'_>) -> Result<Option<i32>, String> {
    let mut protocol_id = None;
    p.skip_ws();
    p.expect_byte(b'{')?;
    p.skip_ws();
    if p.consume_byte(b'}') {
        return Ok(None);
    }
    loop {
        p.skip_ws();
        let key = p.parse_string()?;
        p.skip_ws();
        p.expect_byte(b':')?;
        if key == "protocol_id" {
            protocol_id = Some(p.parse_i32()?);
        } else {
            p.skip_value()?;
        }
        p.skip_ws();
        if p.consume_byte(b',') {
            continue;
        }
        p.expect_byte(b'}')?;
        break;
    }
    Ok(protocol_id)
}

struct JsonScanner<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonScanner<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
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

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn next_byte(&mut self) -> Result<u8, String> {
        let b = *self
            .bytes
            .get(self.pos)
            .ok_or_else(|| format!("unexpected EOF in JSON at byte {}", self.pos))?;
        self.pos += 1;
        Ok(b)
    }

    fn consume_byte(&mut self, expected: u8) -> bool {
        if self.peek() == Some(expected) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect_byte(&mut self, expected: u8) -> Result<(), String> {
        let got = self.next_byte()?;
        if got == expected {
            Ok(())
        } else {
            Err(format!(
                "expected '{}' at byte {}, got '{}'",
                expected as char, self.pos - 1, got as char
            ))
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.skip_ws();
        self.expect_byte(b'"')?;
        let mut out = String::new();
        loop {
            let b = self.next_byte()?;
            match b {
                b'"' => return Ok(out),
                b'\\' => match self.next_byte()? {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if let Some(ch) = char::from_u32(code) {
                            out.push(ch);
                        }
                    }
                    other => return Err(format!("invalid JSON escape \\{}", other as char)),
                },
                c if c < 0x80 => out.push(c as char),
                _ => {
                    // Decode UTF-8 sequence starting at self.pos - 1.
                    let start = self.pos - 1;
                    let mut end = start + 1;
                    while end < self.bytes.len() && (self.bytes[end] & 0xC0) == 0x80 {
                        end += 1;
                    }
                    let slice = std::str::from_utf8(&self.bytes[start..end])
                        .map_err(|_| "invalid UTF-8 in JSON string".to_owned())?;
                    out.push_str(slice);
                    self.pos = end;
                }
            }
        }
    }

    fn parse_hex4(&mut self) -> Result<u32, String> {
        let mut val = 0u32;
        for _ in 0..4 {
            let d = self.next_byte()?;
            let nib = match d {
                b'0'..=b'9' => (d - b'0') as u32,
                b'a'..=b'f' => (d - b'a' + 10) as u32,
                b'A'..=b'F' => (d - b'A' + 10) as u32,
                _ => return Err("invalid \\uXXXX hex digit".to_owned()),
            };
            val = (val << 4) | nib;
        }
        Ok(val)
    }

    fn parse_i32(&mut self) -> Result<i32, String> {
        self.skip_ws();
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() {
                self.pos += 1;
            } else {
                break;
            }
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| "invalid number in JSON".to_owned())?;
        s.parse::<i32>()
            .map_err(|e| format!("invalid i32 '{s}' in JSON: {e}"))
    }

    fn skip_value(&mut self) -> Result<(), String> {
        self.skip_ws();
        match self.peek().ok_or("unexpected EOF in JSON value")? {
            b'"' => {
                let _ = self.parse_string()?;
                Ok(())
            }
            b'{' => {
                self.pos += 1;
                self.skip_ws();
                if self.consume_byte(b'}') {
                    return Ok(());
                }
                loop {
                    self.skip_ws();
                    let _ = self.parse_string()?;
                    self.skip_ws();
                    self.expect_byte(b':')?;
                    self.skip_value()?;
                    self.skip_ws();
                    if self.consume_byte(b',') {
                        continue;
                    }
                    self.expect_byte(b'}')?;
                    return Ok(());
                }
            }
            b'[' => {
                self.pos += 1;
                self.skip_ws();
                if self.consume_byte(b']') {
                    return Ok(());
                }
                loop {
                    self.skip_value()?;
                    self.skip_ws();
                    if self.consume_byte(b',') {
                        continue;
                    }
                    self.expect_byte(b']')?;
                    return Ok(());
                }
            }
            b't' => self.expect_literal(b"true"),
            b'f' => self.expect_literal(b"false"),
            b'n' => self.expect_literal(b"null"),
            b'-' | b'0'..=b'9' => {
                if self.peek() == Some(b'-') {
                    self.pos += 1;
                }
                while let Some(b) = self.peek() {
                    if b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-') {
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
                Ok(())
            }
            other => Err(format!("unexpected JSON token '{}' at {}", other as char, self.pos)),
        }
    }

    fn expect_literal(&mut self, lit: &[u8]) -> Result<(), String> {
        for &b in lit {
            self.expect_byte(b)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vanilla_map::{map_vanilla_entity_767_to_777, map_vanilla_item_767_to_777};

    fn assert_runs_sorted_and_disjoint(runs: &[(u32, u32, u32)], max_exclusive: u32) {
        let mut prev_end = 0u32;
        for &(src, len, _dst) in runs {
            assert!(len > 0, "zero-length run at {src}");
            assert!(src >= prev_end, "unsorted or overlapping run at {src} < {prev_end}");
            prev_end = src.checked_add(len).unwrap();
            assert!(prev_end <= max_exclusive, "run exceeds {max_exclusive}: {prev_end}");
        }
    }

    fn assert_ranges_sorted_and_merged(ranges: &[(u32, u32)]) {
        let mut prev_end: Option<u32> = None;
        for &(start, end) in ranges {
            assert!(start <= end, "inverted range ({start}, {end})");
            if let Some(pe) = prev_end {
                assert!(start > pe + 1, "unmerged or overlapping range ({start}, {end}) after {pe}");
            }
            prev_end = Some(end);
        }
    }

    fn assert_name_table_sorted<T: Copy>(table: &[(&str, T)]) {
        for pair in table.windows(2) {
            assert!(pair[0].0 < pair[1].0, "unsorted or duplicate key: {} >= {}", pair[0].0, pair[1].0);
        }
    }

    #[test]
    fn generated_tables_are_well_formed() {
        assert_runs_sorted_and_disjoint(BLOCK_RUNS_767_TO_777, 1060);
        assert_runs_sorted_and_disjoint(ITEM_RUNS_777_TO_767, 1658);
        assert_runs_sorted_and_disjoint(FLUID_RUNS_767_TO_777, 5);
        assert_runs_sorted_and_disjoint(MENU_RUNS_767_TO_777, 25);
        assert_runs_sorted_and_disjoint(MOB_EFFECT_RUNS_767_TO_777, 39);
        assert_runs_sorted_and_disjoint(MOB_EFFECT_RUNS_777_TO_767, 40);
        assert_runs_sorted_and_disjoint(ATTRIBUTE_RUNS_767_TO_777, 31);
        assert_runs_sorted_and_disjoint(POTION_RUNS_767_TO_777, 46);
        assert_runs_sorted_and_disjoint(BLOCK_ENTITY_TYPE_RUNS_767_TO_777, 44);
        assert_runs_sorted_and_disjoint(PARTICLE_RUNS_767_TO_777, 109);
        assert_runs_sorted_and_disjoint(SOUND_RUNS_767_TO_777, 1611);
        assert_runs_sorted_and_disjoint(COMMAND_ARG_RUNS_767_TO_777, 54);

        assert_ranges_sorted_and_merged(FLUID_BEARING_RANGES_777);

        assert_name_table_sorted(BLOCK_NAME_TO_777);
        assert_name_table_sorted(ITEM_NAME_TO_777);
        assert_name_table_sorted(ENTITY_NAME_TO_777);
        assert_name_table_sorted(FLUID_NAME_TO_777);
        assert_name_table_sorted(MENU_NAME_TO_777);
        assert_name_table_sorted(MOB_EFFECT_NAME_TO_777);
        assert_name_table_sorted(ATTRIBUTE_NAME_TO_777);
        assert_name_table_sorted(POTION_NAME_TO_777);
        assert_name_table_sorted(BLOCK_ENTITY_TYPE_NAME_TO_777);
        assert_name_table_sorted(PARTICLE_NAME_TO_777);
        assert_name_table_sorted(SOUND_NAME_TO_777);

        for pair in BLOCK_STATE_INFO_767.windows(2) {
            assert!(pair[0].0 < pair[1].0, "unsorted block state info: {} >= {}", pair[0].0, pair[1].0);
        }
        let total_states: u32 = BLOCK_STATE_INFO_767.iter().map(|&(_, _, count)| count).sum();
        assert_eq!(total_states, 26_684);
    }

    #[test]
    fn block_item_entity_lookups_and_renames_match_vanilla_map() {
        // Blocks & chain -> iron_chain
        assert_eq!(map_vanilla_block_767_to_777(309), Some(400));
        assert_eq!(vanilla_block_name_to_777("minecraft:chain"), vanilla_block_name_to_777("minecraft:iron_chain"));
        assert_eq!(vanilla_block_name_to_777("chain"), vanilla_block_name_to_777("iron_chain"));
        assert_eq!(vanilla_block_name_to_777("mymod:chain"), None);
        assert_eq!(vanilla_block_state_info_767("minecraft:dandelion"), Some((2075, 1)));
        assert_eq!(vanilla_block_state_info_767("dandelion"), Some((2075, 1)));
        assert_eq!(vanilla_block_state_info_767("minecraft:chain"), Some((6773, 6)));

        // Items: full round-trip against vanilla_map
        for id767 in 0..1333i32 {
            let id777 = map_vanilla_item_767_to_777(id767).unwrap();
            assert_eq!(map_vanilla_item_777_to_767(id777), Some(id767));
            let name767 = vanilla_item_767_name(id767).unwrap();
            assert_eq!(vanilla_item_name_to_777(name767), Some(id777));
        }
        assert_eq!(vanilla_item_767_name(805), Some("minecraft:diamond"));
        assert_eq!(vanilla_item_name_to_777("minecraft:diamond"), Some(1012));
        assert_eq!(vanilla_item_name_to_777("minecraft:chain"), Some(473));
        assert_eq!(map_vanilla_item_777_to_767(473), Some(356));
        assert_eq!(map_vanilla_item_777_to_767(-1), None);

        // Entities: full cross-check against vanilla_map
        for id767 in 0..130i32 {
            let id777 = map_vanilla_entity_767_to_777(id767).unwrap();
            let name767 = vanilla_entity_767_name(id767).unwrap();
            assert_eq!(vanilla_entity_name_to_777(name767), Some(id777));
        }
        assert_eq!(ENTITY_767_FALLING_BLOCK, 40);
        assert_eq!(ENTITY_767_PLAYER, 128);
        assert_eq!(ENTITY_777_EXPERIENCE_ORB, 50);
        assert_eq!(vanilla_entity_767_name(124), Some("minecraft:zombie"));
        assert_eq!(vanilla_entity_name_to_777("minecraft:zombie"), Some(154));
        assert_eq!(vanilla_entity_name_to_777("boat"), Some(90));
        assert_eq!(vanilla_entity_name_to_777("chest_boat"), Some(91));
        assert_eq!(vanilla_entity_name_to_777("potion"), Some(108));
    }

    #[test]
    fn ageable_mob_767_excludes_post_1_21_1_additions() {
        assert!(is_ageable_mob_767(22));
        assert!(is_ageable_mob_767(113));
        assert!(is_ageable_mob_767(115));
        assert!(is_ageable_mob_767(2));
        assert!(is_ageable_mob_767(43));
        assert!(is_ageable_mob_767(103));
        assert!(is_ageable_mob_767(51));
        // Reclassified after 1.21.1:
        assert!(!is_ageable_mob_767(24));
        assert!(!is_ageable_mob_767(101));
        assert!(!is_ageable_mob_767(48));
        assert!(!is_ageable_mob_767(93));
        assert!(!is_ageable_mob_767(67));
        // Never AgeableMob:
        assert!(!is_ageable_mob_767(124));
        assert!(!is_ageable_mob_767(128));
        assert!(!is_ageable_mob_767(104));
        let count = (0..130i32).filter(|&id| is_ageable_mob_767(id)).count();
        assert_eq!(count, 32);
    }

    #[test]
    fn secondary_registries_and_removed_entries() {
        assert_eq!(map_vanilla_fluid_767_to_777(0), Some(0));
        assert_eq!(vanilla_fluid_name_to_777("minecraft:water"), Some(2));
        assert_eq!(map_vanilla_menu_767_to_777(0), Some(0));
        assert_eq!(vanilla_menu_name_to_777("generic_9x3"), Some(2));

        // Mob effects round-trip cleanly.
        for id767 in 0..39i32 {
            let id777 = map_vanilla_mob_effect_767_to_777(id767).unwrap();
            assert_eq!(map_vanilla_mob_effect_777_to_767(id777), Some(id767));
        }
        assert_eq!(
            vanilla_mob_effect_name_to_777("minecraft:speed"),
            map_vanilla_mob_effect_767_to_777(0)
        );
        assert_eq!(
            map_vanilla_mob_effect_777_to_767(39),
            None
        );

        // Attributes strip generic./player./zombie. prefixes.
        for id767 in 0..31i32 {
            assert!(map_vanilla_attribute_767_to_777(id767).is_some());
        }
        assert_eq!(
            vanilla_attribute_name_to_777("minecraft:generic.max_health"),
            vanilla_attribute_name_to_777("minecraft:max_health")
        );
        assert_eq!(
            vanilla_attribute_name_to_777("minecraft:player.block_break_speed"),
            vanilla_attribute_name_to_777("block_break_speed")
        );
        assert_eq!(
            vanilla_attribute_name_to_777("minecraft:zombie.spawn_reinforcements"),
            vanilla_attribute_name_to_777("spawn_reinforcements")
        );

        // Potions, particles, sounds.
        assert_eq!(
            vanilla_potion_name_to_777("minecraft:water"),
            map_vanilla_potion_767_to_777(0)
        );
        assert_eq!(
            vanilla_particle_name_767(0).and_then(vanilla_particle_name_to_777),
            map_vanilla_particle_767_to_777(0)
        );
        assert_eq!(
            vanilla_sound_name_767(0).and_then(vanilla_sound_name_to_777),
            map_vanilla_sound_767_to_777(0)
        );

        // Removed entries return None.
        assert_eq!(
            map_vanilla_block_entity_type_767_to_777(24),
            None
        );
        assert_eq!(
            map_vanilla_command_arg_767_to_777(16),
            None
        );
        for missing_sound in [
            626,
            778,
            779,
            1139,
            1555,
            617,
        ] {
            assert_eq!(map_vanilla_sound_767_to_777(missing_sound), None);
        }
    }

    #[test]
    fn fluid_bearing_block_states_777_match_anchors() {
        assert!(!is_fluid_bearing_block_state_777(0)); // air
        assert!(!is_fluid_bearing_block_state_777(1)); // stone
        assert!(is_fluid_bearing_block_state_777(89)); // water
        assert!(is_fluid_bearing_block_state_777(105)); // lava
        assert!(is_fluid_bearing_block_state_777(18419));
        assert!(is_fluid_bearing_block_state_777(18445));
        assert!(is_fluid_bearing_block_state_777(2370));
        assert!(is_fluid_bearing_block_state_777(2372));
        assert!(is_fluid_bearing_block_state_777(18651));
        assert!(!is_fluid_bearing_block_state_777(99_999));
    }

    #[test]
    fn runtime_registries_json_detects_drift_and_overrides_lookups() {
        let _guard = RuntimeRegistriesTestGuard::new();

        // Baseline lookup before override.
        let base_item = vanilla_item_name_to_777("minecraft:diamond").unwrap();
        assert_ne!(base_item, 7777);

        let json = r#"{
            "minecraft:block": { "entries": { "minecraft:stone": { "protocol_id": 9101 } } },
            "minecraft:item": { "entries": { "minecraft:diamond": { "protocol_id": 7777 } } },
            "minecraft:entity_type": { "entries": { "minecraft:zombie": { "protocol_id": 9102 } } },
            "minecraft:fluid": { "entries": { "minecraft:lava": { "protocol_id": 9103 } } },
            "minecraft:menu": { "entries": { "minecraft:furnace": { "protocol_id": 9104 } } },
            "minecraft:mob_effect": { "entries": { "minecraft:poison": { "protocol_id": 9105 } } },
            "minecraft:attribute": { "entries": { "minecraft:max_health": { "protocol_id": 9106 } } },
            "minecraft:potion": { "entries": { "minecraft:healing": { "protocol_id": 9107 } } },
            "minecraft:block_entity_type": { "entries": { "minecraft:piston": { "protocol_id": 9108 } } },
            "minecraft:particle_type": { "entries": { "minecraft:flame": { "protocol_id": 9109 } } },
            "minecraft:sound_event": { "entries": { "minecraft:entity.experience_orb.pickup": { "protocol_id": 9110 } } },
            "minecraft:command_argument_type": { "entries": { "minecraft:team_color": { "protocol_id": 9111 }, "minecraft:uuid": { "protocol_id": 9114 } } },
            "minecraft:villager_type": { "entries": { "minecraft:plains": { "protocol_id": 9112 } } },
            "minecraft:villager_profession": { "entries": { "minecraft:farmer": { "protocol_id": 9113 } } }
        }"#;
        let report = crate::api::load_sunrise_registries_json_str(json).expect("valid registries json");
        assert!(report.registries_checked >= 14);
        assert!(report.drifted_entries >= 10);
        assert!(!report.drift_samples.is_empty());

        assert_eq!(vanilla_block_name_to_777("minecraft:stone"), Some(9101));
        assert_eq!(vanilla_item_name_to_777("minecraft:diamond"), Some(7777));
        assert_eq!(vanilla_entity_name_to_777("minecraft:zombie"), Some(9102));
        assert_eq!(vanilla_fluid_name_to_777("minecraft:lava"), Some(9103));
        assert_eq!(vanilla_menu_name_to_777("minecraft:furnace"), Some(9104));
        assert_eq!(vanilla_mob_effect_name_to_777("minecraft:poison"), Some(9105));
        assert_eq!(vanilla_attribute_name_to_777("minecraft:max_health"), Some(9106));
        assert_eq!(vanilla_potion_name_to_777("minecraft:healing"), Some(9107));
        assert_eq!(vanilla_block_entity_type_name_to_777("minecraft:piston"), Some(9108));
        assert_eq!(vanilla_particle_name_to_777("minecraft:flame"), Some(9109));
        assert_eq!(
            vanilla_sound_name_to_777("minecraft:entity.experience_orb.pickup"),
            Some(9110)
        );
        assert_eq!(vanilla_command_arg_name_to_777("minecraft:color"), Some(9111));
        assert_eq!(vanilla_villager_type_name_to_777("minecraft:plains"), Some(9112));
        assert_eq!(
            vanilla_villager_profession_name_to_777("minecraft:farmer"),
            Some(9113)
        );
        // Also verify static 767->777 path routes through runtime override table.
        assert_eq!(map_vanilla_menu_767_to_777(14), Some(9104));
        assert_eq!(map_vanilla_command_arg_767_to_777(53), Some(9114));
        assert_eq!(crate::remap::RemapTable::new().remap_command_arg(16), Some(9111));
    }

    #[test]
    fn runtime_registries_preserve_brigadier_command_arguments() {
        let _guard = RuntimeRegistriesTestGuard::new();
        let json = r#"{
            "minecraft:command_argument_type": {
                "entries": {
                    "brigadier:integer": { "protocol_id": 70 },
                    "brigadier:string": { "protocol_id": 71 },
                    "minecraft:team_color": { "protocol_id": 72 }
                }
            }
        }"#;
        let report = crate::api::load_sunrise_registries_json_str(json).expect("valid registries json");
        assert_eq!(report.drifted_entries, 3);
        assert!(
            report
                .drift_samples
                .iter()
                .any(|s| s.contains("command_argument_type/brigadier:integer: static=3 runtime=70")),
            "unexpected drift samples: {:?}",
            report.drift_samples
        );
        assert_eq!(vanilla_command_arg_name_to_777("brigadier:integer"), Some(70));
        assert_eq!(map_vanilla_command_arg_767_to_777(3), Some(70));
        assert_eq!(vanilla_command_arg_name_to_777("brigadier:string"), Some(71));
        assert_eq!(map_vanilla_command_arg_767_to_777(5), Some(71));
        assert_eq!(vanilla_command_arg_name_to_777("minecraft:team_color"), Some(72));
        assert_eq!(vanilla_command_arg_name_to_777("minecraft:color"), Some(72));
    }

    #[test]
    fn runtime_reverse_lookups_distinguish_unsupported_and_vacated_ids() {
        let _guard = RuntimeRegistriesTestGuard::new();
        let json = r#"{
            "minecraft:item": {
                "entries": {
                    "minecraft:diamond": { "protocol_id": 2000 },
                    "minecraft:copper_sword": { "protocol_id": 1012 }
                }
            },
            "minecraft:mob_effect": {
                "entries": {
                    "minecraft:poison": { "protocol_id": 50 },
                    "minecraft:breath_of_the_nautilus": { "protocol_id": 18 }
                }
            }
        }"#;
        crate::api::load_sunrise_registries_json_str(json).expect("valid registries json");
        assert_eq!(map_vanilla_item_777_to_767(1012), None); // copper_sword has no 767 counterpart
        assert_eq!(map_vanilla_item_777_to_767(2000), Some(805)); // diamond moved to 2000
        assert_eq!(map_vanilla_item_777_to_767(1), Some(1)); // unmentioned stone falls back statically

        assert_eq!(map_vanilla_mob_effect_777_to_767(18), None); // breath_of_the_nautilus has no 767 counterpart
        assert_eq!(map_vanilla_mob_effect_777_to_767(50), Some(18)); // poison moved to 50

        // Vacated static ID (even without a new item occupying it) must also return None.
        let vacated_json = r#"{
            "minecraft:item": {
                "entries": {
                    "minecraft:diamond": { "protocol_id": 2001 }
                }
            }
        }"#;
        crate::api::load_sunrise_registries_json_str(vacated_json).expect("valid registries json");
        assert_eq!(map_vanilla_item_777_to_767(1012), None);
        assert_eq!(map_vanilla_item_777_to_767(2001), Some(805));
    }

    #[test]
    fn runtime_registries_reject_replacement_while_session_active() {
        let _guard = RuntimeRegistriesTestGuard::new();
        let json = r#"{ "minecraft:item": { "entries": { "minecraft:diamond": { "protocol_id": 2222 } } } }"#;
        {
            let _session = TestActiveSessionGuard::new();
            let err = crate::api::load_sunrise_registries_json_str(json)
                .expect_err("must reject runtime registry replacement during active session");
            assert!(err.contains("active"), "unexpected error: {err}");
        }
        crate::api::load_sunrise_registries_json_str(json)
            .expect("replacement succeeds once no sessions are active");
        assert_eq!(vanilla_item_name_to_777("minecraft:diamond"), Some(2222));
    }
}
