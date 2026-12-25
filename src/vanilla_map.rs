//! Exact vanilla Minecraft `1.21.1` (protocol `767`) -> Sunrise `26.3` (protocol `777`)
//! numeric ID translation tables for block states, items, and entity types.
//!
//! Generated from official Minecraft `1.21.1` and `26.3` `--reports` (`blocks.json` and
//! `registries.json`) and cross-verified against Sunrise `26.3` prepared `registries.json`:
//! - Block states: `0..=26683` (26,684 states -> 26,684 exact property matches in `0..=35722`)
//! - Items: `0..=1332` (1,333 items -> 1,333 exact matches in `0..=1657`)
//! - Entity types: `0..=129` (130 types -> 130 exact matches in `0..=160`)
//!
//! Renamed vanilla entries mapped to their 26.3 equivalents:
//! - Block & item `minecraft:chain` -> `minecraft:iron_chain`
//! - Entities `minecraft:boat` -> `minecraft:oak_boat`,
//!   `minecraft:chest_boat` -> `minecraft:oak_chest_boat`,
//!   `minecraft:potion` -> `minecraft:splash_potion`
//!
//! Each table is run-length encoded as `(src_start, len, dst_start)` sorted by `src_start`,
//! representing the contiguous mapping `src_start + k -> dst_start + k` for `0 <= k < len`.

/// Highest vanilla 1.21.1 (protocol `767`) block state ID (`0..=26683`, 26,684 states total).
pub const VANILLA_1_21_1_MAX_BLOCK_STATE_ID: u32 = 26683;
/// Highest vanilla 1.21.1 (protocol `767`) item ID (`0..=1332`, 1,333 items total).
pub const VANILLA_1_21_1_MAX_ITEM_ID: i32 = 1332;
/// Highest vanilla 1.21.1 (protocol `767`) entity type ID (`0..=129`, 130 types total).
pub const VANILLA_1_21_1_MAX_ENTITY_ID: i32 = 129;

/// Sunrise 26.3 (protocol `777`) direct block palette bit width (`ceil(log2(35_723)) = 16`).
pub const SUNRISE_26_3_BLOCK_GLOBAL_BITS: u8 = 16;

/// Contiguous `(src_767_start, len, dst_777_start)` runs covering all 26,684 vanilla 1.21.1 block states.
const BLOCK_STATE_RUNS_767_TO_777: &[(u32, u32, u32)] = &[
    (0, 22, 0), (22, 1, 26), (23, 16, 28), (39, 40, 46),
    (79, 72, 88), (151, 3, 163), (154, 26, 169), (180, 6, 198),
    (186, 27, 207), (213, 21, 237), (234, 3, 261), (237, 196, 267),
    (433, 28, 491), (461, 877, 603), (1338, 606, 1680), (1944, 64, 2302),
    (2008, 55, 2370), (2063, 13, 3801), (2076, 277, 3815), (2353, 521, 4924),
    (2874, 1652, 5463), (4526, 32, 7147), (4558, 260, 7211), (4818, 8, 7479),
    (4826, 456, 7495), (5282, 192, 8015), (5474, 120, 8271), (5594, 8, 8399),
    (5602, 128, 8415), (5730, 2, 8545), (5732, 66, 8549), (5798, 65, 8616),
    (5863, 546, 8686), (6409, 64, 9296), (6473, 300, 9424), (6773, 6, 9980),
    (6779, 218, 10034), (6997, 275, 10380), (7272, 159, 11068), (7431, 1145, 11235),
    (8576, 3, 12382), (8579, 200, 12386), (8779, 24, 12610), (8803, 1321, 12658),
    (10124, 80, 14059), (10204, 1000, 14219), (11204, 6, 15225), (11210, 18, 15237),
    (11228, 6, 15322), (11234, 66, 15255), (11300, 6, 16688), (11306, 1, 15321),
    (11307, 195, 15328), (11502, 32, 15555), (11534, 224, 15619), (11758, 32, 15875),
    (11790, 416, 15939), (12206, 64, 16419), (12270, 141, 16547), (12411, 333, 16694),
    (12744, 59, 18403), (12803, 5708, 18494), (18511, 861, 24234), (19372, 2944, 25100),
    (22316, 626, 30517), (22942, 2, 31147), (22944, 1, 31152), (22945, 1, 31151),
    (22946, 1, 31150), (22947, 1, 31149), (22948, 1, 31160), (22949, 1, 31159),
    (22950, 1, 31158), (22951, 1, 31157), (22952, 1, 31164), (22953, 1, 31163),
    (22954, 1, 31162), (22955, 1, 31161), (22956, 80, 31405), (23036, 80, 31325),
    (23116, 80, 31245), (23196, 80, 31165), (23276, 6, 31823), (23282, 6, 31817),
    (23288, 6, 31811), (23294, 6, 31805), (23300, 1, 31143), (23301, 1, 31145),
    (23302, 1, 31144), (23303, 1, 31146), (23304, 1, 31156), (23305, 1, 31155),
    (23306, 1, 31154), (23307, 1, 31153), (23308, 80, 31725), (23388, 80, 31645),
    (23468, 80, 31565), (23548, 80, 31485), (23628, 6, 31847), (23634, 6, 31841),
    (23640, 6, 31835), (23646, 6, 31829), (23652, 128, 31853), (23780, 64, 32045),
    (23844, 64, 31981), (23908, 128, 32109), (24036, 64, 32301), (24100, 64, 32237),
    (24164, 128, 32365), (24292, 64, 32557), (24356, 64, 32493), (24420, 128, 32621),
    (24548, 64, 32813), (24612, 64, 32749), (24676, 48, 32877), (24724, 24, 33373),
    (24748, 20, 33566), (24768, 1, 33565), (24769, 74, 33606), (24843, 1841, 33712),
];

/// Contiguous `(src_767_start, len, dst_777_start)` runs covering all 1,333 vanilla 1.21.1 items.
const ITEM_RUNS_767_TO_777: &[(u32, u32, u32)] = &[
    (0, 26, 0), (26, 17, 53), (43, 1, 71), (44, 11, 73),
    (55, 1, 85), (56, 34, 87), (90, 3, 128), (93, 3, 121),
    (96, 4, 131), (100, 4, 139), (104, 4, 147), (108, 4, 155),
    (112, 4, 124), (116, 4, 135), (120, 4, 143), (124, 4, 151),
    (128, 10, 159), (138, 2, 170), (140, 12, 173), (152, 1, 186),
    (153, 9, 188), (162, 1, 198), (163, 9, 200), (172, 2, 210),
    (174, 9, 213), (183, 1, 223), (184, 13, 227), (197, 3, 242),
    (200, 18, 248), (218, 1, 298), (219, 17, 302), (236, 9, 320),
    (245, 1, 332), (246, 1, 329), (247, 1, 333), (248, 11, 337),
    (259, 1, 349), (260, 26, 351), (286, 13, 390), (299, 10, 404),
    (309, 9, 415), (318, 1, 425), (319, 13, 427), (332, 24, 441),
    (356, 1, 473), (357, 4, 482), (361, 29, 493), (390, 1, 523),
    (391, 180, 525), (571, 18, 737), (589, 85, 756), (674, 17, 848),
    (691, 1, 866), (692, 14, 868), (706, 1, 883), (707, 11, 885),
    (718, 1, 897), (719, 19, 899), (738, 1, 919), (739, 18, 921),
    (757, 1, 940), (758, 8, 942), (766, 7, 966), (773, 15, 974),
    (788, 2, 991), (790, 4, 995), (794, 29, 1001), (823, 37, 1035),
    (860, 33, 1076), (893, 1, 1110), (894, 10, 1112), (904, 1, 1123),
    (905, 15, 1125), (920, 8, 1141), (928, 3, 1151), (931, 49, 1186),
    (980, 3, 1236), (983, 15, 1255), (998, 1, 1271), (999, 1, 1270),
    (1000, 8, 1272), (1008, 1, 1291), (1009, 1, 1313), (1010, 1, 1301),
    (1011, 2, 1292), (1013, 1, 1354), (1014, 1, 1323), (1015, 1, 1339),
    (1016, 1, 1288), (1017, 1, 1284), (1018, 1, 1337), (1019, 1, 1280),
    (1020, 1, 1302), (1021, 1, 1281), (1022, 1, 1341), (1023, 1, 1303),
    (1024, 1, 1285), (1025, 1, 1325), (1026, 1, 1342), (1027, 3, 1364),
    (1030, 1, 1349), (1031, 1, 1294), (1032, 1, 1304), (1033, 1, 1355),
    (1034, 1, 1305), (1035, 1, 1295), (1036, 1, 1343), (1037, 1, 1357),
    (1038, 1, 1286), (1039, 1, 1326), (1040, 1, 1318), (1041, 1, 1296),
    (1042, 1, 1358), (1043, 1, 1314), (1044, 1, 1287), (1045, 2, 1297),
    (1047, 1, 1289), (1048, 1, 1344), (1049, 1, 1282), (1050, 2, 1359),
    (1052, 1, 1350), (1053, 1, 1299), (1054, 1, 1307), (1055, 1, 1300),
    (1056, 1, 1351), (1057, 1, 1308), (1058, 1, 1283), (1059, 1, 1367),
    (1060, 1, 1345), (1061, 2, 1328), (1063, 1, 1346), (1064, 1, 1315),
    (1065, 1, 1319), (1066, 1, 1338), (1067, 1, 1309), (1068, 1, 1330),
    (1069, 1, 1361), (1070, 1, 1310), (1071, 1, 1320), (1072, 2, 1311),
    (1074, 1, 1353), (1075, 1, 1321), (1076, 1, 1352), (1077, 1, 1322),
    (1078, 2, 1347), (1080, 2, 1331), (1082, 1, 1290), (1083, 1, 1362),
    (1084, 2, 1333), (1086, 1, 1336), (1087, 1, 1363), (1088, 5, 1368),
    (1093, 23, 1374), (1116, 8, 1398), (1124, 3, 1407), (1127, 36, 1411),
    (1163, 3, 1454), (1166, 5, 1458), (1171, 4, 1464), (1175, 12, 1469),
    (1187, 2, 1482), (1189, 1, 973), (1190, 1, 1484), (1191, 12, 1490),
    (1203, 13, 1504), (1216, 47, 1525), (1263, 64, 1573), (1327, 5, 1653),
    (1332, 1, 1373),
];

/// Contiguous `(src_767_start, len, dst_777_start)` runs covering all 130 vanilla 1.21.1 entity types.
const ENTITY_RUNS_767_TO_777: &[(u32, u32, u32)] = &[
    (0, 6, 2), (6, 2, 10), (8, 2, 14), (10, 1, 90),
    (11, 4, 16), (15, 2, 21), (17, 1, 91), (18, 3, 25),
    (21, 2, 29), (23, 1, 32), (24, 6, 36), (30, 1, 46),
    (31, 2, 44), (33, 2, 42), (35, 6, 47), (41, 5, 54),
    (46, 15, 60), (61, 1, 93), (62, 1, 53), (63, 5, 77),
    (68, 4, 85), (72, 1, 92), (73, 1, 94), (74, 1, 97),
    (75, 7, 99), (82, 1, 108), (83, 13, 110), (96, 1, 124),
    (97, 1, 123), (98, 3, 125), (101, 3, 130), (104, 22, 134),
    (126, 4, 157),
];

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

/// Translate a vanilla 1.21.1 (`767`) block state ID to its Sunrise 26.3 (`777`) block state ID.
/// Returns `None` for modded block state IDs (`> VANILLA_1_21_1_MAX_BLOCK_STATE_ID`).
#[inline]
pub fn map_vanilla_block_state_767_to_777(state_id: u32) -> Option<u32> {
    lookup_run(BLOCK_STATE_RUNS_767_TO_777, state_id)
}

/// Translate a vanilla 1.21.1 (`767`) item ID to its Sunrise 26.3 (`777`) item ID.
/// Returns `None` for negative or modded item IDs (`> VANILLA_1_21_1_MAX_ITEM_ID`).
#[inline]
pub fn map_vanilla_item_767_to_777(item_id: i32) -> Option<i32> {
    let id = u32::try_from(item_id).ok()?;
    lookup_run(ITEM_RUNS_767_TO_777, id).map(|mapped| mapped as i32)
}

/// Map a vanilla 1.21.1 (`767`) block entity type ID to its Sunrise 26.3 (`777`) ID.
///
/// 26.3 has `creaking_heart` before `piston` and `shelf` before `brushable_block`. `None` past the
/// vanilla IDs (`0..=42`).
pub fn map_vanilla_block_entity_767_to_777(block_entity_type_id: i32) -> Option<i32> {
    match block_entity_type_id {
        0..=9 => Some(block_entity_type_id),
        10..=37 => Some(block_entity_type_id + 1),
        38..=42 => Some(block_entity_type_id + 2),
        _ => None,
    }
}

/// Translate a vanilla 1.21.1 (`767`) entity type ID to its Sunrise 26.3 (`777`) entity type ID.
/// Returns `None` for negative or modded entity type IDs (`> VANILLA_1_21_1_MAX_ENTITY_ID`).
#[inline]
pub fn map_vanilla_entity_767_to_777(entity_type_id: i32) -> Option<i32> {
    let id = u32::try_from(entity_type_id).ok()?;
    lookup_run(ENTITY_RUNS_767_TO_777, id).map(|mapped| mapped as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_table_well_formed(runs: &[(u32, u32, u32)], expected_total: u32) {
        let mut cursor = 0u32;
        for &(src, len, _dst) in runs {
            assert_eq!(src, cursor, "gap or overlap in RLE table at {cursor}");
            assert!(len > 0, "zero-length run at {src}");
            cursor += len;
        }
        assert_eq!(cursor, expected_total);
    }

    #[test]
    fn rle_tables_cover_full_vanilla_1_21_1_ranges_without_gaps() {
        assert_table_well_formed(
            BLOCK_STATE_RUNS_767_TO_777,
            VANILLA_1_21_1_MAX_BLOCK_STATE_ID + 1,
        );
        assert_table_well_formed(
            ITEM_RUNS_767_TO_777,
            (VANILLA_1_21_1_MAX_ITEM_ID + 1) as u32,
        );
        assert_table_well_formed(
            ENTITY_RUNS_767_TO_777,
            (VANILLA_1_21_1_MAX_ENTITY_ID + 1) as u32,
        );
    }

    #[test]
    fn maps_verified_vanilla_block_state_anchors() {
        assert_eq!(map_vanilla_block_state_767_to_777(0), Some(0)); // air
        assert_eq!(map_vanilla_block_state_767_to_777(1), Some(1)); // stone
        assert_eq!(map_vanilla_block_state_767_to_777(9), Some(9)); // grass_block
        assert_eq!(map_vanilla_block_state_767_to_777(131), Some(140)); // oak_log
        assert_eq!(map_vanilla_block_state_767_to_777(2_075), Some(3_813)); // dandelion
        assert_eq!(map_vanilla_block_state_767_to_777(6_776), Some(9_983)); // chain -> iron_chain
        assert_eq!(map_vanilla_block_state_767_to_777(7_514), Some(11_318)); // ender_chest
        assert_eq!(map_vanilla_block_state_767_to_777(12_730), Some(17_013)); // magenta_concrete
        assert_eq!(
            map_vanilla_block_state_767_to_777(VANILLA_1_21_1_MAX_BLOCK_STATE_ID + 1),
            None
        );
    }

    #[test]
    fn maps_verified_vanilla_item_and_entity_anchors() {
        assert_eq!(map_vanilla_item_767_to_777(1), Some(1)); // stone
        assert_eq!(map_vanilla_item_767_to_777(356), Some(473)); // chain -> iron_chain
        assert_eq!(map_vanilla_item_767_to_777(557), Some(691)); // magenta_concrete
        assert_eq!(map_vanilla_item_767_to_777(805), Some(1_012)); // diamond
        assert_eq!(map_vanilla_item_767_to_777(VANILLA_1_21_1_MAX_ITEM_ID + 1), None);
        assert_eq!(map_vanilla_item_767_to_777(-1), None);

        assert_eq!(map_vanilla_entity_767_to_777(3), Some(5)); // armor_stand
        assert_eq!(map_vanilla_entity_767_to_777(10), Some(90)); // boat -> oak_boat
        assert_eq!(map_vanilla_entity_767_to_777(124), Some(154)); // zombie
        assert_eq!(map_vanilla_entity_767_to_777(128), Some(159)); // player
        assert_eq!(map_vanilla_entity_767_to_777(VANILLA_1_21_1_MAX_ENTITY_ID + 1), None);
        assert_eq!(map_vanilla_entity_767_to_777(-1), None);
    }
}
