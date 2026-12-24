use crc32fast::*;
use rand::{SeedableRng, rngs::StdRng};
use wasm_bindgen::prelude::*;

mod gen3;
mod ini;
mod rom_registry;

use rom_registry::lookup_rom;

use crate::gen3::{
    item_generator::give_rare_candies,
    read_valid_species,
    starters::{randomize_frlg_starters, randomize_starters},
    static_encounters::randomize_static_encounters,
    trainer_battles::{randomize_all_trainer_battles, randomize_mossdeep_steven},
    wild_encounters::randomize_all_encounters,
};

#[wasm_bindgen]
pub struct Options {
    pub randomize_wild_pokemon: bool,
    pub randomize_starter: bool,
    pub randomize_static_encounters: bool,
    pub randomize_trainer_battles: bool,
    pub ban_legendaries: bool,
    pub rare_candies_in_pc: bool,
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
            rare_candies_in_pc: false,
        }
    }
}

#[wasm_bindgen]
pub fn return_length(input: &[u8]) -> usize {
    input.len()
}

#[wasm_bindgen]
pub fn rom_hash(input: &[u8]) -> u32 {
    hash(input)
}

#[wasm_bindgen]
pub fn rom_info(input: &[u8]) -> String {
    let h = hash(input);
    match lookup_rom(h) {
        Some(info) => info.name.to_string(),
        None => "Unknown ROM".to_string(),
    }
}

#[wasm_bindgen]
pub fn randomize_rom(mut rom: Vec<u8>, seed: u64, options: Options) -> Result<Vec<u8>, JsValue> {
    let mut rng = StdRng::seed_from_u64(seed);
    let rom_info = match lookup_rom(hash(&rom)) {
        Some(info) => info,
        None => return Err(JsValue::from_str("Unknown ROM")),
    };
    let valid_species = read_valid_species(
        &rom,
        rom_info.pokedex_order_offset.try_into().unwrap(),
        rom_info.pokemon_count.try_into().unwrap(),
        options.ban_legendaries
    );
    if options.randomize_wild_pokemon {
        randomize_all_encounters(
            &mut rom,
            rom_info.wild_pokemon_table_offset.try_into().unwrap(),
            &valid_species,
            &mut rng,
        );
    }
    if options.randomize_starter {
        let randomize = if rom_info.is_frlg { randomize_frlg_starters } else { randomize_starters };
        randomize(
            &mut rom,
            rom_info.starter_pokemon_offset.try_into().unwrap(),
            &valid_species,
            &mut rng,
        );
    }
    if options.randomize_static_encounters {
        randomize_static_encounters(
            &mut rom,
            &rom_info.static_encounters,
            &valid_species,
            &mut rng,
        );
    }
    if options.randomize_trainer_battles {
        randomize_all_trainer_battles(
            &mut rom,
            rom_info.trainer_data_offset.try_into().unwrap(),
            rom_info.trainer_entry_size.try_into().unwrap(),
            rom_info.trainer_count.try_into().unwrap(),
            &valid_species,
            &mut rng,
        );
        if let Some(offset) = rom_info.mossdeep_steven_offset {
            randomize_mossdeep_steven(&mut rom, offset as usize, &valid_species, &mut rng);
        }
    }
    if options.rare_candies_in_pc {
        give_rare_candies(&mut rom, rom_info.pc_potion_offset as usize);
    }
    Ok(rom)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gen3::trainer_battles::{read_trainer_header, read_trainer_pokemon_slots};
    use crate::gen3::wild_encounters::{read_all_headers, read_info};

    const ROM_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../roms/");
    const FORCED: u16 = 411; // last valid internal ID (Chimecho) — edge of the scrambled Gen3 range

    fn species_at(rom: &[u8], offset: usize) -> u16 {
        u16::from_le_bytes([rom[offset], rom[offset + 1]])
    }

    /// Forces every randomizer to write the same species, then checks the actual ROM bytes at
    /// every location. A leftover original species = missed offset; a wrong value = wrong write.
    /// Also writes `roms/forced-411.gba` so the result can be checked in an emulator.
    #[test]
    #[ignore = "requires a local Emerald (U) ROM file that is not checked into the repo"]
    fn forcing_one_species_reaches_every_location_in_a_real_rom() {
        let mut rom = std::fs::read(format!(
            "{ROM_DIR}Pokemon - Emerald Version (USA, Europe).gba"
        ))
        .unwrap();
        let info = lookup_rom(hash(&rom)).expect("Emerald (U) must be a known ROM");
        let forced = [FORCED];
        let mut rng = StdRng::seed_from_u64(0);

        let wild_offset = info.wild_pokemon_table_offset as usize;
        let starter_offset = info.starter_pokemon_offset as usize;
        let trainer_offset = info.trainer_data_offset as usize;
        let entry_size = info.trainer_entry_size as usize;
        let trainer_count = info.trainer_count as usize;

        randomize_all_encounters(&mut rom, wild_offset, &forced, &mut rng);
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
        give_rare_candies(&mut rom, pc_offset);

        // wild: (slot count per type) land 12, water 5, rock smash 5, fishing 10
        let mut wild_slots = 0;
        for header in read_all_headers(&rom, wild_offset) {
            let types = [
                (header.land_mons_offset, 12),
                (header.water_mons_offset, 5),
                (header.rock_smash_mons_offset, 5),
                (header.fishing_mons_offset, 10),
            ];
            for (info_offset, count) in types {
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
            let header = read_trainer_header(&rom, trainer_offset + i * entry_size);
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
