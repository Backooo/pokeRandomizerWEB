use crc32fast::*;
use rand::{SeedableRng, rngs::StdRng};
use wasm_bindgen::prelude::*;

mod bps;
mod bytes;
mod gbc;
mod gen3;
mod gen4;
mod gen5;
mod ini;
mod ips;
mod nds;
mod rom_registry;
mod species_pool;
mod tables;
mod zip;

use rom_registry::gbc::GbcRomInfo;
use rom_registry::gen4::Gen4RomInfo;
use rom_registry::gen5::Gen5RomInfo;
use rom_registry::{RomInfo, lookup_rom};
use species_pool::SpeciesPool;
use zip::ZipWriter;

use crate::gen3::{
    item_generator::give_rare_candies,
    obedience::{patch_frlg_kanto_dex_evolutions, patch_mew_deoxys_obedience},
    roamers::randomize_roamers,
    read_legendary_ids, read_valid_species,
    save::Save,
    base_stats::{find_base_stats_table, read_base_stat_totals},
    spoiler_log::spoiler_log,
    starters::{randomize_frlg_starters, randomize_starters},
    static_encounters::randomize_static_encounters,
    trainer_battles::{randomize_all_trainer_battles, randomize_mossdeep_steven},
    wild_encounters::encounter_tables,
};

#[cfg(test)]
const ROM_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../roms/");
#[cfg(test)]
const EMERALD_U: &str = "Pokemon - Emerald Version (USA, Europe).gba";
/// The No-Intro names of the other local test ROMs.
#[cfg(test)]
mod test_roms {
    pub const RUBY_U: &str = "Pokemon - Ruby Version (USA).gba";
    pub const FIRERED_U: &str = "Pokemon - FireRed Version (USA).gba";
    pub const LEAFGREEN_U: &str = "Pokemon - LeafGreen Version (USA).gba";
    pub const GAME_BOY: [&str; 5] = [
        "Pokemon - Red Version (USA, Europe) (SGB Enhanced).gb",
        "Pokemon - Blue Version (USA, Europe) (SGB Enhanced).gb",
        "Pokemon - Gold Version (USA, Europe) (SGB Enhanced) (GB Compatible).gbc",
        "Pokemon - Silver Version (USA, Europe) (SGB Enhanced) (GB Compatible).gbc",
        "Pokemon - Crystal Version (USA).gbc",
    ];
    pub const GEN4: [&str; 5] = [
        "Pokemon - Diamond Version (USA) (Rev 5).nds",
        "Pokemon - Pearl Version (USA) (Rev 5).nds",
        "Pokemon - Platinum Version (USA).nds",
        "Pokemon - HeartGold Version (USA).nds",
        "Pokemon - SoulSilver Version (USA).nds",
    ];
    pub const GEN5: [&str; 4] = [
        "Pokemon - Black Version (USA, Europe) (NDSi Enhanced).nds",
        "Pokemon - White Version (USA, Europe) (NDSi Enhanced).nds",
        "Pokemon - Black Version 2 (USA, Europe) (NDSi Enhanced).nds",
        "Pokemon - White Version 2 (USA, Europe) (NDSi Enhanced).nds",
    ];
}

/// Reads a ROM from the local, gitignored `roms/` folder, for `#[ignore]` tests only.
#[cfg(test)]
fn read_test_rom(file_name: &str) -> Vec<u8> {
    std::fs::read(format!("{ROM_DIR}{file_name}")).unwrap()
}

#[wasm_bindgen]
pub struct Options {
    pub randomize_wild_pokemon: bool,
    pub randomize_starter: bool,
    pub randomize_static_encounters: bool,
    pub randomize_trainer_battles: bool,
    pub ban_legendaries: bool,
    pub similar_strength: bool,
    /// No species in two wild encounter tables while the pool lasts.
    pub unique_wild_pokemon: bool,
    pub legendaries_stay_legendary: bool,
    pub rare_candies_in_pc: bool,
    /// Only `RomBatch` can add the log, as a `.txt` next to each ROM.
    pub spoiler_log: bool,
    /// `RomBatch` stores a `.bps` patch against the original ROM instead of each ROM.
    pub bps_patches: bool,
}

#[wasm_bindgen]
impl Options {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Options {
        Options {
            randomize_wild_pokemon: true,
            randomize_starter: true,
            randomize_static_encounters: true,
            randomize_trainer_battles: true,
            ban_legendaries: false,
            similar_strength: false,
            unique_wild_pokemon: false,
            legendaries_stay_legendary: false,
            rare_candies_in_pc: false,
            spoiler_log: false,
            bps_patches: false,
        }
    }
}

impl Default for Options {
    fn default() -> Self {
        Self::new()
    }
}

impl Options {
    /// The chosen options in a few words, for the spoiler log's title.
    fn summary(&self) -> String {
        let chosen = [
            (self.randomize_wild_pokemon, "wild Pokémon"),
            (self.randomize_starter, "starters"),
            (self.randomize_static_encounters, "static encounters"),
            (self.randomize_trainer_battles, "trainer teams"),
            (self.ban_legendaries, "no legendaries"),
            (self.similar_strength, "similar strength"),
            (self.unique_wild_pokemon, "unique wild Pokémon"),
            (self.legendaries_stay_legendary, "legendaries stay legendary"),
            (self.rare_candies_in_pc, "Rare Candies in the PC"),
        ];
        let names: Vec<&str> = chosen.iter().filter(|(on, _)| *on).map(|(_, name)| *name).collect();
        if names.is_empty() { "nothing randomized".to_string() } else { names.join(", ") }
    }
}

/// A ROM this tool knows, by generation.
#[derive(Clone, Copy)]
enum Game {
    Gbc(&'static GbcRomInfo),
    Gen3(&'static RomInfo),
    Gen4(&'static Gen4RomInfo),
    Gen5(&'static Gen5RomInfo),
}

impl Game {
    /// GB/GBC and DS ROMs by their headers, GBA ROMs by CRC32.
    fn detect(rom: &[u8]) -> Option<Game> {
        if rom.len() <= gbc::MAX_ROM_SIZE
            && let Some(info) = rom_registry::gbc::lookup_rom(rom)
        {
            return Some(Game::Gbc(info));
        }
        if nds::is_nds(rom) {
            let view = nds::NdsView { bytes: rom };
            let (code, version) = (view.game_code(), view.version());
            if let Some(info) = rom_registry::gen4::lookup_rom(&code, version) {
                return Some(Game::Gen4(info));
            }
            if let Some(info) = rom_registry::gen5::lookup_rom(&code, version) {
                return Some(Game::Gen5(info));
            }
        }
        lookup_rom(hash(rom)).map(Game::Gen3)
    }

    fn name(&self) -> &'static str {
        match self {
            Game::Gbc(info) => &info.name,
            Game::Gen3(info) => &info.name,
            Game::Gen4(info) => &info.name,
            Game::Gen5(info) => &info.name,
        }
    }

    fn spoiler_log(&self, rom: &[u8], title: &str) -> String {
        match *self {
            Game::Gen3(info) => spoiler_log(rom, info, title),
            Game::Gbc(info) => gbc::spoiler_log::spoiler_log(rom, info, title),
            Game::Gen4(info) => gen4::spoiler_log::spoiler_log(rom, info, title),
            Game::Gen5(info) => gen5::spoiler_log::spoiler_log(rom, info, title),
        }
    }
}

#[wasm_bindgen]
pub fn rom_info(input: &[u8]) -> String {
    Game::detect(input).map_or("Unknown ROM", |game| game.name()).to_string()
}

#[wasm_bindgen]
pub fn randomize_rom(rom: Vec<u8>, seed: u64, options: Options) -> Result<Vec<u8>, JsValue> {
    let (game, pool) = prepare(&rom, &options).map_err(|e| JsValue::from_str(&e))?;
    randomize(rom, seed, &options, game, &pool).map_err(|e| JsValue::from_str(&e))
}

/// A multi-ROM download, built as a ZIP piece by piece: the page appends every piece to a Blob,
/// so a batch never has to fit into wasm memory at once.
#[wasm_bindgen]
pub struct RomBatch {
    rom: Vec<u8>,
    game: Game,
    pool: SpeciesPool,
    options: Options,
    zip: ZipWriter,
}

#[wasm_bindgen]
impl RomBatch {
    #[wasm_bindgen(constructor)]
    pub fn new(rom: Vec<u8>, options: Options) -> Result<RomBatch, JsValue> {
        let (game, pool) = prepare(&rom, &options).map_err(|e| JsValue::from_str(&e))?;
        Ok(RomBatch { rom, game, pool, options, zip: ZipWriter::new() })
    }

    /// The next piece: the ROM randomized with `seed`, stored as `name`. It is byte-identical
    /// to `randomize_rom` with the same seed and options. With `bps_patches` it is a `.bps`
    /// patch instead; with `spoiler_log` the piece also holds the log (`.txt`).
    pub fn add_rom(&mut self, name: &str, seed: u64) -> Result<Vec<u8>, JsValue> {
        let rom = randomize(self.rom.clone(), seed, &self.options, self.game, &self.pool).map_err(|e| JsValue::from_str(&e))?;
        let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
        let mut piece = if self.options.bps_patches {
            self.zip.add(&format!("{stem}.bps"), &bps::create(&self.rom, &rom))
        } else {
            self.zip.add(name, &rom)
        }
        .map_err(JsValue::from_str)?;
        if self.options.spoiler_log {
            let (game, options, version) = (self.game.name(), self.options.summary(), env!("CARGO_PKG_VERSION"));
            let title = format!("{game}, seed {seed}\nOptions: {options}\nRandomizer version {version}");
            let log = self.game.spoiler_log(&rom, &title);
            piece.extend(self.zip.add(&format!("{stem}.txt"), log.as_bytes()).map_err(JsValue::from_str)?);
        }
        Ok(piece)
    }

    /// The next piece: any other file, e.g. a copy of the start save named like its ROM, which
    /// emulators load automatically.
    pub fn add_file(&mut self, name: &str, data: &[u8]) -> Result<Vec<u8>, JsValue> {
        self.zip.add(name, data).map_err(JsValue::from_str)
    }

    /// The last piece; the batch can't be used afterwards.
    pub fn finish(self) -> Vec<u8> {
        self.zip.finish()
    }
}

/// What the save tools need from a save of any generation.
trait SaveFile {
    fn game(&self) -> &'static str;
    fn money(&self) -> u32;
    fn set_money(&mut self, money: u32);
    /// Party size and how many of them fainted (eggs never count as fainted).
    fn party_summary(&self) -> (usize, usize);
    /// Moves the fainted party Pokémon into the PC; returns how many. Untouched on error.
    fn box_fainted(&mut self) -> Result<usize, &'static str>;
    /// Puts a full stack of Rare Candies into the PC (Gen 1-3) or the Medicine pocket (Gen 4-5).
    fn add_rare_candies(&mut self) -> Result<(), &'static str>;
    fn into_bytes(self: Box<Self>) -> Vec<u8>;
}

/// Game Boy saves are 32 KB, Gen 3 saves 128 KB, DS saves 512 KB (all maybe with a few emulator
/// bytes after: mGBA's clock, DeSmuME's footer).
fn parse_save(bytes: Vec<u8>) -> Result<Box<dyn SaveFile>, JsValue> {
    let save: Result<Box<dyn SaveFile>, _> = match bytes.len() {
        0..0x10000 => gbc::save::Save::parse(bytes).map(|save| Box::new(save) as _),
        0x10000..0x80000 => Save::parse(bytes).map(|save| Box::new(save) as _),
        _ => nds::save::Save::parse(bytes).map(|save| Box::new(save) as _),
    };
    save.map_err(JsValue::from_str)
}

/// What a save holds, for the save tools on the page.
#[wasm_bindgen]
pub struct SaveSummary {
    #[wasm_bindgen(getter_with_clone)]
    pub game: String,
    pub money: u32,
    pub party: u32,
    pub fainted: u32,
}

#[wasm_bindgen]
pub fn read_save(save: Vec<u8>) -> Result<SaveSummary, JsValue> {
    let save = parse_save(save)?;
    let (party, fainted) = save.party_summary();
    Ok(SaveSummary { game: save.game().to_string(), money: save.money(), party: party as u32, fainted: fainted as u32 })
}

/// Moves fainted party Pokémon into the PC (if `box_fainted`), sets the money (if given, at
/// most 999,999) and adds a full stack of Rare Candies (if `rare_candies`). Returns the edited
/// save; trailing emulator data is kept.
#[wasm_bindgen]
pub fn edit_save(save: Vec<u8>, box_fainted: bool, money: Option<u32>, rare_candies: bool) -> Result<Vec<u8>, JsValue> {
    let mut save = parse_save(save)?;
    if box_fainted {
        save.box_fainted().map_err(JsValue::from_str)?;
    }
    if let Some(money) = money {
        save.set_money(money);
    }
    if rare_candies {
        save.add_rare_candies().map_err(JsValue::from_str)?;
    }
    Ok(save.into_bytes())
}

/// The work every ROM of one request shares: detection and the species pool.
fn prepare(rom: &[u8], options: &Options) -> Result<(Game, SpeciesPool), String> {
    let game = Game::detect(rom).ok_or("Unknown ROM")?;
    let pool = match game {
        Game::Gbc(info) => gbc::species_pool(rom, info, options)?,
        Game::Gen3(info) => gen3_pool(rom, info, options)?,
        Game::Gen4(info) => gen4::species_pool(rom, info, options)?,
        Game::Gen5(info) => gen5::species_pool(rom, info, options)?,
    };
    Ok((game, pool))
}

fn randomize(rom: Vec<u8>, seed: u64, options: &Options, game: Game, pool: &SpeciesPool) -> Result<Vec<u8>, String> {
    match game {
        Game::Gbc(info) => gbc::randomize(rom, seed, options, info, pool),
        Game::Gen3(info) => randomize_gen3(rom, seed, options, info, pool),
        Game::Gen4(info) => gen4::randomize(rom, seed, options, info, pool),
        Game::Gen5(info) => gen5::randomize(rom, seed, options, info, pool),
    }
}

fn gen3_pool(rom: &[u8], rom_info: &RomInfo, options: &Options) -> Result<SpeciesPool, String> {
    let pokemon_count = rom_info.pokemon_count as usize;
    let species = read_valid_species(
        rom,
        rom_info.pokedex_order_offset as usize,
        pokemon_count,
        options.ban_legendaries,
    );
    let base_stat_totals = if options.similar_strength {
        let totals = find_base_stats_table(rom).and_then(|table| read_base_stat_totals(rom, table, pokemon_count));
        Some(totals.ok_or("Couldn't find the base stats in this ROM.")?)
    } else {
        None
    };
    let legendaries = options
        .legendaries_stay_legendary
        .then(|| read_legendary_ids(rom, rom_info.pokedex_order_offset as usize, pokemon_count));
    Ok(SpeciesPool::new(species, base_stat_totals, legendaries))
}

fn randomize_gen3(mut rom: Vec<u8>, seed: u64, options: &Options, rom_info: &RomInfo, pool: &SpeciesPool) -> Result<Vec<u8>, String> {
    let mut rng = StdRng::seed_from_u64(seed);
    if options.randomize_wild_pokemon {
        let tables = encounter_tables(&rom, rom_info.wild_pokemon_table_offset as usize, rom_info.is_frlg.then_some(gen3::constants::UNOWN));
        tables::randomize_tables(&mut rom, &tables, pool, &mut rng, options.unique_wild_pokemon);
    }
    if options.randomize_starter {
        let randomize = if rom_info.is_frlg { randomize_frlg_starters } else { randomize_starters };
        randomize(&mut rom, rom_info.starter_pokemon_offset as usize, pool, &mut rng);
        if rom_info.is_frlg {
            gen3::starter_text::write_frlg_starter_texts(&mut rom, rom_info);
        }
    }
    if options.randomize_static_encounters {
        randomize_static_encounters(&mut rom, &rom_info.static_encounters, pool, &mut rng);
    }
    if options.randomize_trainer_battles {
        randomize_all_trainer_battles(
            &mut rom,
            rom_info.trainer_data_offset as usize,
            rom_info.trainer_entry_size as usize,
            rom_info.trainer_count as usize,
            pool,
            &mut rng,
        );
        if let Some(offset) = rom_info.mossdeep_steven_offset {
            randomize_mossdeep_steven(&mut rom, offset as usize, pool, &mut rng);
        }
    }
    if options.randomize_static_encounters {
        randomize_roamers(&mut rom, rom_info, pool, &mut rng);
    }
    // only these hand the player Pokémon: a randomized Mew or Deoxys would disobey, and FRLG
    // wouldn't let a non-Kanto species evolve before the National Dex
    if options.randomize_wild_pokemon || options.randomize_starter || options.randomize_static_encounters {
        patch_mew_deoxys_obedience(&mut rom);
        if rom_info.is_frlg {
            patch_frlg_kanto_dex_evolutions(&mut rom);
        }
    }
    if options.rare_candies_in_pc {
        give_rare_candies(&mut rom, rom_info.pc_potion_offset as usize)?;
    }
    Ok(rom)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gen3::trainer_battles::{read_trainer_header, read_trainer_pokemon_slots};
    use crate::gen3::wild_encounters::{read_all_headers, read_info};

    const FORCED: u16 = 411; // last valid internal ID (Chimecho) — edge of the scrambled Gen3 range

    /// Shared seeds must keep giving the same ROM. If a change alters these hashes on purpose
    /// (a new patch, a fixed offset), update them in the same commit and say so.
    #[test]
    #[ignore = "requires a local Emerald (U) ROM file that is not checked into the repo"]
    fn known_seeds_keep_their_output() {
        let rom = read_test_rom(EMERALD_U);
        // the last seed also pins the pool rules: unique wild Pokémon, similar strength, legendary swaps
        let cases = [(1u64, false), (42, false), (1234567, false), (7, true)];
        let outputs: Vec<String> = cases
            .iter()
            .map(|&(seed, rules)| {
                let mut options = Options::new();
                options.rare_candies_in_pc = true;
                options.unique_wild_pokemon = rules;
                options.similar_strength = rules;
                options.legendaries_stay_legendary = rules;
                format!("{:08X}", hash(&randomize_rom(rom.clone(), seed, options).unwrap()))
            })
            .collect();
        // the WASM build gives the same (checked with Node on 2026-12-25)
        assert_eq!(outputs, ["E2F7E065", "7E3BE290", "F0C5BDD5", "74601CAF"]);
    }

    /// Every ROM in `roms/` (any name; earlier outputs are skipped) must randomize with every
    /// option and rule, give the same ROM for the same seed, stay the same game, and stay
    /// untouched with nothing selected. The spoiler logs land in `roms/logs/` for reading.
    #[test]
    #[ignore = "requires the local ROMs in roms/, which are not checked into the repo"]
    fn every_rom_in_the_folder_randomizes_cleanly() {
        let mut files: Vec<_> = std::fs::read_dir(ROM_DIR)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| matches!(path.extension().and_then(|e| e.to_str()), Some("gb" | "gbc" | "gba" | "nds")))
            .filter(|path| {
                let name = path.file_name().unwrap().to_string_lossy();
                !name.contains("-seed") && !name.starts_with("forced") && !name.starts_with("randomized")
            })
            .collect();
        files.sort();
        std::fs::create_dir_all(format!("{ROM_DIR}logs")).unwrap();
        let mut failures = Vec::new();
        for path in files {
            let file = path.file_stem().unwrap().to_string_lossy().into_owned();
            let rom = std::fs::read(&path).unwrap();
            let Some(game) = Game::detect(&rom) else {
                failures.push(format!("{file}: not detected"));
                continue;
            };
            let run = |seed: u64, options: &Options| -> Result<Vec<u8>, String> {
                let (game, pool) = prepare(&rom, options)?;
                randomize(rom.clone(), seed, options, game, &pool)
            };
            let check = || -> Result<(), String> {
                let all = Options { rare_candies_in_pc: true, ..Options::new() };
                let out = run(1, &all)?;
                if hash(&out) == hash(&rom) {
                    return Err("nothing changed".into());
                }
                if hash(&run(1, &all)?) != hash(&out) {
                    return Err("the same seed gave a different ROM".into());
                }
                if !matches!(game, Game::Gen3(_)) && Game::detect(&out).map(|g| g.name()) != Some(game.name()) {
                    return Err("the output isn't detected as the same game".into());
                }
                std::fs::write(format!("{ROM_DIR}logs/{file}.vanilla.txt"), game.spoiler_log(&rom, game.name())).unwrap();
                let log = game.spoiler_log(&out, &format!("{}, seed 1", game.name()));
                std::fs::write(format!("{ROM_DIR}logs/{file}.txt"), &log).unwrap();
                if log.contains("not readable") {
                    return Err("the spoiler log couldn't read everything".into());
                }
                let rules = Options { unique_wild_pokemon: true, similar_strength: true, legendaries_stay_legendary: true, ..all };
                run(2, &rules)?;
                run(3, &Options { ban_legendaries: true, ..all })?;
                let nothing = Options { randomize_wild_pokemon: false, randomize_starter: false, randomize_static_encounters: false, randomize_trainer_battles: false, ..Options::new() };
                if hash(&run(4, &nothing)?) != hash(&rom) {
                    return Err("nothing selected, but the ROM changed".into());
                }
                Ok(())
            };
            let started = std::time::Instant::now();
            let result = check();
            eprintln!("{file} ({}): {:?} in {:.1?}", game.name(), result, started.elapsed());
            if let Err(e) = result {
                failures.push(format!("{file} ({}): {e}", game.name()));
            }
        }
        assert!(failures.is_empty(), "\n{}", failures.join("\n"));
    }

    #[test]
    #[ignore = "requires a local Emerald (U) ROM file that is not checked into the repo"]
    fn randomize_rom_is_deterministic_and_leaves_the_rom_alone_with_everything_off() {
        let rom = read_test_rom(EMERALD_U);
        let run = |seed| randomize_rom(rom.clone(), seed, Options::new()).unwrap();

        // assert! instead of assert_eq!, which would print 16 MB on failure
        assert!(run(7) == run(7), "same seed + same ROM must give the same ROM");
        assert!(run(7) != run(8), "different seeds should give different ROMs");

        let everything_off = Options {
            randomize_wild_pokemon: false,
            randomize_starter: false,
            randomize_static_encounters: false,
            randomize_trainer_battles: false,
            ban_legendaries: false,
            similar_strength: false,
            unique_wild_pokemon: false,
            legendaries_stay_legendary: false,
            rare_candies_in_pc: false,
            spoiler_log: false,
            bps_patches: false,
        };
        assert!(randomize_rom(rom.clone(), 7, everything_off).unwrap() == rom, "nothing selected, nothing changed");
    }

    #[test]
    #[ignore = "requires a local Emerald (U) ROM file that is not checked into the repo"]
    fn a_batch_holds_one_rom_per_seed_plus_a_save_copy_named_like_it() {
        let rom = read_test_rom(EMERALD_U);
        let save = vec![0x5A; 128];
        let mut batch = RomBatch::new(rom.clone(), Options::new()).unwrap();
        let mut zip = Vec::new();
        for seed in 41..44 {
            zip.extend(batch.add_rom(&format!("Emerald-seed{seed}.gba"), seed).unwrap());
            zip.extend(batch.add_file(&format!("Emerald-seed{seed}.sav"), &save).unwrap());
        }
        zip.extend(batch.finish());

        let entries = zip::read_stored_zip(&zip);
        let names: Vec<&str> = entries.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, [
            "Emerald-seed41.gba", "Emerald-seed41.sav",
            "Emerald-seed42.gba", "Emerald-seed42.sav",
            "Emerald-seed43.gba", "Emerald-seed43.sav",
        ]);
        for (i, seed) in (41..44).enumerate() {
            let single = randomize_rom(rom.clone(), seed, Options::new()).unwrap();
            assert!(entries[i * 2].1 == single, "seed {} in the batch must match a single download", seed);
            assert_eq!(entries[i * 2 + 1].1, save);
        }
    }

    #[test]
    #[ignore = "requires a local Emerald (U) ROM file that is not checked into the repo"]
    fn a_spoiler_log_follows_its_rom_and_lists_what_the_rom_holds() {
        let rom = read_test_rom(EMERALD_U);
        let mut options = Options::new();
        options.spoiler_log = true;
        let mut batch = RomBatch::new(rom.clone(), options).unwrap();
        let mut zip = batch.add_rom("Emerald-seed9.gba", 9).unwrap();
        zip.extend(batch.finish());

        let entries = zip::read_stored_zip(&zip);
        assert_eq!(entries[1].0, "Emerald-seed9.txt");
        let log = String::from_utf8(entries[1].1.clone()).unwrap();
        assert!(log.starts_with("Pokemon - Emerald Version (USA, Europe), seed 9\nOptions: wild Pokémon, starters"));

        let randomized = &entries[0].1;
        let info = lookup_rom(hash(&rom)).unwrap();
        let names = crate::gen3::text::decode;
        let species_table = 0x3185C8; // Emerald (U)
        let starter = crate::bytes::read_u16(randomized, info.starter_pokemon_offset as usize);
        let starter_name = names(randomized, species_table + starter as usize * 11, 11, false);
        assert!(log.contains(&format!("STARTERS\n  {}, ", starter_name)), "log must show the randomized starter");
    }

    #[test]
    #[ignore = "requires a local Emerald (U) ROM file that is not checked into the repo"]
    fn similar_strength_keeps_route_101_weak() {
        let rom = read_test_rom(EMERALD_U);
        let mut options = Options::new();
        options.similar_strength = true;
        let randomized = randomize_rom(rom.clone(), 5, options).unwrap();

        let totals = read_base_stat_totals(&rom, find_base_stats_table(&rom).unwrap(), 411).unwrap();
        let info = lookup_rom(hash(&rom)).unwrap();
        let route_101 = &read_all_headers(&rom, info.wild_pokemon_table_offset as usize)
            .into_iter()
            .find(|h| (h.map_group, h.map_num) == (0, 16))
            .expect("Route 101 is group 0, num 16");
        let slots = read_info(&randomized, route_101.land_mons_offset.unwrap() as usize).wild_pokemon_offset as usize;
        for i in 0..12 {
            let total = totals[species_at(&randomized, slots + i * 4 + 2) as usize];
            // Poochyena, Zigzagoon and Wurmple have 220 to 240; ±10 % plus widening stays well below 300
            assert!(total < 300, "Route 101 slot {} got a species with base stat total {}", i, total);
        }
    }

    #[test]
    #[ignore = "requires the local FireRed and LeafGreen (U) ROMs"]
    fn frlg_wild_pokemon_never_become_unown() {
        for file in [test_roms::FIRERED_U, test_roms::LEAFGREEN_U] {
            let rom = read_test_rom(file);
            let info = lookup_rom(hash(&rom)).unwrap();
            let tables = encounter_tables(&rom, info.wild_pokemon_table_offset as usize, None);
            let unown_slots = |rom: &[u8]| tables.iter().flat_map(|t| &t.slots).filter(|s| species_at(rom, s.offset) == gen3::constants::UNOWN).count();
            assert!(unown_slots(&rom) > 0, "{file}: the Tanoby Ruins hold Unown");
            for seed in 0..20 {
                let mut options = Options::new();
                options.unique_wild_pokemon = seed % 2 == 1;
                assert_eq!(unown_slots(&randomize_rom(rom.clone(), seed, options).unwrap()), 0, "{file}, seed {seed}");
            }
        }
    }

    #[test]
    #[ignore = "requires the local Gen 4 (U) ROMs"]
    fn gen4_wild_pokemon_never_become_unown() {
        for file in test_roms::GEN4 {
            let rom = read_test_rom(file);
            let unown_slots = |rom: &[u8]| {
                let Some(Game::Gen4(info)) = Game::detect(rom) else { panic!("{file}: not Gen 4") };
                let nds = nds::NdsRom::new(rom.to_vec()).unwrap();
                let tables = gen4::encounters::tables(nds.view(), info).unwrap();
                tables.iter().flat_map(|t| &t.slots).filter(|&&s| tables::read_species(rom, s) == 201).count()
            };
            assert!(unown_slots(&rom) > 0, "{file}: the ruins hold Unown");
            for seed in 0..4 {
                let mut options = Options::new();
                options.unique_wild_pokemon = seed % 2 == 1;
                assert_eq!(unown_slots(&randomize_rom(rom.clone(), seed, options).unwrap()), 0, "{file}, seed {seed}");
            }
        }
    }

    fn species_at(rom: &[u8], offset: usize) -> u16 {
        u16::from_le_bytes([rom[offset], rom[offset + 1]])
    }

    /// Forces every randomizer to write the same species, then checks the actual ROM bytes at
    /// every location. A leftover original species = missed offset; a wrong value = wrong write.
    /// Also writes `roms/forced-411.gba` so the result can be checked in an emulator.
    #[test]
    #[ignore = "requires a local Emerald (U) ROM file that is not checked into the repo"]
    fn forcing_one_species_reaches_every_location_in_a_real_rom() {
        let mut rom = read_test_rom(EMERALD_U);
        let info = lookup_rom(hash(&rom)).expect("Emerald (U) must be a known ROM");
        let forced = SpeciesPool::uniform(vec![FORCED]);
        let mut rng = StdRng::seed_from_u64(0);

        let wild_offset = info.wild_pokemon_table_offset as usize;
        let starter_offset = info.starter_pokemon_offset as usize;
        let trainer_offset = info.trainer_data_offset as usize;
        let entry_size = info.trainer_entry_size as usize;
        let trainer_count = info.trainer_count as usize;

        let wild_tables = encounter_tables(&rom, wild_offset, None);
        tables::randomize_tables(&mut rom, &wild_tables, &forced, &mut rng, false);
        randomize_starters(&mut rom, starter_offset, &forced, &mut rng);
        randomize_static_encounters(&mut rom, &info.static_encounters, &forced, &mut rng);
        randomize_all_trainer_battles(
            &mut rom,
            trainer_offset,
            entry_size,
            trainer_count,
            &forced,
            &mut rng,
        );
        let steven_offset = info.mossdeep_steven_offset.expect("Emerald has Steven's Mossdeep team") as usize;
        randomize_mossdeep_steven(&mut rom, steven_offset, &forced, &mut rng);
        let pc_offset = info.pc_potion_offset as usize;
        give_rare_candies(&mut rom, pc_offset).unwrap();

        let mut wild_slots = 0;
        for header in read_all_headers(&rom, wild_offset) {
            for (info_offset, count) in header.encounter_types() {
                let Some(info_offset) = info_offset else {
                    continue;
                };
                let slots = read_info(&rom, info_offset as usize).wild_pokemon_offset as usize;
                for i in 0..count {
                    assert_eq!(
                        species_at(&rom, slots + i * 4 + 2),
                        FORCED,
                        "wild slot at {:#x}",
                        slots + i * 4
                    );
                    wild_slots += 1;
                }
            }
        }
        assert!(wild_slots > 0);

        for i in 0..3 {
            assert_eq!(
                species_at(&rom, starter_offset + i * 2),
                FORCED,
                "starter {}",
                i
            );
        }

        for encounter in &info.static_encounters {
            for &offset in &encounter.species_offsets {
                assert_eq!(
                    species_at(&rom, offset),
                    FORCED,
                    "static '{}' at {:#x}",
                    encounter.name,
                    offset
                );
            }
        }

        let mut trainer_mons = 0;
        for i in 0..trainer_count {
            let header = read_trainer_header(&rom, trainer_offset + i * entry_size, entry_size);
            let step = if header.poke_data_type & 1 != 0 {
                16
            } else {
                8
            };
            for mon in read_trainer_pokemon_slots(
                &rom,
                header.pokemon_offset,
                header.num_pokemon as usize,
                step,
            ) {
                assert_eq!(mon.species, FORCED, "trainer {}", i);
                trainer_mons += 1;
            }
        }
        assert!(trainer_mons > 0);

        for i in 0..3 {
            assert_eq!(species_at(&rom, steven_offset + i * 20), FORCED, "Mossdeep Steven {}", i);
        }

        // species_at just reads a u16, so it works for the PC item slot too
        assert_eq!(species_at(&rom, pc_offset), 68, "PC item must be a Rare Candy");
        assert_eq!(species_at(&rom, pc_offset + 2), 999, "PC item quantity");

        std::fs::write(format!("{ROM_DIR}forced-{FORCED}.gba"), &rom).unwrap();
    }
}
