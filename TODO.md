# Protocol & Gameplay Implementation TODO (`767` ↔ `777`)

Comprehensive implementation roadmap for bridging **Minecraft 1.21.1 / NeoForge 21.1.x (protocol `767`)** ↔ **Sunrise 26.3 (protocol `777`)**.

- **Audit baseline:** `sunrise-neoforge-bridge` @ `2170976`, `sunrise-org/sunrise` @ `ada3964`, MC 1.21.1 (`767`) `protocol.json`.
- **Agent execution guidelines:**
  - Implement in phase order below (later phases depend on Phase 1 codecs and state tracking).
  - Add unit tests (round-trip / wire-byte tests) for every new codec and packet translator, and run `cargo test` after each phase.
  - Keep changes scoped cleanly per phase/PR; do not rely on raw passthroughs where field widths, NBT schemas, or registry IDs differ between `767` and `777`.

---

## Phase 1 — Core Wire Primitives, Quick Bug Fixes & State Machine

### Quick Bug Fixes (`src/translate/play.rs`, `src/proxy.rs`)
- [x] **[P0] Fix `SET_SIMULATION_DISTANCE` wrong 767 packet ID** (`0x62 → 0x71`, S2C) — `src/translate/play.rs:60, 618-621`
  - Change `s2c_767::SET_SIMULATION_DISTANCE` from `0x63` to `0x62` (`0x63` is `set_title_subtitle`, which currently misroutes anonymous NBT into a `VarInt` distance packet).
  - Route `0x63` to `SET_SUBTITLE_TEXT` (`0x63 → 0x73`, with `TextComponent` translation).
- [x] **[P0] Fix `TELEPORT_ENTITY` signed pitch bug** (`0x70 → 0x80`, S2C) — `src/translate/play.rs:1232-1255`
  - Change `r.u8()?` to `r.i8()?` for `yaw` and `pitch` at lines `1238-1239` so negative pitches (looking upward) convert to `-90°..0°` instead of `180°..360°`.
- [x] **[P1] Fix type-width mismatches on raw passthroughs** — `src/translate/play.rs:239-242, 626-629, 642-653, 694-697`
  - `CONTAINER_CLOSE` (`0x12 → 0x11` S2C / `0x0F ← 0x13` C2S): convert `u8 ↔ VarInt` (breaks for `window_id >= 128`).
  - `CONTAINER_SET_DATA` (`0x14 → 0x13`, S2C): widen `window_id: u8 → VarInt` before `(property: i16, value: i16)`.
  - `SET_HELD_SLOT` (`0x53 → 0x6B`, S2C): widen `slot: i8 → VarInt`.
  - `CHANGE_DIFFICULTY` (`0x0B → 0x0A`, S2C): widen `difficulty: u8 → VarInt` before `locked: bool`.
  - `OPEN_SIGN_EDITOR` (`0x34 → 0x3D`, S2C): normalize `is_front: bool → SignSide VarInt (0 | 1)`.
- [x] **[P0] Harden `proxy.rs` error handling & mutex safety** — `src/proxy.rs:130-131, 177-359`
  - Stop tearing down the entire session silently on a single non-fatal packet translation error (`proxy.rs:193-201, 288-296`); log and skip recoverable packet errors or emit a Play/Config `Disconnect` packet before closing.
  - Replace `.unwrap()` on mutex locks (`proxy.rs:177-359`) with poisoned-lock recovery.
  - Review the 60s `ReadTimeout` (`proxy.rs:130-131`) so idle/paused sessions don't unexpectedly drop.

### Session & Dimension Lifecycle (`src/translate/mod.rs`, `src/translate/play.rs`, `src/neoforge.rs`)
- [x] **[P0] Split `ProtocolState` for `StartConfiguration` reconfiguration** (`0x69 → 0x78` S2C / `0x0C ← 0x10` C2S) — `src/translate/play.rs:234-238, 561-565`, `src/translate/mod.rs:181-188, 219-224`
  - Split `ctx.state` into `s2c_state` and `c2s_state`: S2C transitions on `START_CONFIGURATION`, C2S transitions only on `CONFIGURATION_ACKNOWLEDGED` so in-flight C2S Play packets aren't misrouted to `configuration::translate_c2s`.
  - Reset `negotiator.split_buf` / `split_active` on reconfiguration and resolve the `sunrise:payloads` `Idle` vs `AwaitingOffer` race (`mod.rs:181-188` vs `220-222`).
- [x] **[P0] Dynamic `section_count` & `sea_level` on `LOGIN` / `RESPAWN`** (`0x2B → 0x32`, `0x47 → 0x54`, S2C) — `src/translate/mod.rs:130-131, 157`, `src/translate/play.rs:403-412, 751, 900-908`
  - Parse `height` (and `min_y`) per `minecraft:dimension_type` entry during Configuration `REGISTRY_DATA`.
  - Update `ctx.section_count = height / 16` on `LOGIN` and `RESPAWN` (fixes silent truncation of chunks in modded dimensions with `>24` sections) and reset dimension-scoped state on `RESPAWN`.
  - Use dimension-appropriate `sea_level` (instead of hardcoded `63` at `play.rs:751`).

### Core Reusable Wire Codecs (Unblocks Phases 2–5)
- [x] **[P2 → Prerequisite] Implement `TextComponent` NBT rewriter (`767 → 777`)** — new module (e.g., `src/translate/text.rs`)
  - Recursively rewrite NBT `TextComponent` tags for Sunrise's strict `TrustedComponent` decoder (`sunrise-protocol/src/buf.rs:577-600`):
    - `clickEvent` → `click_event`: `open_url` (`value` → `url`), `run_command`/`suggest_command` (`value` → `command`), `change_page` (`value: String` → `page: i32 >= 1`), `copy_to_clipboard` (keeps `value`), drop unsupported `open_file`.
    - `hoverEvent` → `hover_event`: `show_text` (`contents` → `value`), `show_item` (flatten `contents` to `id`, `count`, `components`), `show_entity` (flatten `contents`, rename `type` → `id`, `id` → `uuid`, keep optional `name`).
    - Coerce stringified booleans (`"true"`/`"false"`) to NBT `Byte` (`0`/`1`).
  - Wire into `DISCONNECT` (Config & Play), `SYSTEM_CHAT` (`0x6C → 0x7C`), `SET_ACTION_BAR_TEXT` (`0x4C → 0x59`), `TAB_LIST` (`0x6D → 0x7D`), and all new packets below.
- [x] **[P0 → Prerequisite] Implement full `ItemStack` / `DataComponentPatch` codec (`767 ↔ 777`)** — new module (e.g., `src/translate/item.rs`)
  - Replace the destructive `r.take_rest()` drain in `translate_slot_767_to_777` (`src/translate/play.rs:1312-1351`) with a complete 767 component reader + 777 writer (57 IDs `0..=56` in 767 → 122 IDs `0..=121` in 777, `sunrise-world/src/component_value/component.rs:4-125`).
  - Key ID shifts (`767 → 777`): `0..=4` unchanged; `custom_name 5→6`, `item_name 6→9`, `lore 7→11`, `rarity 8→12`, `enchantments 9→13`, `can_place_on 10→14`, `can_break 11→15`, `attribute_modifiers 12→16`, `custom_model_data 13→17`, `repair_cost 16→19`, `creative_slot_lock 17→20`, `enchantment_glint_override 18→21`, `intangible_projectile 19→22`, `food 20→23`, `tool 22→28`, `stored_enchantments 23→45`, `dyed_color 24→47`, `charged_projectiles 29→51`, `bundle_contents 30→52`, `potion_contents 31→53`, `suspicious_stew_effects 32→55`, `writable_book_content 33→56`, `written_book_content 34→57`, `trim 35→58`, `entity_data 37→60`, `bucket_entity_data 38→61`, `block_entity_data 39→62`, `profile 47→72`, `note_block_sound 48→73`, `banner_patterns 49→74`, `base_color 50→75`, `pot_decorations 51→76`, `container 52→77`, `block_state 53→78`, `bees 54→79`, `lock 55→81`, `container_loot 56→82`.
  - Removed/replaced: `14` `hide_additional_tooltip` & `15` `hide_tooltip` → `18` `tooltip_display`; `21` `fire_resistant` → `27` `damage_resistant`; `25` `map_color` dropped.
  - Per-component wire breaks:
    - `unbreakable`: `bool` → `Unit` (0 bytes)
    - `dyed_color`, `enchantments`, `stored_enchantments`, `trim`: drop trailing `show_in_tooltip: bool` (fold into `tooltip_display`)
    - `custom_model_data`: `VarInt` → `floats, flags, strings, colors` lists
    - `attribute_modifiers`: drop `showTooltip: bool`, add per-modifier `display` tag (`0|1|2+NBT`)
    - `food`: keep `(nutrition, saturation, can_always_eat)` in `food` (`23`), split eat time/effects/remainder into `consumable` (`24`) / `use_remainder` (`25`)
    - `tool`: append `can_destroy_blocks_in_creative: bool`
    - `charged_projectiles`, `bundle_contents`, `container`: `List<Slot>` (`count, item, patch`) → `List<ItemStackTemplate>` (`item, count, patch`)
    - `profile`: adapt to 777 partial/resolved tag + `SkinPatch`
    - `custom_name` / `lore` / `written_book_content`: run through `TextComponent` rewriter.

---

## Phase 2 — Core Survival Loop (Inventory, Containers, Combat, Sneaking)

- [x] **[P0] Upgrade `CONTAINER_SET_CONTENT` (`0x13 → 0x12`, S2C) & `CONTAINER_SET_SLOT` (`0x15 → 0x14`, S2C)** — `src/translate/play.rs:442-455, 1263-1351`
  - Use the new `DataComponentPatch` codec so items preserve enchantments, durability, custom names, potions, and never wipe subsequent slots to air.
  - Populate a per-container shadow cache (`container_id -> Vec<Raw767Slot>` + `carried_item`) for C2S `HashedSlot` resolution.
- [x] **[P0] Implement `CONTAINER_CLICK` (`0x0E ← 0x12`, C2S)** — `src/translate/play.rs:315`
  - Narrow `container: VarInt → u8`.
  - Translate 777 `HashedSlot` entries in `changed_slots` and `carried_item` back to full 767 `Slot`s using the shadow cache (falling back to reverse-remapped `item_id + count` with empty patch if uncached).
- [x] **[P0] Implement `OPEN_SCREEN` (`0x33 → 0x3C`, S2C)** — `src/translate/play.rs:702`
  - Remap `menu: VarInt` (`767 → 777` `MenuType` table) and rewrite `title` via `TextComponent`.
- [x] **[P0] Implement `INTERACT` (`0x16 ← 0x1A`, C2S), `ATTACK` (777-split) & `SWING` (`0x36 ← 0x3A`, C2S)** — `src/translate/play.rs:315`
  - Map 777 attack/interact packets to 767 `use_entity` (`0x16`: `entity_id, type (0/1/2), [x,y,z], [hand], sneaking`) and 777 `SWING` to 767 `arm_animation` (`0x36`: `hand: VarInt`).
- [x] **[P0] Implement `PLAYER_INPUT` (`0x26 ← 0x2B`, C2S) & bounds-check `PLAYER_COMMAND` (`0x25 ← 0x2A`, C2S)** — `src/translate/play.rs:312-314, 348-358`
  - Track `last_shift` in `ConnectionTranslator`; emit 767 `PLAYER_COMMAND` `0` (`PRESS_SHIFT_KEY`) / `1` (`RELEASE_SHIFT_KEY`) whenever bit 5 (`shift`) toggles in `PLAYER_INPUT`, and emit 767 `steer_vehicle` (`0x26`) while mounted.
  - Bounds-check `action_777` (`0..=6`) in `translate_player_command_777_to_767`.

---

## Phase 3 — Multiplayer Visibility, Entity Metadata & World/Block Entities

- [x] **[P0] Implement `PLAYER_INFO_UPDATE` (`0x3E → 0x47`, S2C) & `PLAYER_INFO_REMOVE` (`0x3D → 0x46`, S2C)** — `src/translate/play.rs:702`
  - Forward `PLAYER_INFO_REMOVE` (`List<Uuid>`).
  - Translate `PLAYER_INFO_UPDATE`: convert `UPDATE_LISTED` (`VarInt → bool`), preserve actions `0x01..0x20`, and rewrite `display_name` `TextComponent`s (`sunrise-protocol/src/packets/play/players.rs:108-198`).
- [x] **[P0] Implement `PLAYER_CHAT` (`0x39 → 0x42`, S2C) & `DISGUISED_CHAT` (`0x1E → 0x21`, S2C)** — `src/translate/play.rs:702`
  - Prepend `global_index: VarInt` (monotonic counter) to `PLAYER_CHAT` (`players.rs:70-82`) and translate `TextComponent`s in both packets.
- [x] **[P0] Implement `SET_ENTITY_DATA` (`0x58 → 0x65`, S2C)** — `src/translate/play.rs:702`
  - Track `entity_id → entity_type` on `ADD_ENTITY` (clean up on `REMOVE_ENTITIES` / `RESPAWN`).
  - Remap serializer IDs (`767` `0..=30` → `777` `0..=43`, `sunrise-protocol/src/entity_data.rs:445-490`): `0..=15` unchanged; `16` `compound_tag` removed (shifts `17..=22` down by `-1`: `particle 17→16`, `particles 18→17`, `villager_data 19→18`, `opt_uint 20→19`, `pose 21→20`, `cat_variant 22→21`; `wolf_variant 23→25`, `frog_variant 24→27`, `opt_global_pos 25→33`, `painting_variant 26→34`, `sniffer_state 27→35`, `armadillo_state 28→36`, `vector3 29→39`, `quaternion 30→40`).
  - Remap class-specific data indices (`sunrise-sim/src/store/classes_generated.rs`):
    - `AgeableMob` subclasses: `+1` shift at index `>= 17` (`17: age_locked` inserted).
    - `Player` (`AvatarC`/`PlayerC`): `main_hand` (`Byte` → serializer `42: HUMANOID_ARM`), shoulder parrots `19`/`20` (`CompoundTag` → drop or convert to `19: OPTIONAL_UNSIGNED_INT`).
  - Translate embedded `ItemStack` (serializer `7`), `BlockState`/`OptBlockState` (`14`/`15`), `Component`/`OptComponent` (`5`/`6`), and `Particle`/`Particles` (`16`/`17`).
- [x] **[P1] Implement `SET_EQUIPMENT` (`0x5B → 0x68`, S2C)** — `src/translate/play.rs:702`
  - Loop `(slot_byte: i8, item: Slot)` until `(slot_byte & 0x80) == 0`; slots `0..=6` map 1:1 (`sunrise-core/src/equipment_slot.rs:3-12`); translate each `Slot` via `DataComponentPatch`.
- [x] **[P2] Remap `block_entity_type` in `LEVEL_CHUNK_WITH_LIGHT` (`0x27 → 0x2E`) & implement `BLOCK_ENTITY_DATA` (`0x07 → 0x06`, S2C)** — `src/translate/play.rs:702, 840-848`
  - Remap `block_entity_type` IDs (`sunrise-world/src/block_entity_types.rs:4-54`): `0..=9` unchanged; `10..=37` shifted `+1` (`10: creaking_heart` inserted); `38..=42` shifted `+2` (`39: shelf` inserted).
  - Translate embedded NBT `TextComponent`s (sign `front_text`/`back_text`) and item `components` where present.
- [x] **[P2] Remap block/state IDs in `BLOCK_EVENT`, `LEVEL_EVENT` & `ADD_ENTITY`** — `src/translate/play.rs:662-669, 1076-1110`
  - `BLOCK_EVENT` (`0x08 → 0x07`): remap `block: VarInt`.
  - `LEVEL_EVENT` (`0x28 → 0x2F`): remap `data: i32` via `remap_block_state` when `event == 2001` (block break particles).
  - `ADD_ENTITY` (`0x01 → 0x01`): remap `data: VarInt` via `remap_block_state` when `entity_type == falling_block`.

---

## Phase 4 — Secondary Gameplay & Modded Registry Completeness

### Gameplay Systems
- [x] **[P1] Status effects & attributes**: `UPDATE_MOB_EFFECT` (`0x76 → 0x86`, S2C), `REMOVE_MOB_EFFECT` (`0x43 → 0x4F`, S2C), `UPDATE_ATTRIBUTES` (`0x75 → 0x85`, S2C) — remap `mob_effect` and `attribute` numeric IDs.
- [x] **[P1] Mounts & vehicles**: `SET_PASSENGERS` (`0x61 → 0x6F`, S2C), `MOVE_VEHICLE` (`0x31 → 0x3A` S2C / `0x1E ← 0x22` C2S), `PADDLE_BOAT` (`0x22 ← 0x27`, C2S), `MOUNT_SCREEN_OPEN` (`0x23 → 0x2A`, S2C — widen `window_id: u8 → VarInt` & verify `slotCount` vs `columns`).
- [x] **[P1] Villager trading**: `MERCHANT_OFFERS` (`0x2D → 0x35`, S2C — widen `window_id` + translate `ItemCost`/`ItemStack`) & `SELECT_TRADE` (`0x2E ← 0x35`, C2S).
- [x] **[P1] Crafting / Anvil / Enchanting / Beacon / Creative / Pick-block (C2S)**: `CONTAINER_BUTTON_CLICK` (`0x0D ← 0x11`, narrow `VarInt → i8`), `RENAME_ITEM` (`0x2B ← 0x32`), `SET_BEACON` (`0x30 ← 0x37`, remap `mob_effect`), `PLACE_RECIPE` (`0x21 ← 0x26`), `SET_CREATIVE_MODE_SLOT` (`0x32 ← 0x39`, unwrap 777 `DelimitedSlot` → 767 `Slot`), `PICK_ITEM_FROM_BLOCK`/`ENTITY`.
- [x] **[P1] Signs & books**: `SIGN_UPDATE` (`0x35 ← 0x39`, C2S), `EDIT_BOOK` (`0x11 ← 0x15`, C2S), `OPEN_BOOK` (`0x32 → 0x3B`, S2C).
- [x] **[P1] Commands, recipes, cooldowns & combat kill**: `COMMANDS` (`0x11 → 0x10`, S2C), `COMMAND_SUGGESTIONS` (`0x10 → 0x0F`, S2C), `COOLDOWN` (`0x17 → 0x16`, S2C: `item_id: VarInt` → `cooldown_group: Ident`), `PLAYER_COMBAT_KILL` (`0x3C → 0x45`, S2C), `RECIPE_BOOK_*` (`0x41 → 0x4B..0x4D`, S2C).

### Registry Remapping & NeoForge Play Payloads
- [x] **[P3] Fix `remap_item` & `remap_entity` name-based lookup** — `src/remap.rs:100-108, 123-131`
  - When `neoforge:frozen_registry` is populated, look up vanilla items/entities by `res_id` name instead of raw 767 numeric ID so shifted vanilla IDs don't map to the wrong 26.3 entry.
  - Log `parse_frozen_registry_snapshot` errors instead of `let _ = ...` (`src/neoforge.rs:230-235`).
- [x] **[P3] Populate `block_state_ids` for modded block states** — `src/remap.rs:57-60, 79-96`, `src/neoforge.rs:470`
  - `block_registry_ids` is stored but never read, and `record_block_state` is `#[allow(dead_code)]`, causing all modded block states `>26683` to fall through as `"unknown:block_state_{id}"` and bypass namespace-specific addon mappers.
- [x] **[P3] Remap numeric IDs in `UPDATE_TAGS`** (`0x0D → 0x0E` Config S2C; `0x78 → 0x88` Play S2C) — `src/translate/configuration.rs:343-346`, `src/translate/play.rs:702`
  - Remap `block`, `item`, `entity_type`, and `fluid` tag entry IDs `767 → 777` instead of raw passthrough.
- [x] **[P3] Harden `neoforge:split` & handle advertised NeoForge Play payloads** — `src/neoforge.rs:61-67, 273-321`, `src/translate/play.rs:460-506`
  - Enforce the 8 MiB `max_size` check on final fragments (`marker == 2`, `neoforge.rs:308-317`).
  - Bridge or safely handle `neoforge:advanced_open_screen`, `neoforge:advanced_add_entity`, `neoforge:advanced_container_set_data`, and `neoforge:sync_attachments` (currently advertised in `neoforge:register` then silently dropped).

---

## Phase 5 — Audio, Particles, Explosions & HUD Polish

- [ ] **[P2] Sounds**: `SOUND` (`0x68 → 0x77`, S2C), `SOUND_ENTITY` (`0x67 → 0x76`, S2C), `STOP_SOUND` (`0x6A → 0x79`, S2C) — remap `sound_event` registry IDs or rewrite to direct `SoundHolder(0, resource_id, None)`.
- [ ] **[P2] Particles**: `LEVEL_PARTICLES` (`0x29 → 0x30`, S2C) — implement `ParticleOptions` codec (`109 → 128` types; `dust` `4×f32 → i32+f32`, `dust_color_transition` `7×f32 → 2×i32+f32`, `entity_effect` `i32 → i32+f32`, `item` `Slot → ItemStackTemplate`, `block` state remap) + 777 `always_show`/randomization fields (`packets/play.rs:737-770`).
- [ ] **[P2] Explosions**: `EXPLODE` (`0x20 → 0x24`, S2C) — translate 767 explosion packet into 777's rewritten `{ center, radius, block_count, knockback, particle, sound, block_particles }` layout (`packets/play.rs:785-840`).
- [ ] **[P2] HUD & world feedback**: `DAMAGE_EVENT` (`0x1A → 0x19`), `BOSS_EVENT` (`0x0A → 0x09`), `SET_TITLE_TEXT` (`0x65 → 0x75`), `SET_SUBTITLE_TEXT` (`0x63 → 0x73`), `SET_TITLES_ANIMATION` (`0x66 → 0x76`), `CLEAR_TITLES` (`0x0F → 0x0E`), `MAP_ITEM_DATA` (`0x2C → 0x34`), `SPAWN_ENTITY_EXPERIENCE_ORB` (`0x02 → ADD_ENTITY`), scoreboards/teams (`0x5E..0x60`), world border (`0x25`, `0x4D..0x51`), `UPDATE_ADVANCEMENTS` (`0x74 → 0x84`).
- [ ] **[P2] Chunk section `fluids_count`** — `src/translate/play.rs:905` — compute actual fluid-bearing state count instead of hardcoding `0` so waterlogged/fluid-only sections render and tick accurately.
