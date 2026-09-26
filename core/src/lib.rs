


use rand::{SeedableRng, rngs::StdRng};
use wasm_bindgen::prelude::*;
use crc32fast::*;

mod ini;
mod rom_registry;
mod gen3;

use rom_registry::lookup_rom;

use crate::gen3::{read_valid_species, starters::randomize_starters, static_encounters::randomize_static_encounters, trainer_battles::randomize_all_trainer_battles, wild_encounters::randomize_all_encounters};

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
        None => "Unknown ROM".to_string()
    }
}

#[wasm_bindgen]
pub fn randomize_rom(mut rom: Vec<u8>, seed: u64) -> Result<Vec<u8>, JsValue> {
    let mut rng = StdRng::seed_from_u64(seed);
    let rom_info = match lookup_rom(hash(&rom)) {
        Some(info) => info,
        None => return Err(JsValue::from_str("Unknown ROM")),
    };
    let valid_species = read_valid_species(&rom, rom_info.pokedex_order_offset.try_into().unwrap(), rom_info.pokemon_count.try_into().unwrap());
    randomize_all_encounters(&mut rom, rom_info.wild_pokemon_table_offset.try_into().unwrap(), &valid_species, &mut rng);
    randomize_starters(&mut rom, rom_info.starter_pokemon_offset.try_into().unwrap(), &valid_species, &mut rng);
    randomize_static_encounters(&mut rom, &rom_info.static_encounters, &valid_species, &mut rng);
    randomize_all_trainer_battles(&mut rom, rom_info.trainer_data_offset.try_into().unwrap(), rom_info.trainer_entry_size.try_into().unwrap(), rom_info.trainer_count.try_into().unwrap(), &valid_species, &mut rng);
    Ok(rom)
}
