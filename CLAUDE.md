# pokeRandomizerWEB — Handover for Claude Code

Browser-based Pokémon ROM randomizer, written in Rust (compiled to WASM), aimed at
Nuzlocke players. Everything runs client-side: the ROM never leaves the browser, there
is no server. An open-source release is planned.

> **Status caveat:** sections 3–6 were checked against the code on 2026-12-26. If
> `git log` shows later work, re-check `core/src/` before trusting them.

---

## 1. Goals and positioning

- **Goal:** a genuinely useful tool. The project started as a way for the maintainer to
  learn Rust; since Dec 2026 Claude writes the code (see section 9).
- **What success means (maintainer's words, paraphrased):** setting up a Nuzlocke run is fast
  and trouble-free, with optional choices that make the run easier or harder. The old pain:
  generating several ROMs in a desktop randomizer (a run can end any moment, so the next ROM
  should be ready), cheating in Rare Candies, playing the intro again every time.
- **"Trouble-free"** means the ROM never breaks and nothing ruins a run except luck. A strong
  Pokémon on Route 1 or a brutal early trainer *is* Nuzlocke luck, so similar strength stays an
  optional, default-off choice. Catching nothing that learns Cut or Surf is luck as well.
  A disobedient Mew, a crash or a soft lock are bugs.
- **The finished product offers every feature for every supported version** (every game,
  language and revision). Other versions are part of the product, not an optional extra.
- `randomize.sh` (a TypeScript port of UPR-ZX, Gen 1–4, in-browser) already covers
  general-purpose randomizing. This project does **not** chase UPR feature parity. Its niche is
  **Nuzlocke-specific tooling** (see section 7).
- **Platforms:** GBA and DS games (Gen 3–5) first. GBC (Gen 1–2) comes last, but belongs in
  the finished product. 3DS (Gen 6–7) is undecided.
- **Current ROM scope:** Gen 1 and 2 (20 + 22 sections of `gen1/gen2_offsets.ini`; Korean
  Gold/Silver are placeholders in UPR-FVX that inherit Gold (U)'s offsets, so they aren't detected),
  Gen 3 (all 45 CRC32s of `gen3_offsets.ini`), Gen 4 (all 42 sections of
  `gen4_offsets.ini`: Diamond, Pearl, Platinum, HeartGold, SoulSilver) and Gen 5 (all 28 of
  `gen5_offsets.ini`: Black, White, Black 2, White 2). Gen 1, 2, 4 and 5 are built from
  UPR-FVX's layouts; since 2026-12-25 every randomizer and patch runs against the US ROMs of
  all generations (section 3, Tests), and one US ROM of each of their game pairs (Gen 3: all
  five) was played by script through the starter choice (section 6).
  The remaining gaps are in section 7.

## 2. Hard constraints

- No backend, no uploads, no telemetry. WASM + static frontend only.
- **Never commit ROM files** (`*.gba`, `*.nds`, ... are in `.gitignore`). ROMs live in a
  local `roms/` folder.
- **All code comments, docs, README, commit messages: English** (open-source plan).
- No magic numbers: use named constants (`gen3/constants.rs`).
- One module per generation (`gen3/`), one file per feature inside it (`wild_encounters.rs`,
  `starters.rs`, ...). Shared parsing lives outside (`ini/`, `rom_registry/`).
- Don't build abstractions ahead of need.

## 3. Repo layout

```
core/                           Rust crate (cdylib + rlib): wasm-bindgen, crc32fast, rand
  src/lib.rs                    WASM boundary: Options, randomize_rom, randomize_rom_batch,
                                rom_info; test ROM helper
  src/tables.rs                 encounter tables as species-field positions; every generation's
                                wild randomizer (randomize_tables, also unique wild Pokémon);
                                Area<P>: a table plus label, levels and rates for the spoiler log
  src/ips.rs                    IPS applier (UPR-FVX's roamer patches); checks every record first
  patches/roamers/*.ips         UPR-FVX roamer patches (FRLG U 1.0/1.1, Platinum, HGSS)
  src/species_pool.rs           SpeciesPool (uniform or similar strength), LEGENDARIES (Gen 1-5)
  src/bytes.rs                  read_u16/read_u32/write_u16, find_unique (pattern found once)
  src/gbc/                      Gen 1 and 2 randomizers; starter_text.rs (lab text, Gen 1 starter
                                Pokédex patch), text.rs (character tables), spoiler_log.rs,
                                save.rs (Gen 1/2 saves for the save tools)
  src/rom_registry/gbc.rs       GbcRomInfo from gen1/gen2_offsets.ini, header-based lookup
  src/nds/                      DS ROMs: header CRC, FNT/FAT, NARC members (narc::rebuild),
                                overlays, ARM9 (extend_arm9), BLZ, LZ10/LZ11 (lz.rs),
                                NdsRom::edit_narc (rebuild one NARC); save.rs: Gen 4/5
                                saves for the save tools;
                                pokemon.rs: Gen 4/5 species pool, scripted statics, trainer walk;
                                text.rs: Gen 4/5 message decryption and writing;
                                type_words.rs: starter texts' type words (HGSS, Gen 5);
                                spoiler_log.rs: the DS log
  src/gen4/                     Gen 4 randomizers (encounters.rs: DPPt/HGSS wild layouts as
                                labelled areas, roamers.rs, starter_scripts.rs: rival/tag
                                battle checks and the DPPt selection screen, pokedex_areas.rs,
                                spoiler_log.rs)
  src/gen5/                     Gen 5 randomizers (roamers.rs, pokedex_areas.rs, spoiler_log.rs)
  src/rom_registry/gen4.rs      Gen4RomInfo from gen4_offsets.ini, lookup by game code + version
  src/rom_registry/gen5.rs      Gen5RomInfo from gen5_offsets.ini, same lookup
  src/rom_registry/mod.rs       shared: DsStatic, DsRoamer, DsText, DS File<> parsing,
                                ini_number (strips // comments), friendly_name (GBC, DS)
  src/zip.rs                    ZipWriter (stored entries, handed out piece by piece)
  src/bps.rs                    BPS patch writer (SourceRead/TargetRead only)
  src/ini/mod.rs                split_section, parse_field, parse_hex_u32
  src/rom_registry/gen3.rs      RomInfo; parses the embedded gen3_offsets.ini once (OnceLock),
                                resolves CopyFrom, lookup_rom()
  src/gen3/mod.rs               HasSpecies, set_random, read_valid_species, read_legendary_ids
  src/gen3/base_stats.rs        find_base_stats_table, read_base_stat_totals
  src/gen3/constants.rs         START_ADDRESS, RARE_CANDY, MAX_PC_ITEM_QUANTITY
  src/gen3/wild_encounters.rs   header/info/slot parsing, encounter_tables
  src/gen3/starters.rs          randomize_starters (RSE), randomize_frlg_starters
  src/gen3/static_encounters.rs StaticEncounter, randomize_static_encounter(s)
  src/gen3/trainer_battles.rs   trainer table + Mossdeep Steven
  src/gen3/item_generator.rs    give_rare_candies (new-game PC item)
  src/gen3/obedience.rs         patch_mew_deoxys_obedience
  src/gen3/roamers.rs           Latios/Latias (RSE) and the beasts (FRLG)
  src/gen3/text.rs              Gen 3 text decoder (Western and Japanese, from pret charmap.txt)
  src/gen3/spoiler_log.rs       spoiler_log: starters, wild Pokémon per map, statics, trainers
  src/gen3/save.rs              Gen 3 .sav: sections, checksums, money, box fainted Pokémon
web/                            Vite + React + TypeScript frontend, imports web/src/pkg
tools/playtest/                 emulator scripts behind section 6's checks (README: setup, runs)
romentries/gen1..7_offsets.ini  offset data from UPR-FVX (license: section 8); gen1 to gen5 are used
romentries/texttables/          UPR-FVX character tables: Game Boy (gameboy_jpn + ExtraTableFile),
                                Generation4/5.tbl
roms/                           local only, gitignored
```

Build: in `web/`, `npm run dev` / `npm run build` first run
`wasm-pack build ../core --target web --out-dir ../web/src/pkg --out-name core`
(needs `wasm-pack` and the `wasm32-unknown-unknown` target).

Tests: `cargo test` in `core/`. Tests that need a real ROM are `#[ignore]` and load it with
`crate::read_test_rom(name)` (No-Intro file names: `EMERALD_U` and `test_roms` in `lib.rs`);
run them with `cargo test --release -- --include-ignored` when the US ROMs are in `roms/`.
`every_rom_in_the_folder_randomizes_cleanly` takes every ROM there (any name): all options and
rules, same seed → same ROM, still detected, nothing selected → unchanged; it writes vanilla and
seed-1 spoiler logs to `roms/logs/` for reading. Patches that skip silently (starter texts, the
selection screens, FRLG obedience/Kanto Dex, roamer patches) have their own real-ROM tests.
The forcing test in `lib.rs` writes `roms/forced-411.gba` for emulator checks.

Public WASM API:
- `randomize_rom(rom: Vec<u8>, seed: u64, options: Options) -> Result<Vec<u8>, JsValue>`.
  JS passes a `Uint8Array`, a **`BigInt`** seed and a fresh `Options` per call
  (`randomize_rom` takes ownership). An unknown ROM throws.
- `RomBatch::new(rom, options)`, then `add_rom(name, seed)` / `add_file(name, data)` per entry
  and `finish()`: a ZIP handed out piece by piece. `web/src/lib/wasm.ts` (`randomizeBatch`)
  appends each piece to a growing Blob, so a batch never has to fit into wasm memory. ROMs are
  named `<base>-seed<seed>.<ext>` for consecutive seeds, each followed by a copy of the start
  save if given (named like the ROM, with the save's own extension: `.sav`, DeSmuME's `.dsv`); an `add_rom` entry is byte-identical to `randomize_rom` (tested). The
  user picks the count freely up to `maxRomCount` (ZIP under 1 GiB, at most 50: 50 for GBA).
  The frontend uses the batch whenever more than one ROM or a start save is chosen.
- `Options` fields: `randomize_wild_pokemon`, `randomize_starter`,
  `randomize_static_encounters`, `randomize_trainer_battles`, `ban_legendaries`,
  `similar_strength`, `unique_wild_pokemon`, `legendaries_stay_legendary`,
  `rare_candies_in_pc` (ROM patch for Gen 3: 999, Gen 1: 99; with a start save the frontend also
  writes them into that save, which covers Gen 2/4/5), `bps_patches`
  (`RomBatch` stores `<name>.bps` instead of the ROM), `spoiler_log` (every generation; only
  `RomBatch` adds the log, as `<rom name>.txt` right after its ROM). Defaults in `Options::new()` are mirrored by
  `ALL_OPTIONS` in `web/src/hooks/useRandomizerApp.ts`; `web/src/lib/wasm.ts` maps the
  camelCase fields.
- `rom_info(&[u8]) -> String` (display name or `"Unknown ROM"`).
- Save tools (`web/src/components/SaveTools.tsx`, independent of the loaded ROM):
  `read_save(bytes) -> SaveSummary { game, money, party, fainted }` and
  `edit_save(bytes, box_fainted, money: Option<u32>, rare_candies) -> Vec<u8>`, for every
  generation through the `SaveFile` trait in `lib.rs`, picked by file size (Game Boy under
  64 KB, Gen 3 under 512 KB, DS from 512 KB). The edited save downloads under its original
  name; bytes after the save data (emulator clock data, DeSmuME's `.dsv` footer) are kept.
  Rare Candies: a full stack in the PC items (Gen 1/2: 99, Gen 3: 999) or the Bag's Medicine
  pocket (Gen 4/5 have no PC items, 999). With the Rare Candy option and a start save,
  `useRandomizerApp` runs `edit_save(save, false, null, true)` once before the batch.

## 4. Pipeline and conventions

`prepare` (once per request): hash the ROM (CRC32) → `lookup_rom()` → `RomInfo` →
`read_valid_species()` → `SpeciesPool` (with base stat totals if `similar_strength`).
`randomize` (once per ROM): create **one** `StdRng::seed_from_u64(seed)` → pass the same
`&mut rng` through every enabled randomizer in this order: wild encounters, starters, static
encounters, trainers (then Mossdeep Steven) → roamers, Gen 2 Game Corner prizes and the Odd Egg (all under
the statics option, appended last so older categories keep their seeds) → fixed patches
(Mew/Deoxys obedience when wild, starters or statics are on; Rare Candies) → return the ROM.
Gen 1/2/4/5 follow the same order in their own `randomize`.

- Never re-seed per category or per map: that would give every map the same random pattern.
- Draw with `u32` ranges (`species_pool::draw`): a `usize` range samples a word of the
  platform's width, so the 32-bit WASM build and 64-bit native tests drew different ROMs for
  the same seed until 2026-12-25 (the shipped WASM output never changed).
  `known_seeds_keep_their_output` pins the values the WASM build gives.
- Same seed + same options must always produce the same ROM within one app version. The
  version lives in `core/Cargo.toml` only: `vite.config.ts` reads it for the header and the ZIP
  name, the spoiler log title says it (`env!("CARGO_PKG_VERSION")`). A change that moves seeds
  (a new ban, a new randomizer) bumps it.
- **Append new randomizers after the existing ones**, so existing categories keep their
  results for a given seed.
- Every randomizer picks through `SpeciesPool::pick(original, rng)` (or `pick_where` with an
  extra filter, used by unique wild Pokémon). Filters stack: legendary kind, then the extra
  filter, then similar strength; when a filter leaves nothing, it is dropped. With none of
  these options on, the draw is exactly the old `species[rng.gen_range(0..len)]` (tested).
  Species a table must never get (`Table::banned`: Gen 1 Marowak in Pokémon Tower and
  fishing, FRLG and Gen 4 Unown, the Unova species UPR keeps out of B2W2 Hidden Hollows) are no filter: it leaves that table's pool (`SpeciesPool::without`), so
  no fallback brings it back (until 2026-12-26 unique wild Pokémon could, as the last unused one).
- **Crash knowledge lives in UPR's setters**, not in its layouts: species bans
  (`getBannedForWildEncounters`, `getBannedForStaticPokemon`) and patches called from
  `setEncounters`/`setStaticPokemon`/`setStarters`. Porting a randomizer means porting those
  too; the three freezes of section 6's 2026-12-26 entry were missed by porting layouts only.
- `known_seeds_keep_their_output` pins the Emerald (U) output hash for four seeds, the last
  with unique wild Pokémon, similar strength and legendary swaps on. A pure refactor must keep it;
  an intended change updates it in the same commit (the Gen 3 roamers did, 2026-12-24; the
  `u32` draw on 2026-12-25 only moved the native values onto the WASM ones).
- Patches that change data the game needs return `Err` when the bytes aren't what the ini or
  the pattern promises. Cosmetic patches (starter texts, the Gen 1 starter Pokédex, selection
  screens) skip silently instead: a wrong name is only cosmetic, a wrong write is a bug.
- Unique wild Pokémon goes table by table, grass of every map first, then surfing, Rock Smash
  and fishing; inside one table each original species keeps one replacement, so the vanilla
  slot rates carry over. When the pool is used up, a new round starts.
- Randomizers change **species only**; levels, moves, held items and IVs stay. Patches that
  aren't random (Rare Candies) are separate options, shown under "Extras" in the UI.

## 5. Hard-won Gen-3 knowledge (expensive to rediscover)

- **Species values are internal Gen-3 indices, not National Dex numbers.**
  (Emerald Route 101 shows Poochyena/Zigzagoon/Wurmple as 261/263/265 in the Dex but
  286/288/290 in the ROM.)
- **Valid internal IDs are 1–251 and 277–411 (386 species).** 252–276 are empty placeholders
  between Celebi and Treecko; writing one shows a "?" Pokémon in-game. `read_valid_species`
  derives the list from the ROM's `PokedexOrder` table (one `u16` dex number per internal ID
  `1..=PokemonCount`, 0 for placeholders). Older notes saying "valid range 1..=386" were wrong.
- `LEGENDARIES` (`species_pool.rs`) holds **dex numbers**; the ban filters on the dex entry,
  then keeps the internal ID.
- **Pointers:** a pointer read from ROM data → file offset = `pointer - 0x08000000`.
  Offsets taken straight from `gen3_offsets.ini` (starters, statics, `PCPotionOffset`,
  `MossdeepStevenTeamOffset`) are **already file offsets**; do not subtract again.
- **Wild encounters (three linked structs):**
  - `WildPokemonHeader`, 20 bytes: `map_group u8`, `map_num u8`, 2 padding, then four `u32`
    pointers (land, water, rock smash, fishing). A null pointer means "none" → `Option`.
  - `WildPokemonInfo`, 8 bytes: `encounter_rate u8`, 3 padding, `u32` pointer to the slots.
  - `WildPokemon` slot, 4 bytes: `min_level u8`, `max_level u8`, `species u16` (little-endian).
  - Slot counts: land 12, water 5, rock smash 5, fishing 10.
  - The header array starts at the ini's `WildPokemon` offset and ends at `map_group == 0xFF`.
    Emerald (U): `0x552D48`. Route 101 is `group 0, num 16`.
- **Starters (RSE):** three consecutive `u16` at `StarterPokemon`, `+2`, `+4`.
  Emerald (U): `0x5B1DF8`. No text patching needed (name/type/category are read dynamically).
- **Starters (FRLG):** each Poké Ball has its own script. Relative to `StarterPokemon`, the
  balls' species sit at `+0`, `+515`, `+461`; 5 bytes after each one the script names the
  rival's pick, which is the next starter (`+5` → starter 2, `+520` → starter 3,
  `+466` → starter 1). The offset is odd because it points into script bytecode. Source:
  UPR-FVX `writeStarterBytes` / `Gen3Constants`. RomInfo tells the two apart via the ini's
  `Type=FRLG` (`is_frlg`).
- **FRLG starter text (`gen3/starter_text.rs`, UPR `writeEventText`):** Prof. Oak names each
  ball's starter in script text. `StarterText[]=[ball, map bank, map number, person (1-based),
  [pointer path], template]`: from the person's script pointer (`people + (person-1)*24 + 16`,
  people at map header → events `+4` → `+4`) read a pointer at each path step but the last; the
  text pointer sits at the last step. The template gets the name (from the ROM) and UPR's
  English type word (primary type, the secondary if the primary is Normal), wrapped at 36
  characters with a break after a sentence once a line is half full, `\n` for the second line
  and `\l` after it. `\v01` (the player's name) counts as 8 characters: then all six vanilla
  texts of FireRed/LeafGreen (U) come out byte for byte (tested); UPR counts 2. A longer text
  moves to the first run of 0x100 free bytes from `FreeSpace` (after 0x10 bytes), and every
  copy of the pointer within 500 bytes follows. Played in FireRed (U): all three balls name the
  new starter and type, with a 7-letter player name.
- **Static encounters:** one logical encounter has several species offsets (Rayquaza has 9;
  it appears in multiple scripted scenes). Draw once per encounter, write the same value at
  *all* offsets. The Emerald (U) list has 25 `StaticPokemon{}` lines.
- **Roamers (`gen3/roamers.rs`, UPR-FVX):** `RoamingPokemon{}` gives code offsets (a `u32`
  constant each) and script offsets (`u16`). Sapphire needs no patch; Ruby computes Latios as
  `0xCC << 1` in two functions (`FindMapsWithMon`, `CreateInitialRoamerMon`), Emerald in one,
  and both get a pc-relative constant instead (UPR `applyRubyRoamerPatch` /
  `applyEmeraldRoamerPatch`). Emerald's Southern Island statics (`StaticSouthernIslandOffsets`)
  take the roamer's species. FRLG use UPR's IPS files, which exist for the US 1.0/1.1 ROMs only;
  the other FRLG versions keep their beasts.
- **Trainers:** Emerald (U) `TrainerData=0x310030`, `TrainerEntrySize=40`, `TrainerCount=0x357`.
  Per entry: byte 0 is `poke_data_type`; `num_pokemon` at `entry_size - 8`; team pointer (u32,
  subtract the ROM base) at `entry_size - 4`. Entries are 40 bytes, but **32 in the Japanese
  ROMs** (Ruby/Sapphire/Emerald/FireRed/LeafGreen (J)), so never hard-code `+0x20`. Team blocks are 8 bytes if `poke_data_type & 1 == 0`, otherwise
  16 bytes; `level` at `+2`, `species u16` at `+4` in both. Entry 0 is a dummy with
  `num_pokemon == 0` and a null pointer (handled by `saturating_sub`). Custom moves stay
  when the species changes.
- **Mossdeep Steven (Emerald only):** his multi-battle team is not in the trainer table.
  `MossdeepStevenTeamOffset` → 3 entries of 20 bytes: `species u16`, IV, level, nature,
  6 EVs, 4 move `u16`s. Emerald (U): Metang/Skarmory/Aggron (internal 399/227/384), Lv 42–44.
- **Mew/Deoxys obedience (Emerald, FRLG):** the obedience routine makes both disobey unless
  they come from an event. Signature: `CD 21 49 00 88 42 ?? D0` (`movs r1,#0xCD; lsls r1,#1`
  = 410 Deoxys; `cmp r0,r1; beq`), and `97 28` (`cmp r0,#0x97`, Mew) at `+0x16`. Zeroing
  `+0` and `+0x16` makes both compare against species 0 (UPR-FVX does the same). Emerald (U):
  `0x45C70`. Ruby/Sapphire have no such check. Found by signature, so no per-ROM offsets;
  found once in FireRed/LeafGreen (U) as well (not played).
- **FRLG Kanto Dex evolution check:** without the National Dex, FRLG won't evolve into
  species above 151. The checks are `97 28 14 DD` (level-up: `cmp r0,#0x97; ble`) and
  `97 28 08 D9` (stones: `bls`); `patch_frlg_kanto_dex_evolutions` turns each into
  `C0 46 xx E0` (`nop; b` with the same offset), only if the pattern occurs exactly once
  (UPR-FVX's constants and rule). Both occur once in FireRed/LeafGreen (U) (not played).
- **FRLG wild Unown freezes the game** outside the Tanoby Ruins: `GenerateWildMon` takes the
  letter from `sUnownLetterSlots[mapNum - MONEAN_CHAMBER][slot]`, reads past the table, and
  rolls personalities until one has that "letter" (pokefirered `wild_encounter.c`). FRLG wild
  tables ban Unown (`gen3::constants::UNOWN`, as UPR does); vanilla FireRed with Route 1's
  grass set to Unown froze at the first encounter in mGBA. RSE have no Unown case.
- **Base stats (all Gen 3):** the ini has `PokemonStats` only for Ruby/Sapphire, so
  `find_base_stats_table` searches for Bulbasaur's entry (`2D 31 31 2D 41 41 0C 03 2D 40`:
  stats 45/49/49/45/65/65, Grass/Poison, catch rate 45, EXP 64); the table starts one 28-byte
  entry earlier (entry 0 is empty). Base stat total = sum of the first 6 bytes. Emerald (U):
  `0x3203CC`; Sapphire (U) `0x1FEBA8` matches its ini value. Similar strength: ±10 % of the
  original's total, widened by 5 % until at least 3 species qualify (UPR's approach).
- **Names for the spoiler log** (all read from the ROM, so they come in the ROM's language):
  - Species: the name table has no ini key for RS; it is found by its entry 0, which is
    `PokemonNameLength - 1` × `?` (`0xAC`) plus `0xFF` (Emerald (U) `0x3185C8`, Sapphire (U)
    `0x1F70FC`). Emerald/FRLG also point to it from `0x144`; RS don't.
  - Maps: `MapHeaders` (`gMapGroups`) → group table → map header; byte `0x14` is the map
    section ID. RSE: `MapLabels` are 8-byte region map entries with the name pointer at `+4`.
    FRLG: `MapLabels` are plain name pointers starting at section `0x58` (from UPR; the
    FireRed (U) log names its maps right).
  - Trainers: name at entry `+4` (`TrainerNameLength`), class ID at `+1` indexes
    `TrainerClassNames` (`TrainerClassNameLength` per entry). Japanese sections use
    `TableFile=gba_jpn` and shorter lengths.
  - Wild slot rates: land 20/20/10/10/10/10/5/5/4/4/1/1, water and Rock Smash 60/30/5/4/1,
    fishing slots 0–1 Old Rod 70/30, 2–4 Good Rod 60/20/20, 5–9 Super Rod 40/40/15/4/1.
- **Start save:** a save made before the starter choice works with every randomized ROM of the
  same game version, because the randomizers only change ROM data that is read after that point.
  Exception: the new-game PC items are copied into the save at new game, so they come from
  the save, not from the ROM's Rare Candy option.
- **Save files (`save.rs`, pret `save.c`):** two slots of 14 × 4 KB sectors at `0x0000` and
  `0xE000`; 3968 data bytes per sector, footer: section ID `u16` `0xFF4`, checksum `u16` `0xFF6`
  (sum of `u32` words, high + low half), signature `0x08012025` `0xFF8`, counter `u32` `0xFFC`.
  Sections are rotated, so look them up by ID: 0 SaveBlock2, 1–4 SaveBlock1, 5–13 PC storage.
  The game zeroes a sector before writing, so the checksum over all 3968 bytes equals the one
  over the real size. Game: SaveBlock2 `0xAC` is 0 for RS, 1 for FRLG, a random key in Emerald.
  SaveBlock1: party count `0x234` (FRLG `0x34`), party 4 bytes later (6 × 100 bytes), money
  right after the party (`0x490`, FRLG `0x290`), XORed with SaveBlock2 `0xAC` (Emerald) or
  `0xF20` (FRLG). PC storage: `currentBox`, then 14 × 30 box Pokémon of 80 bytes from offset 4
  (they can straddle sectors). A box Pokémon is the first 80 bytes of a party Pokémon; party HP
  is a `u16` at `+86`, the egg flag is bit 2 of byte `+19`. Checked on real Emerald saves
  (money 3000 before the starter); party editing is tested on synthetic saves only.
- **New-game PC items:** `PCPotionOffset` points at the PC item list: `item_id u16`,
  `quantity u16` slots ending with `{0, 0}`. Vanilla is Potion (13) × 1 in every Gen 3 game,
  so the patch returns `Err` for anything else. A PC slot holds up to 999. Checked on the five
  US ROMs; FireRed (U) in the emulator.
- **ini sections:** most language/revision sections use `CopyFrom` (e.g. `Ruby (E)` →
  `Ruby (U)`); `ini::resolve_copy_from` fills missing keys from the parent chain. As in UPR,
  list keys (`...{}`, `...[]`) are inherited only when the child sets their flag:
  `StaticPokemon{}`/`RoamingPokemon{}` need `CopyStaticPokemon` (Gen 3; DS roamers need
  `CopyRoamingPokemon`), `StarterText[]` needs `CopyStarterText`, and `IgnoreGameCornerStatics=1`
  drops `StaticPokemonGameCorner{}`. Plain keys are always inherited. Copying every list (the
  old behaviour) gave Korean Gold/Silver statics and the non-US FRLG the US roamer patch.
  `[Emerald (T-Eng)]` is a fan translation without its own `CRC32` and is skipped.
  Japanese sections have their own offset set, never derived from the U sections.
  Ruby/Sapphire have version-exclusive statics: copy what their sections actually list.
- Emerald (U) CRC32 is `0x1F1C08FB` (decimal 521931003).
- Source of truth for structures: UPR-FVX `Gen3RomHandler.java` / `Gen3Constants.java` and
  `gen3_offsets.ini`; for data cross-checks: `pret/pokeemerald`
  (`src/data/wild_encounters.json`, `include/constants/maps.h`).

## 5b. DS and Gen 4 knowledge (from UPR-FVX `Gen4RomHandler`, `NDSRom`; checked on the US ROMs, not played)

- **DS header:** game code `0x0C`, version `0x1E`, ARM9 offset/RAM/size `0x20/0x28/0x2C`, FNT
  `0x40/0x44`, FAT `0x48/0x4C`, ARM9 overlay table `0x50/0x54`, banner `0x68`, used ROM size
  `0x80`, CRC-16/MODBUS of `0x00..0x15E` at `0x15E` (`is_nds` relies on it). A grown file moves
  to the end of the ROM (FAT follows). A grown ARM9 shifts everything after it by a multiple of
  0x200 (`make_room`: header pointers and FAT follow).
- **Overlays:** 32-byte table entries; file ID at `+0x18`, compressed size (24 bits) and flag at
  `+0x1C`. Compressed (BLZ) only if flagged and the size matches the file. Written back plain
  with the flag cleared.
- **ARM9:** compressed if the footer's header-length byte (`len-5`) is 8..11. Written back BLZ
  compressed again with the original raw prefix kept raw (code before the self-decompression
  must stay raw); `compressed_static_end` (8 bytes before the NitroSDK magic `21 06 C0 DE DE C0
  06 21`) and the header size follow. `write_arm9` checks that the result decompresses in place.
- **Species:** National Dex numbers 1–493, no gaps. Base stats: `PokemonStats` NARC member per
  species, first 6 bytes. Legendaries: the Gen 3 list plus 480–493.
- **Wild, DPPt** (`WildPokemon` NARC, 424 bytes per map): u32 grass rate; 12 × (u32 level, u32
  species) from 4; 20 replacement slots (swarm, day/night, radar, GBA) at `100 + 4i (+24 from
  i=10)`, 0 when unused; 5 water sets of 44 bytes from 204 (surf, unused, old/good/super rod):
  u32 rate, 5 × (u32 levels, u32 species). `ExtraEncounters` NARC: Feebas (member 0, 1 species),
  honey trees (`HoneyTreeOffsets`, 6), Trophy Garden (8, 16), Great Marsh (9 and 10, 32), u32 each.
- **Wild, HGSS** (196 bytes per map): rates `0..6` (grass, surf, rock smash, 3 rods); grass levels
  8..20; morning/day/night species 12 × u16 at 20/44/68; radio 4 × u16 at 92; then 4-byte slots
  (min, max, u16 species) for surf 5, rock smash 2, rods 5 each from 100; swarms 2 × u16 at 188,
  night fishing at 192, fishing swarm at 194. `HeadbuttPokemon` NARC: 18 × (u16 species, level,
  max) from 4 (4-byte members have no trees, member 24 is unused). `BCCWilds`: 4 blocks of
  10 × 8 bytes at 0/80/160/240.
- **Starters:** DPPt: 3 × u16, 4 bytes apart, at `StarterPokemonOffset` in overlay
  `StarterPokemonOvlNumber`. HGSS: in the ARM9, 13 bytes before `03 03 1A 12 01 23 00 00`
  (must match once), 3 × u16 four apart; cries in the starter overlay after a 32-byte prefix.
- **Trainers:** `TrainerData` member i: flags at 0 (1 = moves, 2 = items), count at 3.
  `TrainerPokemon` member i: entries of 6 bytes (+2 item, +8 moves, +2 outside DP); species low
  9 bits at `+4`, forme above; written as a `u16`, which clears the old forme. Member 0 is empty.
- **Statics:** `StaticPokemon{}` / `StaticPokemonGameCorner{}` give `Species=[member:offset]` in
  the `Scripts` NARC (u16 each) and optionally `Forme=[...]` (u8, reset to 0); the line's
  comment is the name the spoiler log shows.
- **Platinum's Distortion World:** the field overlay (`FieldOvlNumber`) picks a wild battle's
  intro graphic by ground type through a jump table after `23 D8 49 18 79 44 C9 88 09 04 09 14
  8F 44`; ground 23 (Giratina's battle) takes case `0x3A`, which never sets the graphic, so any
  species but Giratina crashes there. With statics on, entry 23 becomes `0x30`, the grass case
  (UPR `patchDistortionWorldGroundCheck`). Checked in Platinum (U)'s table, not played.
- **Roamers (`gen4/roamers.rs`):** DP compute Cresselia as `0x7A << 2`; the patch writes a
  pc-relative constant (`RoamingPokemonFunctionStartOffset`). Platinum and HGSS apply UPR's IPS
  (`NewRoamerSubroutineTweak`) into an ARM9 grown by `Arm9PatchExtensionSize +
  Arm9RepointExtensionSize` after `TCMCopyingPrefix` (`extend_arm9`, UPR `extendARM9`); the
  patch expects exactly that layout. Platinum inherits DP's function key, so the ROM kind decides.
  Gender bytes in the scripts follow the new species (always-female species: 1).
- **Rival and tag battles (`gen4/starter_scripts.rs`, UPR `setStarters`):** the rival's team
  is chosen by script compares against the original starters (DPPt: magic, jump to a trainer
  battle `0xE5`/`0x28F`, Platinum also `0x125`; HGSS: magic, then a second compare after the
  jump); DPPt tag partners compare the same way. The DPPt selection screen derives species from
  the ball index; UPR's code change makes room for add/sub instructions that give the new ones.
- **Text (`nds/text.rs`):** message files in the `Text` NARC: u16 count and key; (offset,
  length) pairs XORed with `(key * 0x2FD) * (i + 1)`; characters XORed with a key starting at
  `0x91BD3 * (i + 1)` that steps by `0x493D`. `0xF100` starts 9-bit compressed text, `0xFFFE`
  a placeholder, `0xFFFF` ends. Spoiler log names: `PokemonNamesTextOffset`,
  `TrainerNamesTextOffset` (index = trainer), `TrainerClassesTextOffset`, `MapNamesTextOffset`;
  map headers in the ARM9 at `MapTableARM9Offset`, 24 bytes each (count from `MapTableFile`
  size / 16): name index at 18, wild set `u16` at 14 (DPPt) or byte 0 (HGSS).
- **Starter text:** the selection screen (`StarterScreenTextOffset`) names starter i in string
  i + 1 (HGSS also i + 4), DPPt with its Pokédex category (`PokedexSpeciesTextOffset`). UPR
  writes English sentences there; we swap only the name (and category) code sequences, taken
  from the ROM's own name lists, so every language works (`nds::text::replace_all`). The file
  is written back uncompressed under its own key and the text NARC rebuilt.
- **Type words** (`nds/type_words.rs`, HGSS "the Grass-type Pokémon", Gen 5 below): the new
  starter's primary type (personal data byte 6) replaces the old one's word, taken from the
  game's type list: the message file with one string per type (Gen 4: 18 with "???", Gen 5: 17)
  whose words for the vanilla starters' types stand in their texts (English: DP 565, Pt 624,
  HGSS 735, BW `TextStrings` 287, B2W2 489; found by content, so other languages work too).
  Matching ignores case and needs a whole word; the new word takes the old one's case ("GRASS"
  in the list, "Grass" in the text). A word glued to more letters (German "Pflanzen-") stays.
  Played: HeartGold's machine says "SILCOON, the Bug-type Pokémon", Black's box shows Fire,
  Steel and Ice for Numel, Metang and Cubchoo, and the chosen one is received.
- **Rival lines that name starters** (DP lake string 19, Pt Route 201 string 36: "I'm picking
  this {rival's starter}!") fill the name at runtime from `SystemVars_GetRivalStarter` /
  `GetPlayerCounterpartStarter` (pokeplatinum `system_vars.c`): an if/else on Turtwig, Chimchar
  and Piplup in the ARM9, so they name the vanilla species. UPR replaces the strings with English
  text instead. Left as it is (maintainer's decision, 2026-12-25: not worth a code patch).
- **Saves (`nds/save.rs`, layouts from PKHeX `SAV4*`, `SAV5*`, `SaveBlockAccessor5*`):** 512 KB.
  Gen 4: two partitions (`0x0`, `0x40000`) with a general and a storage block each; footer at the
  block's end: counters, size, magic `0x20060623`, CRC16-CCITT over the block before it; the
  current copy is the valid one with the higher counters. Gen 5: one copy, a CRC16 after each
  block, mirrored in a checksum table with its own CRC. Pokémon (PK4/PK5): bytes `0x08..0x88`
  XORed with an LCRNG seeded by the checksum, blocks shuffled by `(pid >> 13) & 31 % 24`, party
  stats from `0x88` keyed by the PID (HP at `0x8E`). Fainted Pokémon go into the first free box
  slots from box 1. Played: Diamond, Platinum, HeartGold, Black, Black 2: an edited save (a
  fainted copy boxed, money 123,456, 999 Rare Candies; Black 2 before the starter, without the
  boxing) loads, saves again in the game, and still holds all of it.
- **Pokédex area pages (`gen4/pokedex_areas.rs`, UPR `updatePokedexAreaDataDPPt`/`HGSS`):**
  `PokedexAreaData` holds one member per species and time of day (`index + species + time * 495`,
  index from `PokedexAreaData{Dungeon,Overworld}[Special]Index`, DPPt special lists pre and post
  National Dex): u32 region map indices ended by 0. The pages are rebuilt from the wild data
  through UPR's file-to-map tables. Vanilla data rebuilds DP and Platinum byte for byte (as
  sets); HGSS differs in four entries, exactly as UPR's rebuild does. Played: seed-1 Diamond's
  Starly page shows Routes 212 and 227 (the log's grass areas) instead of Routes 201-204.
- **An empty regional Pokédex crashes DPPt:** the Pokédex lists only seen species of the
  regional dex (pokeplatinum `pokedex_sort.c`, `GF_ASSERT(dexExists)`, which retail only acts on
  during link play); with none seen, opening it halts the game (black screens, the ARM9 ends in
  `OS_Terminate`). Vanilla can't get there: the starter is a regional species. Reproduced in
  DeSmuME with vanilla Diamond and a save whose only seen species are Pidgeotto, Smeargle and
  Celebi; marking Starly seen makes it open. UPR has no fix (its National Dex tweak doesn't
  change the dex mode). Fix: DP's lake Starly (`DP_LAKE_STARLY`, the first battle) stays
  vanilla, so Starly is always seen before the Pokédex; Platinum's ini doesn't list that
  battle, and its Route 201 rival battle comes first anyway. HGSS and Gen 5 not checked.
- **Event Pokémon:** per Bulbapedia ("Fateful encounter", "Obedience") Gen 4 has no
  Mew/Deoxys-style disobedience, the flag only gates events (e.g. Shaymin's Flower Paradise);
  UPR patches nothing either. Not checked in-game.

## 5c. Gen 5 knowledge (from UPR-FVX `Gen5RomHandler`; checked on the US ROMs, not played)

- `gen5_offsets.ini` writes `CopyFrom=IRBO` with a game code; `resolve_copy_from` accepts a
  section name or a `Game` code. Offsets mix decimal and hex (`782:639, 782:0x361`):
  `parse_number` reads hex only with `0x`.
- **Species:** National Dex numbers 1–649. Where a forme can follow (wild slots, trainers),
  species are the low 11 bits of a `u16`; writing a new species clears the forme.
  Legendaries: the Gen 4 list plus 494 and 638–649.
- **Wild** (`WildPokemon` NARC): one season of 232 bytes, or four back to back. Per season:
  7 rate bytes (grass, double grass, shaking grass, surf, rippling water, fishing, fishing
  spots; 0 = unused), then from 8 the slots of each type in that order (12, 12, 12, 5, 5, 5, 5),
  4 bytes each: u16 species+forme, min level, max level. B2W2 Hidden Hollows: member per hollow,
  this version's 78 bytes at `HiddenHollowIndex * 78`, 3 groups of 26 bytes: 4 u16 species, then
  4 bytes each of max level (8), min level (12), female percentage (16) and forme (20). As in UPR
  (a static encounter list there), they take Gen 1-4 species plus 53 Unova ones
  (`bw2HiddenHollowUnovaPokemon`), and after new species the female percentage becomes 100
  (always female), 0 (always male, genderless) or 30, the forme 0. UPR gives no reason for the
  species list; not played (no hollow in the early game).
- **Starters:** `StarterOffsets1..3` list every `Scripts` member:offset naming a starter (u16);
  the first is read, all are written. Cries: 3 × u16 after `StarterCryTablePrefix` in overlay
  `StarterCryOvlNumber`. UPR also swaps the selection-screen sprites (not done here).
- **Trainers:** `TrainerData` flags at 0 (1 moves, 2 items), count at 3; `TrainerPokemon`
  entries of 8 bytes (difficulty, ability/gender, u16 level, u16 species, u16 forme) +2 item
  +8 moves. B2W2 `DriftveilPokemon` (PWT): member 1.. has the species at 0.
- **Statics:** `StaticPokemon{}` and `StaticPokemonFakeBall{}` species (u16) in `Scripts`;
  `Forme=[...]` reset to 0.
- **Roamers (`gen5/roamers.rs`, Black/White):** Thundurus and Tornadus are constants in overlay
  `RoamerOvlNumber`; UPR's change at `GetRoamerFlagOffsetStartOffset` gives Thundurus its own.
- **Selection screen:** the `StarterGraphics` NARC keeps each starter's palette (member `2i`)
  and uncompressed front sprite (`12 + i`), copied from `PokemonGraphics` (20 members per
  species: sprite at 0, LZ10/LZ11 compressed, palette at 18); the NARC is rebuilt.
- **Text:** `TextStrings` NARC; section offsets from 12, (u32 offset, u16 length, u16) per entry;
  the key is the last character XOR `0xFFFF` and rotates right by 3 going backwards. Map headers
  are member 0 of `MapTableFile`, 48 bytes each: name index at 26, wild set at 20 (BW `u16`,
  B2W2 byte). UPR's Pokédex-given script change for new starters is left out (undocumented
  inserted commands in a script that blocks the game's start if wrong).
- **Starter text:** the starter scene (`TextStory` member `StarterLocationTextOffset`) names
  every starter through placeholders the game fills from the species (checked in Black and
  Black 2 (U)), so the names are right without a patch. The type words ("The Water-type
  Pokémon", starter i in BW string 18 - i, B2W2 37 - i, UPR `bw1/bw2StarterTextOffset`) follow
  the new starters (section 5b, type words); UPR writes English templates there instead.
- **Writing text (`nds::text::gen5_encrypt`, UPR `PPTxtHandler.saveEntry`):** the first section
  is rebuilt uncompressed, each string under its old first key (the key rotates left by 3 going
  forwards); when the data is not a multiple of 4 bytes, the last string gets one more end
  marker. The section size also goes to header `+4`; later sections move behind it.
- **Pokédex habitat pages (`gen5/pokedex_areas.rs`, UPR `updatePokedexAreaData`):**
  `PokedexAreaData` member per species: byte 0 set when every season is the same, then per
  season a "found nowhere" byte and one byte per region map area (BW 61, B2W2 85) with bit
  `1 << kind` for grass, dark grass, shaking grass, surfing, rippling water, fishing and fishing
  spots. B2W2 skip the other version's files (Route 4, Victory Road, Reversal Mountain). Vanilla
  data rebuilds all four games byte for byte; not played. The B2W2 Habitat List stays vanilla
  (decided 2026-12-25): UPR's writer is commented out because the game crashes when a list gets
  too many entries, and the list is display only.

## 5d. Gen 1 and 2 knowledge (from UPR-FVX `Gen1/Gen2RomHandler`; checked on the US ROMs, not played)

- **Detection:** Gen 1 by the title at `0x134`, Gen 2 by the 4-letter code at `0x13F`; plus
  version `0x14C` and non-Japanese flag `0x14A`. Several Gen 1 languages share title and
  version and differ only in `CRCInHeader` (the big-endian global checksum at `0x14E`): a
  section with a matching value wins, else the one without. The Gen 2 ini is not UTF-8
  (Japanese text), so it is read with `from_utf8_lossy`.
- **Pointers:** 2 bytes, bank-relative, resolved in the bank that holds the pointer
  (`< 0x4000` = bank 0).
- **Species:** Gen 1 bytes are internal indices; `PokedexOrder` gives one dex byte per index
  (0 = MissingNo.). Base stats by dex, 0x1C bytes, HP/Atk/Def/Spe/Special at 1..6 (Red/Blue: Mew
  at `MewStatsOffset`). Gen 2 bytes are dex numbers; base stats 0x20 bytes, 6 stats at 1..7.
- **Gen 1 wild:** per-map pointer table ended by `FF FF` (maps can share a table): grass rate,
  10 × (level, species) if not 0, then water the same way. Old rod species at `+1`, good rod at
  `+1`/`+3`; super rod: Red/Blue `[map][pointer]` → count, (level, species)×count; Yellow
  `[map][(species, level)×4]`; both end at map `0xFF`. Marowak is banned from Pokémon Tower
  (maps `0x90..0x94`) and fishing, where a wild Marowak would be treated as the ghost.
- **Gen 2 wild:** Johto, Kanto, special: grass list (47 bytes per map: group, number, 3 rates,
  morning/day/night 7 × (level, species)) ended by `0xFF`, then water (9 bytes, 3 slots) ended
  by `0xFF`. Fishing: 12 × 11 × (?, species, level), species 0 = time-of-day reference; then 11 ×
  4 × (species, level). Headbutt: `HeadbuttTableSize` lists of (?, species, level) ended by
  `0xFF`; Bug Contest: (?, species, min, max) ended by `0xFF`.
- **Starters:** every `StarterOffsetsN` offset gets the species byte. Yellow randomizes only
  Pikachu (the rival's Eevee lives in trainer data) and nops `PikachuHappinessCheckOffset`
  when the starter isn't Pikachu, as UPR does, so the Bulbasaur gift stays possible.
- **Trainers:** per-class pointers (`TrainerDataClassCounts` trainers each, back to back).
  Gen 1: level then species list, or `0xFF` then (level, species); ends with `0`. Gen 2: name
  ended by `0x50`, kind (2 items, 1 moves), (level, species, [item], [4 moves]) ended by `0xFF`.
- **Statics:** species bytes at every `StaticPokemon{}` offset. Not touched: Gen 1's ghost
  Marowak. Gen 2 statics clear the three always-flee lists at
  `FleeingDataOffset` (`+0`, `+0xE`, `+0x17`), as UPR does.
- **Gen 2 Unown:** `ChooseWildEncounter` drops an Unown encounter until a Ruins of Alph puzzle
  unlocked letters, and `LoadEnemyMon` rerolls a wild Unown's DVs until its letter is unlocked,
  forever when none is: a static Unown freezes the game. With wild or statics on,
  `UnownAvailabilityPatchOffsets` turn the `jr nz` into `jr` and the `jr c` into two `nop`s
  (UPR `patchUnownAvailability`; `Err` on other bytes, `AllowUnown=1` hacks are left alone).
  In Crystal (PyBoy), Route 29 grass set to Unown gave no encounter unpatched, a frozen black
  screen with only the first change, and "Wild UNOWN appeared!" with both.
- **Odd Egg (Crystal, `StaticPokemonOddEggOffset`, 14 × 0x3B bytes: party struct + nickname,
  pairs of normal and shiny):** drawn after the Game Corner, 14 picks as in UPR. The level byte
  (`+31`) must be 5, else `Err`. Hatching recomputes stats but not experience, so `+8` (3 bytes,
  big-endian) gets the new species' level-5 experience (growth rate at base stats `+0x16`).
  Moves stay (UPR gives the new species its level-5 moves plus Dizzy Punch).
- **Gen 2 Game Corner:** `StaticPokemonGameCorner{}` species offsets, the last one is the prize
  menu's name (`GameCornerPokemonNameLength` bytes, padded with spaces `0x7F`); drawn after the
  trainers. Sections with their own statics list no prizes.
- **Starter text and Pokédex (`gbc/starter_text.rs`):** `StarterTextOffsets` when
  `CanChangeStarterText=1`: Gen 1 keeps "So! You want" and writes `LINE` + name + `?` + `DONE`;
  Gen 2 writes name + `?` + `DONE` after the line break. Gen 1 `PatchPokedex` adds routines that
  mark the new starters owned while Oak's lab shows the Pokédex (UPR's on/off routines).
  Yellow is skipped. Charset: `0x4F` line, `0x50` terminator, `0x57` done, `0x7F` space.
- **Rare Candies (Gen 1):** `PCPotionOffset` is the item byte of `ld a, POTION; ld [..], a;
  ld a, 1`; it becomes Rare Candy `0x28` × 99, only if those opcodes are there.
- **Spoiler log names:** UPR's character tables (`gameboy_jpn` plus the section's
  `ExtraTableFile`); species at `PokemonNamesOffset` (fixed `PokemonNamesLength`, Gen 1 in
  internal index order); Gen 1 maps: `MapNameTableOffset`, 0x25 outside maps (3 bytes, pointer
  at +1), then ranges (end map, ?, pointer) ended by `0xFF`; Gen 2: `MapHeaders` → 9-byte
  headers, landmark at +5 → `LandmarkTableOffset` (pointer at `4 * id + 2`); trainer classes are
  terminator-separated strings (Gen 1: last `TrainerClassNamesOffsets` entry).
- **Saves (`gbc/save.rs`, offsets from PKHeX `SAV1Offsets`/`SAV2Offsets`/`SAV2.cs`):** a save
  doesn't name its game, so each layout's checksum is tried (Gen 2's 16-bit ones first) plus a
  sane party and active box. Gen 1: complement of the byte sum over `0x2598..` at `0x3523`
  (Japanese `0x3594`); money 3 BCD bytes. Gen 2: 16-bit byte sum from `0x2009`, stored twice,
  plus a backup copy of that data (Crystal one block, Gold/Silver five pieces); money 24-bit
  big-endian. Lists: count, species bytes ended by `0xFF` (Gen 2 eggs are `0xFD`), Pokémon,
  trainer names, nicknames (11 bytes, Japanese 6); party mons 44/48 bytes with HP at 1/`0x22`,
  box mons the first 33/32; boxes hold 20 (Japanese 30). Fainted Pokémon go into the current
  box. Gen 1 loads it from the active box copy (pokered `LoadSAV`). Gen 2 loads it at Continue from
  its slot in banks 2/3 (pokecrystal `LoadBox`: box `wCurBox`, 7 slots per bank, Japanese 6,
  list size + 2 apart), overwriting the active copy, so the slot is written and copied there.
  Writing only the active copy lost the Pokémon (found in the emulator). Gen 1 copies the party
  level to the box level byte, as `_MoveMon` does. Korean Gold/Silver saves aren't read.
- The global checksum at `0x14E` stays as it was, like in UPR. Recomputing it made a
  randomized French Red detect as English Red, which would write the wrong offsets on a second
  run; real hardware ignores it.

## 6. Status

Done:
- ROM detection for 45 official Gen 3 releases (12 Ruby, 12 Sapphire, 6 Emerald,
  15 FireRed/LeafGreen: every language and revision with its own `CRC32` in the ini; five
  Japanese ones are missing, roadmap 5), parsed at runtime from the embedded ini.
- Randomizers: wild encounters, starters, static encounters, trainer teams (including
  Mossdeep Steven); each one can be toggled. Rules: no legendaries, similar strength, unique
  wild Pokémon, legendaries only swap with legendaries.
- Extras: 999 Rare Candies in the starting PC; a spoiler log per ROM; BPS patches instead of
  ROMs (an Emerald patch is well under 200 KB; checked with a test applier, not an outside tool).
- Save tools (every generation): move fainted party Pokémon into the PC, set the money, add
  Rare Candies (also for a start save, which gives every run that start money and the candies).
  Gen 1 and 2 checked on real Red and Crystal saves in an emulator (Crystal also through its
  backup copy); Gold/Silver and the Japanese layouts on synthetic saves only. Rare Candies read
  back from RAM after loading an edited save: Red, Crystal (PC items), Emerald (PC). Gen 4/5:
  section 5b.
- Rare Candies in every generation with a start save (the batch edits it once); Gen 1 and 3 also
  patch the ROM's new-game PC item.
- Download: as many ROMs as the user picks (up to 50 for GBA) with consecutive seeds as one
  ZIP, optionally with a copy of a start save per ROM (made before the starter choice, so
  "Continue" starts the next run).
- Mew and Deoxys obey in Emerald/FRLG when they can come from randomization.
- Freezes found by comparing with UPR-FVX's setters (2026-12-26), all fixed: a wild Unown in
  FRLG (banned there), a wild or static Unown in Gen 2 (UPR's two-byte patch), any species but
  Giratina in Platinum's Distortion World (UPR's intro table patch). Sections 5, 5b, 5d.
- Roamers in every generation that has them (Gen 3 RSE and US FRLG, Gen 4, Black/White).
- Spoiler logs for every generation.
- Gen 1/2: wild encounters (incl. fishing, Gen 2 headbutt and Bug Contest), starters (lab
  text, Gen 1 starter Pokédex), statics, Gen 2 Game Corner prizes, Crystal's Odd Egg, trainers; Gen 1 Rare Candies;
  all rules; batch, BPS, start save.
- Gen 4: wild encounters (incl. HGSS headbutt/Bug Contest, DPPt honey trees/Trophy
  Garden/Great Marsh/Feebas), starters (rival and tag battle checks, DPPt selection screen),
  statics, trainers, roamers; all rules; batch, BPS, start save.
- Gen 5: wild encounters (all seasons, B2W2 Hidden Hollows), starters (+ cries and selection
  screen sprites), statics (incl. fake-ball items), trainers (+ B2W2 PWT Driftveil teams),
  Black/White roamers; all rules; batch, BPS, start save.
- Frontend: upload, ROM detection, options, seed, download.
- Tests: unit tests on synthetic byte buffers, plus `#[ignore]` tests against the US ROMs of
  every generation (section 3), including `randomize_rom` itself (same seed → same ROM,
  everything off → ROM unchanged). The vanilla logs match the games (Route 1, Odd Eggs, Game
  Corner prizes, first trainers).

- Played by script in PyBoy (seed-1 ROMs from the WASM build, RAM addresses from pret's
  symbol files, `pokered.sym`/`pokecrystal.sym`/`pokegold.sym`/`pokeyellow.sym`): Red: lab
  text and starter Pokédex, starter, rival team, Route 1 wild Pokémon and levels, 99 Rare
  Candies in the PC; Yellow: Oak's gift (Dratini instead of Pikachu), rival team, leaving the
  lab, 99 Rare Candies; Crystal: Elm's text and sprite, starter, Route 29 daytime wild Pokémon;
  Gold: Elm's text and sprite for all three balls, starter. All matched the spoiler logs.
- py-desmume (DeSmuME 0.9.12, pip; touch needs `touch_set_pos` every frame): seed-1 Diamond,
  Platinum, HeartGold, Black and Black 2 boot into the new-game intro. Black was played to the
  first battle: selection-screen sprites and names, Cheren naming his starter, Bianca's team
  matched the log (since 2026-12-26 the type words follow the starters, section 5b).
  Diamond and Platinum: the briefcase screen (with the patched code) shows all three new
  starters with sprite, name and Pokédex category; Diamond's Starly battle is the static's
  species, Platinum's first rival battle (Route 201) uses the right team variant. HeartGold:
  Elm's machine shows all three new starters (name, sprite and type word since 2026-12-26), the
  chosen one is received.
- libretro.py (pip) with the mGBA libretro core (headless; EWRAM through the core's memory
  maps, party species decrypted as in pret's `GetMonData`, addresses from `pokeemerald.sym`,
  `pokeruby.sym`, `pokesapphire.sym`, `pokefirered.sym`, `pokeleafgreen.sym`). Seed-1 ROMs
  built before the FRLG Unown ban, which changed FRLG's wild draws; all matched their logs:
  - FireRed: each ball shows its new starter's sprite (Oak names it since 2026-12-26), the rival takes the next starter and battles with the matching team variant,
    Route 1 wild Pokémon and levels, 999 Rare Candies in the PC. LeafGreen: the same scenes
    (MISDREAVUS/GENGAR/TAILLOW, the rival's SURSKIT is the third variant, Route 1, PC).
  - Emerald, Ruby, Sapphire: Birch's bag names all three starters with their category
    ("FIRE MOUSE POKéMON CYNDAQUIL") and shows the sprite, the chosen one is received, Route 101
    wild Pokémon and levels, 999 Rare Candies (Ruby and Sapphire draw the same seed-1 data).
  - Mew obedience: with the party Pokémon's species set to Mew in a wild battle, vanilla
    FireRed and Emerald make it loaf around, refuse and "pretend not to notice"; the randomized
    ROMs obey. Vanilla Ruby obeys too (no check, as section 5 says).

- 2026-12-26, seed-1 ROMs from the WASM build with `tools/playtest`: Blue (lab text, starter
  Pokédex, starter, 99 Rare Candies in the PC), Silver (Elm names all three balls, starter);
  Pearl, SoulSilver, White and White 2 boot into the professor's intro (same code as their
  pair partner). The page's ROM badge marks every other release "Not tested in an emulator
  yet" (`TESTED_ROMS` in `RomBadge.tsx`) and names known version gaps (`VERSION_GAPS`: non-US
  FRLG keep their beasts).
- Diamond's Pokédex area page follows the randomized wild data (section 5b). On the way: an
  empty regional Pokédex crashes DPPt (section 5b), fixed for DP in 0.3.0.

Not verified:
- In-game behaviour beyond the runs above: the DP (Route 203) and HGSS (Cherrygrove) rival
  checks, Silver, the FRLG Kanto Dex evolution patch and roamers in-game, Platinum's Giratina
  battle, a Gen 2 static Unown, everything past the first battles. No non-English ROM was
  checked at all.
- The start save in an emulator, and the new download controls in a browser (built and
  type-checked only). The ZIP itself was extracted with `Expand-Archive` and `tar`.

## 7. Roadmap

A feature is only done when it works on every supported version, or the gap is listed here.
Order (set 2026-12-26 after the UPR comparison): what can break a run, then what the product
promises on every version, then new Nuzlocke features.

Decided 2026-12-26 (grilling with the maintainer):
- Going live needs parity per generation: every option on the page works in every
  generation (done: Rare Candies through the start save, save tools for Gen 1-5). Cosmetic gaps
  (Oak's FRLG text, type words, Pokédex area data; all three done since) don't block it. Gaps of single releases are
  shown on the page (`VERSION_GAPS` in `RomBadge.tsx`), untested releases are marked.
- Hosting: GitHub Pages from `.github/workflows/ci.yml`; the deploy job runs only when the
  workflow is started by hand (Settings → Pages → Source: GitHub Actions must be set once).
- Push to `origin/main` after each finished package.
- A patch counts as done only after an emulator check (`tools/playtest`).
- The seed promise holds within one app version (section 4).

1. **Run-breakers, open or unverified:**
   - Opening the Pokédex before any regional species was seen halts DPPt (section 5b; DP
     fixed by keeping the lake Starly, 2026-12-26). Check whether HGSS (Johto dex; only the
     starter is certain before the Pokédex) and Gen 5 (BW: only Unova species) crash the
     same way.
   - Gen 4 wild Unown is banned as in UPR (decided 2026-12-26), though nothing freezes: HGSS
     skips an Unown slot until a puzzle is solved (pokeheartgold `encounter_check.c`), DPPt
     only limits the letters. B2W2 Hidden Hollows follow UPR's species list and gender rule
     (section 5c); play one hollow to see a non-Gen-1-4 species there.
   - Play-test what the early-game runs don't reach: the DP (Route 203) and HGSS
     (Cherrygrove) rival checks, roamers, FRLG Kanto Dex evolutions, Platinum's Giratina, a
     Gen 2 static Unown (needs a late save or a RAM warp).
2. **The same features on every version** (section 1):
   - FRLG starter text in other languages: the French and German templates are UPR's own
     (German names a fixed type word); not checked without those ROMs.
3. **Nuzlocke features:** none open. Skipping the intro was dropped (2026-12-26): the start
   save covers every run after the first.
4. **Verification breadth:** the later parts of the GBC games (trainers, statics, the Odd
   Egg, Game Corner) were not played; Pearl, SoulSilver, White and White 2 only booted. No
   non-English ROM was checked at runtime: without those ROMs, the inis and the pattern
   checks (`Err` on unexpected bytes) are all there is.
5. **Releases the inis don't cover** (No-Intro lists, checked 2026-12-25 against mGBA's
   `nointro.dat` and libretro-database's DS and GBC dats; they show "Unknown ROM", in UPR too):
   Gen 1 Japanese Red Rev 1, Green Rev 1, Yellow Rev 1-3; Crystal (Australia); Gen 3 Japanese
   Ruby/Sapphire Rev 1, LeafGreen Rev 1 and the Ruby/Sapphire Pokémon Box editions; Gen 4
   Japanese Diamond Rev 1/5/6 and Pearl Rev 1/6. Offsets need the ROM, or for Crystal
   (Australia) pret's `pokecrystal_au.sym`: 303 symbols moved against 1.1 (banks 0x15, 0x1C,
   0x28, 0x6A, Game Corner among them), so its offsets can be derived but not copied.
   The ini's Gen 4 `(E)` sections (versions 10/13) match no No-Intro dump; the European
   English DS releases share the US game code and version.

Manual verification trick: in mGBA's memory viewer, a file offset `X` appears at address
`0x08000000 + X`; the words are shown byte-reversed (little-endian).

## 8. License

GPL-3.0-or-later (`LICENSE`, `license` in `core/Cargo.toml`), switched from Apache-2.0 on
2026-12-24. Reason: UPR-FVX is GPL-3.0-or-later, and this repo embeds its
`romentries/gen3_offsets.ini` verbatim (`include_str!`) and uses structure knowledge and
constants from its Java code. The README credits UPR, UPR-ZX and UPR-FVX; keep that.

## 9. How to work with the maintainer

Claude implements tasks fully, Rust core and frontend alike, following the conventions
above. (Until Dec 2026 the maintainer wrote the Rust core to learn the language; that mode
is over.)
- When a design choice depends on the actual code, check the neighbouring functions first
  instead of designing in a vacuum (an inconsistent `rng`/`seed` signature came from skipping that).
- Cross-check offsets and data against the ini rather than retyping from memory.
- Put everything needed for a decision into one message instead of dribbling it out.
- Review code the maintainer still writes honestly: point out real bugs and unnecessary
  constructs, with the reason.
- Commits: never add a `Co-Authored-By` line for Claude.

Task sheets used so far (German, personal planning docs): `pokemon-randomizer-roadmap.md`,
`aufgabenbogen-trainer-battles.md`, `aufgabenbogen-ini-parser.md`. This file contains
their substance; ask the maintainer if you need the originals.
