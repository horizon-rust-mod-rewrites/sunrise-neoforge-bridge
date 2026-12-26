//! Guava CRC32C (`HashOps`) fingerprinting for translated Sunrise `26.3` (`777`) item component
//! patches, allowing [`crate::translate::containers::ContainerShadowCache`] to disambiguate
//! distinct items that share the same placeholder or vanilla `777` item ID (e.g. two different
//! modded items mapped to one placeholder, or plain vs enchanted/named swords).
//!
//! Mirrors Sunrise `crates/sunrise-protocol/src/hash_ops.rs` and `item/hash.rs` byte-for-byte.

use crate::remap::RemapTable;
use crate::translate::item::{id_777, HashedSlot777};
use crate::vanilla_registries::vanilla_sound_name_to_777;
use crate::wire::{read_nbt_value, NbtValue, Reader, WireResult};

const CRC32C_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0x82F6_3B78
            } else {
                crc >> 1
            };
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
};

/// A Guava `HashCode` produced by CRC32C (Castagnoli).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HashCode(pub u32);

impl HashCode {
    #[inline]
    pub fn as_int(self) -> i32 {
        self.0 as i32
    }

    #[inline]
    pub fn as_bytes(self) -> [u8; 4] {
        self.0.to_le_bytes()
    }
}

struct Hasher(u32);

impl Default for Hasher {
    fn default() -> Self {
        Self(!0)
    }
}

impl Hasher {
    #[inline]
    fn byte(mut self, v: u8) -> Self {
        self.0 = CRC32C_TABLE[((self.0 ^ u32::from(v)) & 0xFF) as usize] ^ (self.0 >> 8);
        self
    }

    #[inline]
    fn bytes(mut self, v: &[u8]) -> Self {
        for &b in v {
            self = self.byte(b);
        }
        self
    }

    #[inline]
    fn hash(self) -> HashCode {
        HashCode(!self.0)
    }
}

/// Minimal `net.minecraft.util.HashOps` implementation over Guava CRC32C.
pub struct HashOps;

impl HashOps {
    pub fn empty() -> HashCode {
        Hasher::default().byte(1).hash()
    }

    pub fn empty_map() -> HashCode {
        Hasher::default().byte(2).byte(3).hash()
    }

    pub fn create_byte(v: i8) -> HashCode {
        Hasher::default().byte(6).byte(v as u8).hash()
    }

    pub fn create_short(v: i16) -> HashCode {
        Hasher::default().byte(7).bytes(&v.to_le_bytes()).hash()
    }

    pub fn create_int(v: i32) -> HashCode {
        Hasher::default().byte(8).bytes(&v.to_le_bytes()).hash()
    }

    pub fn create_long(v: i64) -> HashCode {
        Hasher::default().byte(9).bytes(&v.to_le_bytes()).hash()
    }

    pub fn create_float(bits: u32) -> HashCode {
        Hasher::default().byte(10).bytes(&bits.to_le_bytes()).hash()
    }

    pub fn create_f32(v: f32) -> HashCode {
        Self::create_float(v.to_bits())
    }

    pub fn create_double(bits: u64) -> HashCode {
        Hasher::default().byte(11).bytes(&bits.to_le_bytes()).hash()
    }

    pub fn create_string(v: &str) -> HashCode {
        let len = v.encode_utf16().count() as i32;
        let mut h = Hasher::default().byte(12).bytes(&len.to_le_bytes());
        for unit in v.encode_utf16() {
            h = h.bytes(&unit.to_le_bytes());
        }
        h.hash()
    }

    pub fn create_boolean(v: bool) -> HashCode {
        Hasher::default().byte(13).byte(u8::from(v)).hash()
    }

    pub fn create_map(mut entries: Vec<(HashCode, HashCode)>) -> HashCode {
        entries.sort_unstable_by_key(|(k, v)| (k.0, v.0));
        let mut h = Hasher::default().byte(2);
        for (k, v) in entries {
            h = h.bytes(&k.as_bytes()).bytes(&v.as_bytes());
        }
        h.byte(3).hash()
    }

    pub fn create_list(values: impl IntoIterator<Item = HashCode>) -> HashCode {
        let mut h = Hasher::default().byte(4);
        for v in values {
            h = h.bytes(&v.as_bytes());
        }
        h.byte(5).hash()
    }

    pub fn create_byte_list(values: &[u8]) -> HashCode {
        Hasher::default().byte(14).bytes(values).byte(15).hash()
    }

    pub fn create_int_list(values: &[i32]) -> HashCode {
        let mut h = Hasher::default().byte(16);
        for v in values {
            h = h.bytes(&v.to_le_bytes());
        }
        h.byte(17).hash()
    }

    pub fn create_long_list(values: &[i64]) -> HashCode {
        let mut h = Hasher::default().byte(18);
        for v in values {
            h = h.bytes(&v.to_le_bytes());
        }
        h.byte(19).hash()
    }

    pub fn from_nbt(value: &NbtValue, bool_keys: &[&str]) -> HashCode {
        match value {
            NbtValue::End => Self::empty(),
            NbtValue::Byte(v) => Self::create_byte(*v),
            NbtValue::Short(v) => Self::create_short(*v),
            NbtValue::Int(v) => Self::create_int(*v),
            NbtValue::Long(v) => Self::create_long(*v),
            NbtValue::Float(v) => Self::create_float(v.to_bits()),
            NbtValue::Double(v) => Self::create_double(v.to_bits()),
            NbtValue::ByteArray(v) => Self::create_byte_list(v),
            NbtValue::String(s) => Self::create_string(s),
            NbtValue::List(items) => {
                Self::create_list(items.iter().map(|t| Self::from_nbt(t, bool_keys)))
            }
            NbtValue::Compound(map) => Self::create_map(
                map.iter()
                    .map(|(k, v)| {
                        let hashed_v = match v {
                            NbtValue::Byte(b) if bool_keys.contains(&k.as_str()) => {
                                Self::create_boolean(*b != 0)
                            }
                            _ => Self::from_nbt(v, bool_keys),
                        };
                        (Self::create_string(k), hashed_v)
                    })
                    .collect(),
            ),
            NbtValue::IntArray(v) => Self::create_int_list(v),
            NbtValue::LongArray(v) => Self::create_long_list(v),
        }
    }
}

#[derive(Default)]
struct RecordHash(Vec<(HashCode, HashCode)>);

impl RecordHash {
    fn new() -> Self {
        Self::default()
    }

    fn field(mut self, name: &str, value: HashCode) -> Self {
        self.0.push((HashOps::create_string(name), value));
        self
    }

    fn optional(self, name: &str, value: Option<HashCode>) -> Self {
        match value {
            Some(v) => self.field(name, v),
            None => self,
        }
    }

    fn build(self) -> HashCode {
        HashOps::create_map(self.0)
    }
}

/// Persistent `777` component patch fingerprint used to match `HashedSlot777` click payloads.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ComponentFingerprint {
    /// `(component_id_777, optional_expected_crc32c_as_i32)` for each persistent added component.
    pub added: Vec<(i32, Option<i32>)>,
    /// Removed `777` component IDs.
    pub removed: Vec<i32>,
}

impl ComponentFingerprint {
    pub fn empty() -> Self {
        Self::default()
    }

    /// Return `true` when `hashed` matches the component IDs and known CRC32C hashes of this patch.
    pub fn matches_hashed(&self, hashed: &HashedSlot777) -> bool {
        if self.added.len() != hashed.added_hashes.len()
            || self.removed.len() != hashed.removed.len()
        {
            return false;
        }
        if !self.removed.iter().all(|id| hashed.removed.contains(id)) {
            return false;
        }
        self.added.iter().all(|(id, expected_hash)| {
            let Some((_, actual_hash)) = hashed.added_hashes.iter().find(|(k, _)| k == id) else {
                return false;
            };
            match expected_hash {
                Some(expected) => expected == actual_hash,
                None => true,
            }
        })
    }
}

const RARITY: [&str; 4] = ["common", "uncommon", "rare", "epic"];
const DYE: [&str; 16] = [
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
const SHAPE: [&str; 5] = ["small_ball", "large_ball", "star", "creeper", "burst"];
const EQUIP_SLOTS_WIRE: [&str; 8] = [
    "mainhand", "feet", "legs", "chest", "head", "offhand", "body", "saddle",
];
const TEXT_BOOLS: &[&str] = &[
    "bold",
    "italic",
    "underlined",
    "strikethrough",
    "obfuscated",
    "interpret",
    "plain",
];

fn normalize_ident(s: &str) -> String {
    if s.contains(':') {
        s.to_owned()
    } else {
        format!("minecraft:{s}")
    }
}

fn pick_str(table: &[&str], idx: i32) -> Option<HashCode> {
    usize::try_from(idx)
        .ok()
        .and_then(|i| table.get(i))
        .map(|s| HashOps::create_string(s))
}

fn or_default<T: PartialEq>(
    rec: RecordHash,
    name: &str,
    v: T,
    default: T,
    hash: HashCode,
) -> RecordHash {
    if v == default {
        rec
    } else {
        rec.field(name, hash)
    }
}

/// Compute a [`ComponentFingerprint`] for a translated Sunrise `26.3` (`777`) patch.
///
/// Transient components (`creative_slot_lock`, `map_post_processing`) are omitted because
/// `HashedStack` only hashes persistent components. Components whose hash schema or registry
/// name is not yet known are still recorded as `(comp_id_777, None)` so component-set identity
/// still participates in matching.
pub fn fingerprint_777_patch(
    added: &[(i32, Vec<u8>)],
    removed: &[i32],
    remap: &RemapTable,
) -> ComponentFingerprint {
    let mut fp_added = Vec::with_capacity(added.len());
    for (id, bytes) in added {
        if is_transient_777(*id) {
            continue;
        }
        let hash = hash_component_777(*id, bytes, remap).map(HashCode::as_int);
        fp_added.push((*id, hash));
    }
    let mut fp_removed = Vec::with_capacity(removed.len());
    for &id in removed {
        if is_transient_777(id) || fp_removed.contains(&id) {
            continue;
        }
        fp_removed.push(id);
    }
    ComponentFingerprint {
        added: fp_added,
        removed: fp_removed,
    }
}

#[inline]
fn is_transient_777(id: i32) -> bool {
    matches!(
        id,
        id_777::CREATIVE_SLOT_LOCK | id_777::MAP_POST_PROCESSING
    )
}

fn hash_component_777(id: i32, bytes: &[u8], remap: &RemapTable) -> Option<HashCode> {
    let mut r = Reader::new(bytes);
    let code = match id {
        id_777::CUSTOM_DATA => {
            let val = read_nbt_value(&mut r).ok()?;
            HashOps::from_nbt(&val, &[])
        }
        id_777::MAX_STACK_SIZE
        | id_777::MAX_DAMAGE
        | id_777::DAMAGE
        | id_777::REPAIR_COST
        | id_777::MAP_ID
        | id_777::OMINOUS_BOTTLE_AMPLIFIER => HashOps::create_int(r.varint().ok()?),
        id_777::UNBREAKABLE => HashOps::empty_map(),
        id_777::CUSTOM_NAME | id_777::ITEM_NAME => {
            let val = read_nbt_value(&mut r).ok()?;
            HashOps::from_nbt(&val, TEXT_BOOLS)
        }
        id_777::LORE => {
            let n = r.count(256).ok()?;
            let mut lines = Vec::with_capacity(n.min(32));
            for _ in 0..n {
                let val = read_nbt_value(&mut r).ok()?;
                lines.push(HashOps::from_nbt(&val, TEXT_BOOLS));
            }
            HashOps::create_list(lines)
        }
        id_777::RARITY => pick_str(&RARITY, r.varint().ok()?)?,
        id_777::ENCHANTMENTS | id_777::STORED_ENCHANTMENTS => {
            let n = r.count(r.remaining()).ok()?;
            let mut entries = Vec::with_capacity(n.min(32));
            for _ in 0..n {
                let ench_id = r.varint().ok()?;
                let level = r.varint().ok()?;
                let name = remap.enchantment_name(ench_id)?;
                entries.push((
                    HashOps::create_string(&normalize_ident(name)),
                    HashOps::create_int(level),
                ));
            }
            HashOps::create_map(entries)
        }
        id_777::CUSTOM_MODEL_DATA => {
            let mut rec = RecordHash::new();
            let floats = read_vec(&mut r, |r| r.f32().map(HashOps::create_f32)).ok()?;
            if !floats.is_empty() {
                rec = rec.field("floats", HashOps::create_list(floats));
            }
            let flags = read_vec(&mut r, |r| r.bool().map(HashOps::create_boolean)).ok()?;
            if !flags.is_empty() {
                rec = rec.field("flags", HashOps::create_list(flags));
            }
            let strings =
                read_vec(&mut r, |r| r.string(32767).map(|s| HashOps::create_string(&s))).ok()?;
            if !strings.is_empty() {
                rec = rec.field("strings", HashOps::create_list(strings));
            }
            let colors = read_vec(&mut r, |r| r.i32().map(HashOps::create_int)).ok()?;
            if !colors.is_empty() {
                rec = rec.field("colors", HashOps::create_list(colors));
            }
            rec.build()
        }
        id_777::TOOLTIP_DISPLAY => {
            let hide = r.bool().ok()?;
            let n = r.count(r.remaining()).ok()?;
            let mut hidden = Vec::with_capacity(n.min(32));
            let mut seen = Vec::with_capacity(n.min(32));
            for _ in 0..n {
                let comp_id = r.varint().ok()?;
                if seen.contains(&comp_id) {
                    continue;
                }
                seen.push(comp_id);
                let name = component_777_name(comp_id)?;
                hidden.push(HashOps::create_string(name));
            }
            let rec = or_default(
                RecordHash::new(),
                "hide_tooltip",
                hide,
                false,
                HashOps::create_boolean(hide),
            );
            if hidden.is_empty() {
                rec.build()
            } else {
                rec.field("hidden_components", HashOps::create_list(hidden))
                    .build()
            }
        }
        id_777::ENCHANTMENT_GLINT_OVERRIDE => HashOps::create_boolean(r.bool().ok()?),
        id_777::FOOD => {
            let nutrition = r.varint().ok()?;
            let saturation = r.f32().ok()?;
            let can_always_eat = r.bool().ok()?;
            or_default(
                RecordHash::new()
                    .field("nutrition", HashOps::create_int(nutrition))
                    .field("saturation", HashOps::create_f32(saturation)),
                "can_always_eat",
                can_always_eat,
                false,
                HashOps::create_boolean(can_always_eat),
            )
            .build()
        }
        id_777::EQUIPPABLE => {
            let slot = pick_str(&EQUIP_SLOTS_WIRE, r.varint().ok()?)?;
            let equip_sound = read_sound_ident(&mut r)?;
            let asset_id = read_opt_ident(&mut r)?;
            let overlay = read_opt_ident(&mut r)?;
            let has_entities = r.bool().ok()?;
            if has_entities {
                // Entity-type holder sets need reverse 777 name tables we don't store here.
                return None;
            }
            let dispensable = r.bool().ok()?;
            let swappable = r.bool().ok()?;
            let damage_on_hurt = r.bool().ok()?;
            let equip_on_interact = r.bool().ok()?;
            let can_be_sheared = r.bool().ok()?;
            let shearing_sound = read_sound_ident(&mut r)?;

            let mut rec = RecordHash::new().field("slot", slot);
            if equip_sound != "minecraft:item.armor.equip_generic" {
                rec = rec.field("equip_sound", HashOps::create_string(&equip_sound));
            }
            rec = rec
                .optional("asset_id", asset_id.map(|s| HashOps::create_string(&s)))
                .optional(
                    "camera_overlay",
                    overlay.map(|s| HashOps::create_string(&s)),
                );
            rec = or_default(
                rec,
                "dispensable",
                dispensable,
                true,
                HashOps::create_boolean(dispensable),
            );
            rec = or_default(
                rec,
                "swappable",
                swappable,
                true,
                HashOps::create_boolean(swappable),
            );
            rec = or_default(
                rec,
                "damage_on_hurt",
                damage_on_hurt,
                true,
                HashOps::create_boolean(damage_on_hurt),
            );
            rec = or_default(
                rec,
                "equip_on_interact",
                equip_on_interact,
                false,
                HashOps::create_boolean(equip_on_interact),
            );
            rec = or_default(
                rec,
                "can_be_sheared",
                can_be_sheared,
                false,
                HashOps::create_boolean(can_be_sheared),
            );
            if shearing_sound != "minecraft:item.shears.snip" {
                rec = rec.field("shearing_sound", HashOps::create_string(&shearing_sound));
            }
            rec.build()
        }
        id_777::DYED_COLOR => HashOps::create_int(r.i32().ok()?),
        id_777::WRITABLE_BOOK_CONTENT => {
            let n = r.count(100).ok()?;
            if n == 0 {
                RecordHash::new().build()
            } else {
                let mut pages = Vec::with_capacity(n.min(32));
                for _ in 0..n {
                    let raw = r.string(1024).ok()?;
                    let filtered = if r.bool().ok()? {
                        Some(HashOps::create_string(&r.string(1024).ok()?))
                    } else {
                        None
                    };
                    pages.push(
                        RecordHash::new()
                            .field("raw", HashOps::create_string(&raw))
                            .optional("filtered", filtered)
                            .build(),
                    );
                }
                RecordHash::new()
                    .field("pages", HashOps::create_list(pages))
                    .build()
            }
        }
        id_777::WRITTEN_BOOK_CONTENT => {
            let raw_title = r.string(32).ok()?;
            let filt_title = if r.bool().ok()? {
                Some(HashOps::create_string(&r.string(32).ok()?))
            } else {
                None
            };
            let author = r.string(32767).ok()?;
            let generation = r.varint().ok()?;
            let page_count = r.count(r.remaining()).ok()?;
            let mut pages = Vec::with_capacity(page_count.min(32));
            for _ in 0..page_count {
                let raw_val = read_nbt_value(&mut r).ok()?;
                let filt_val = if r.bool().ok()? {
                    Some(HashOps::from_nbt(&read_nbt_value(&mut r).ok()?, TEXT_BOOLS))
                } else {
                    None
                };
                pages.push(
                    RecordHash::new()
                        .field("raw", HashOps::from_nbt(&raw_val, TEXT_BOOLS))
                        .optional("filtered", filt_val)
                        .build(),
                );
            }
            let resolved = r.bool().ok()?;
            let rec = RecordHash::new()
                .field(
                    "title",
                    RecordHash::new()
                        .field("raw", HashOps::create_string(&raw_title))
                        .optional("filtered", filt_title)
                        .build(),
                )
                .field("author", HashOps::create_string(&author));
            let rec = or_default(
                rec,
                "generation",
                generation,
                0,
                HashOps::create_int(generation),
            );
            let rec = if pages.is_empty() {
                rec
            } else {
                rec.field("pages", HashOps::create_list(pages))
            };
            or_default(
                rec,
                "resolved",
                resolved,
                false,
                HashOps::create_boolean(resolved),
            )
            .build()
        }
        id_777::LODESTONE_TRACKER => {
            let target = if r.bool().ok()? {
                let dim = normalize_ident(&r.string(32767).ok()?);
                let packed = r.i64().ok()?;
                let (x, y, z) = unpack_block_pos(packed);
                Some(
                    RecordHash::new()
                        .field("dimension", HashOps::create_string(&dim))
                        .field("pos", HashOps::create_int_list(&[x, y, z]))
                        .build(),
                )
            } else {
                None
            };
            let tracked = r.bool().ok()?;
            or_default(
                RecordHash::new().optional("target", target),
                "tracked",
                tracked,
                true,
                HashOps::create_boolean(tracked),
            )
            .build()
        }
        id_777::FIREWORK_EXPLOSION => hash_firework_explosion(&mut r)?,
        id_777::FIREWORKS => {
            let flight = r.varint().ok()?;
            let n = r.count(256).ok()?;
            let mut exps = Vec::with_capacity(n.min(16));
            for _ in 0..n {
                exps.push(hash_firework_explosion(&mut r)?);
            }
            let rec = or_default(
                RecordHash::new(),
                "flight_duration",
                flight,
                0,
                HashOps::create_byte(flight as i8),
            );
            if exps.is_empty() {
                rec.build()
            } else {
                rec.field("explosions", HashOps::create_list(exps)).build()
            }
        }
        id_777::NOTE_BLOCK_SOUND => {
            HashOps::create_string(&normalize_ident(&r.string(32767).ok()?))
        }
        id_777::BASE_COLOR => pick_str(&DYE, r.varint().ok()?)?,
        id_777::BLOCK_STATE => {
            let n = r.count(r.remaining()).ok()?;
            let mut entries = Vec::with_capacity(n.min(16));
            for _ in 0..n {
                let k = r.string(32767).ok()?;
                let v = r.string(32767).ok()?;
                entries.push((HashOps::create_string(&k), HashOps::create_string(&v)));
            }
            HashOps::create_map(entries)
        }
        id_777::POTION_CONTENTS => {
            // Only compute exact hash when there is no numeric potion/effect holder requiring
            // a 777 reverse name map.
            if r.bool().ok()? {
                return None;
            }
            let color = if r.bool().ok()? {
                Some(HashOps::create_int(r.i32().ok()?))
            } else {
                None
            };
            let eff_count = r.count(r.remaining()).ok()?;
            if eff_count > 0 {
                return None;
            }
            let custom_name = if r.bool().ok()? {
                Some(HashOps::create_string(&r.string(32767).ok()?))
            } else {
                None
            };
            RecordHash::new()
                .optional("custom_color", color)
                .optional("custom_name", custom_name)
                .build()
        }
        _ => return None,
    };
    if r.remaining() != 0 {
        return None;
    }
    Some(code)
}

fn read_vec<T, F>(r: &mut Reader<'_>, mut f: F) -> WireResult<Vec<T>>
where
    F: FnMut(&mut Reader<'_>) -> WireResult<T>,
{
    let n = r.count(r.remaining())?;
    let mut out = Vec::with_capacity(n.min(32));
    for _ in 0..n {
        out.push(f(r)?);
    }
    Ok(out)
}

fn read_opt_ident(r: &mut Reader<'_>) -> Option<Option<String>> {
    if r.bool().ok()? {
        Some(Some(normalize_ident(&r.string(32767).ok()?)))
    } else {
        Some(None)
    }
}

fn read_sound_ident(r: &mut Reader<'_>) -> Option<String> {
    match r.varint().ok()? {
        0 => {
            let name = normalize_ident(&r.string(32767).ok()?);
            let has_range = r.bool().ok()?;
            if has_range {
                // Non-default fixed_range hashes as a compound record rather than an ident string.
                return None;
            }
            Some(name)
        }
        holder if holder > 0 => {
            let id_777 = holder - 1;
            let equip_generic = vanilla_sound_name_to_777("minecraft:item.armor.equip_generic")?;
            if id_777 == equip_generic {
                return Some("minecraft:item.armor.equip_generic".to_owned());
            }
            let shears_snip = vanilla_sound_name_to_777("minecraft:item.shears.snip")?;
            if id_777 == shears_snip {
                return Some("minecraft:item.shears.snip".to_owned());
            }
            None
        }
        _ => None,
    }
}

fn hash_firework_explosion(r: &mut Reader<'_>) -> Option<HashCode> {
    let shape = pick_str(&SHAPE, r.varint().ok()?)?;
    let colors = read_vec(r, |r| r.i32()).ok()?;
    let fades = read_vec(r, |r| r.i32()).ok()?;
    let has_trail = r.bool().ok()?;
    let has_twinkle = r.bool().ok()?;
    let rec = RecordHash::new().field("shape", shape);
    let rec = if colors.is_empty() {
        rec
    } else {
        rec.field(
            "colors",
            HashOps::create_list(colors.into_iter().map(HashOps::create_int)),
        )
    };
    let rec = if fades.is_empty() {
        rec
    } else {
        rec.field(
            "fade_colors",
            HashOps::create_list(fades.into_iter().map(HashOps::create_int)),
        )
    };
    let rec = or_default(
        rec,
        "has_trail",
        has_trail,
        false,
        HashOps::create_boolean(has_trail),
    );
    Some(
        or_default(
            rec,
            "has_twinkle",
            has_twinkle,
            false,
            HashOps::create_boolean(has_twinkle),
        )
        .build(),
    )
}

fn unpack_block_pos(packed: i64) -> (i32, i32, i32) {
    let x = (packed >> 38) as i32;
    let y = (packed << 52 >> 52) as i32;
    let z = (packed << 26 >> 38) as i32;
    (x, y, z)
}

fn component_777_name(id: i32) -> Option<&'static str> {
    match id {
        id_777::CUSTOM_DATA => Some("minecraft:custom_data"),
        id_777::MAX_STACK_SIZE => Some("minecraft:max_stack_size"),
        id_777::MAX_DAMAGE => Some("minecraft:max_damage"),
        id_777::DAMAGE => Some("minecraft:damage"),
        id_777::UNBREAKABLE => Some("minecraft:unbreakable"),
        id_777::CUSTOM_NAME => Some("minecraft:custom_name"),
        id_777::ITEM_NAME => Some("minecraft:item_name"),
        id_777::LORE => Some("minecraft:lore"),
        id_777::RARITY => Some("minecraft:rarity"),
        id_777::ENCHANTMENTS => Some("minecraft:enchantments"),
        id_777::CAN_PLACE_ON => Some("minecraft:can_place_on"),
        id_777::CAN_BREAK => Some("minecraft:can_break"),
        id_777::ATTRIBUTE_MODIFIERS => Some("minecraft:attribute_modifiers"),
        id_777::CUSTOM_MODEL_DATA => Some("minecraft:custom_model_data"),
        id_777::TOOLTIP_DISPLAY => Some("minecraft:tooltip_display"),
        id_777::REPAIR_COST => Some("minecraft:repair_cost"),
        id_777::ENCHANTMENT_GLINT_OVERRIDE => Some("minecraft:enchantment_glint_override"),
        id_777::INTANGIBLE_PROJECTILE => Some("minecraft:intangible_projectile"),
        id_777::FOOD => Some("minecraft:food"),
        id_777::CONSUMABLE => Some("minecraft:consumable"),
        id_777::USE_REMAINDER => Some("minecraft:use_remainder"),
        id_777::DAMAGE_RESISTANT => Some("minecraft:damage_resistant"),
        id_777::TOOL => Some("minecraft:tool"),
        id_777::EQUIPPABLE => Some("minecraft:equippable"),
        id_777::STORED_ENCHANTMENTS => Some("minecraft:stored_enchantments"),
        id_777::DYED_COLOR => Some("minecraft:dyed_color"),
        id_777::MAP_ID => Some("minecraft:map_id"),
        id_777::MAP_DECORATIONS => Some("minecraft:map_decorations"),
        id_777::CHARGED_PROJECTILES => Some("minecraft:charged_projectiles"),
        id_777::BUNDLE_CONTENTS => Some("minecraft:bundle_contents"),
        id_777::POTION_CONTENTS => Some("minecraft:potion_contents"),
        id_777::SUSPICIOUS_STEW_EFFECTS => Some("minecraft:suspicious_stew_effects"),
        id_777::WRITABLE_BOOK_CONTENT => Some("minecraft:writable_book_content"),
        id_777::WRITTEN_BOOK_CONTENT => Some("minecraft:written_book_content"),
        id_777::TRIM => Some("minecraft:trim"),
        id_777::DEBUG_STICK_STATE => Some("minecraft:debug_stick_state"),
        id_777::ENTITY_DATA => Some("minecraft:entity_data"),
        id_777::BUCKET_ENTITY_DATA => Some("minecraft:bucket_entity_data"),
        id_777::BLOCK_ENTITY_DATA => Some("minecraft:block_entity_data"),
        id_777::INSTRUMENT => Some("minecraft:instrument"),
        id_777::OMINOUS_BOTTLE_AMPLIFIER => Some("minecraft:ominous_bottle_amplifier"),
        id_777::JUKEBOX_PLAYABLE => Some("minecraft:jukebox_playable"),
        id_777::RECIPES => Some("minecraft:recipes"),
        id_777::LODESTONE_TRACKER => Some("minecraft:lodestone_tracker"),
        id_777::FIREWORK_EXPLOSION => Some("minecraft:firework_explosion"),
        id_777::FIREWORKS => Some("minecraft:fireworks"),
        id_777::PROFILE => Some("minecraft:profile"),
        id_777::NOTE_BLOCK_SOUND => Some("minecraft:note_block_sound"),
        id_777::BANNER_PATTERNS => Some("minecraft:banner_patterns"),
        id_777::BASE_COLOR => Some("minecraft:base_color"),
        id_777::POT_DECORATIONS => Some("minecraft:pot_decorations"),
        id_777::CONTAINER => Some("minecraft:container"),
        id_777::BLOCK_STATE => Some("minecraft:block_state"),
        id_777::BEES => Some("minecraft:bees"),
        id_777::LOCK => Some("minecraft:lock"),
        id_777::CONTAINER_LOOT => Some("minecraft:container_loot"),
        id_777::TROPICAL_FISH_PATTERN => Some("minecraft:tropical_fish_pattern"),
        id_777::PAINTING_VARIANT => Some("minecraft:painting_variant"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::Writer;

    #[test]
    fn crc32c_and_hash_ops_match_sunrise_vectors() {
        assert_eq!(
            Hasher::default().bytes(b"123456789").hash().0,
            0xE306_9283
        );
        assert_eq!(HashOps::create_int(1), Hasher::default().bytes(&[8, 1, 0, 0, 0]).hash());
        assert_eq!(HashOps::create_boolean(false), Hasher::default().bytes(&[13, 0]).hash());
        assert_eq!(HashOps::empty_map(), Hasher::default().bytes(&[2, 3]).hash());
    }

    #[test]
    fn fingerprints_food_and_equippable_matching_sunrise_raw_vectors() {
        let remap = RemapTable::new();
        // raw.rs:783 ("food", 23, "044020000001", 1478675052)
        let mut fw = Writer::new();
        fw.varint(4);
        fw.f32(2.5);
        fw.bool(true);
        let fp = fingerprint_777_patch(&[(id_777::FOOD, fw.data)], &[], &remap);
        assert_eq!(fp.added, vec![(id_777::FOOD, Some(1_478_675_052))]);

        // raw.rs:821 ("equippable", 32, "00470000000101010000a80b", -352294351)
        let mut ew = Writer::new();
        ew.varint(0); // mainhand
        ew.varint(vanilla_sound_name_to_777("minecraft:item.armor.equip_generic").unwrap() + 1);
        ew.bool(false);
        ew.bool(false);
        ew.bool(false);
        ew.bool(true);
        ew.bool(true);
        ew.bool(true);
        ew.bool(false);
        ew.bool(false);
        ew.varint(vanilla_sound_name_to_777("minecraft:item.shears.snip").unwrap() + 1);
        let efp = fingerprint_777_patch(&[(id_777::EQUIPPABLE, ew.data)], &[], &remap);
        assert_eq!(efp.added, vec![(id_777::EQUIPPABLE, Some(-352_294_351))]);
    }
}
