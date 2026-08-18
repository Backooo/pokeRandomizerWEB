


use rand::{SeedableRng, rngs::StdRng};
use wasm_bindgen::prelude::*;
use crc32fast::*;

mod rom_registry;
mod wild_encounters;
mod starters;
mod static_encounters;

use rom_registry::lookup_rom;

use crate::{starters::randomize_starters, static_encounters::randomize_static_encounters, wild_encounters::randomize_all_encounters};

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
    randomize_all_encounters(&mut rom, rom_info.wild_pokemon_table_offset.try_into().unwrap(), &mut rng);
    randomize_starters(&mut rom, rom_info.starter_pokemon_offset.try_into().unwrap(), &mut rng);
    randomize_static_encounters(&mut rom, rom_info.static_encounters, &mut rng);
    Ok(rom)
}
