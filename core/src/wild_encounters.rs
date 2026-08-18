use crc32fast::hash;
use rand::SeedableRng;
use rand::Rng;
use rand::rngs::StdRng;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::JsValue;
use crate::rom_registry::*;
use crate::starters::randomize_starters;

pub struct WildPokemonHeader {
    pub map_group: u8,
    pub map_num: u8,
    pub land_mons_offset: Option<u32>,
    pub water_mons_offset: Option<u32>,
    pub rock_smash_mons_offset: Option<u32>,
    pub fishing_mons_offset: Option<u32>,
}

pub struct WildPokemonInfo {
    pub encounter_rate: u8,
    pub wild_pokemon_offset: u32,
}

#[derive(Debug, PartialEq)]
pub struct WildPokemon {
    min_level: u8,
    max_level: u8,
    species: u16,
}

#[derive(Debug, PartialEq)]
pub struct RandomizedEncounters {
    pub land: Option<(usize, Vec<WildPokemon>)>,
    pub water: Option<(usize, Vec<WildPokemon>)>,
    pub rock_smash: Option<(usize, Vec<WildPokemon>)>,
    pub fishing: Option<(usize, Vec<WildPokemon>)>,
}

pub fn read_header(rom: &[u8], offset: usize) -> WildPokemonHeader {
    let map_group = rom[offset];
    let map_num = rom[offset+1];
    let land_mons_offset_raw = u32::from_le_bytes(rom[offset+4..offset+8].try_into().unwrap());
    let land_mons_offset = if land_mons_offset_raw == 0 { None } else {Some(land_mons_offset_raw - 0x08000000)};
    let water_mons_offset_raw = u32::from_le_bytes(rom[offset+8..offset+12].try_into().unwrap());
    let water_mons_offset = if water_mons_offset_raw == 0 { None } else {Some(water_mons_offset_raw - 0x08000000)};
    let rock_smash_mons_offset_raw = u32::from_le_bytes(rom[offset+12..offset+16].try_into().unwrap());
    let rock_smash_mons_offset = if rock_smash_mons_offset_raw == 0 { None } else {Some(rock_smash_mons_offset_raw - 0x08000000)};
    let fishing_mons_offset_raw = u32::from_le_bytes(rom[offset+16..offset+20].try_into().unwrap());
    let fishing_mons_offset = if fishing_mons_offset_raw == 0 { None } else {Some(fishing_mons_offset_raw - 0x08000000)};

    WildPokemonHeader {
        map_group,
        map_num,
        land_mons_offset,
        water_mons_offset,
        rock_smash_mons_offset,
        fishing_mons_offset,
    }
}

pub fn read_info(rom: &[u8], offset: usize) -> WildPokemonInfo {
    let encounter_rate = rom[offset];
    let wild_pokemon_offset = u32::from_le_bytes(rom[offset+4..offset+8].try_into().unwrap()) - 0x08000000;

    WildPokemonInfo { encounter_rate, wild_pokemon_offset }

}

pub fn read_wild_pokemon(rom: &[u8], offset: usize) -> WildPokemon {
    let min_level = rom[offset];
    let max_level = rom[offset+1];
    let species = u16::from_le_bytes(rom[offset+2..offset+4].try_into().unwrap());

    WildPokemon { min_level, max_level, species }
}

pub fn read_wild_pokemon_slots(rom: &[u8], offset: usize, count: usize) -> Vec<WildPokemon> {
    let mut slots = Vec::new();
    for i in 0..count {
        slots.push(read_wild_pokemon(rom, offset + i *4));
    }
    slots
}

pub fn read_all_headers(rom: &[u8], start_offset: usize) -> Vec<WildPokemonHeader> {
    let mut headers = Vec::new();
    let mut index = 0;

    loop {
        let header = read_header(rom, start_offset + index * 20);
        let header_info = if header.map_group == 0xFF {break;} else { headers.push(header); index += 1;};
    }
    headers
}

fn read_encounter(rom: &[u8], offset: Option<u32>, count: usize) -> Option<(usize, Vec<WildPokemon>)> {
    let offset = offset?;
    let offset_usize = offset.try_into().unwrap();
    let info = read_info(rom, offset_usize);
    let wild_offset: usize = info.wild_pokemon_offset.try_into().unwrap();
    let slots = read_wild_pokemon_slots(rom, wild_offset, count);
    Some((wild_offset, slots))
}

pub fn set_random(slots: &mut Vec<WildPokemon>, rng: &mut StdRng) {
       for pokemon in slots {
        pokemon.species = rng.gen_range(1..412);
       }
}

pub fn randomize_encounters(rom: &[u8], header: &WildPokemonHeader, rng: &mut StdRng) -> RandomizedEncounters {
    let land = if let Some((land_offset, mut l)) = read_encounter(rom, header.land_mons_offset, 12) {
        set_random(&mut l, rng);
        Some((land_offset, l))
    } else {
        None
    };
    let water = if let Some((water_offset, mut w)) = read_encounter(rom, header.water_mons_offset,5) {
        set_random(&mut w, rng);
        Some((water_offset, w))
    } else {
        None
    };
    let rock_smash = if let Some((rock_offset, mut r)) = read_encounter(rom, header.rock_smash_mons_offset, 5) {
        set_random(&mut r, rng);
        Some((rock_offset, r))
    } else {
        None
    };
    let fishing = if let Some((fishing_offset, mut f)) = read_encounter(rom, header.fishing_mons_offset, 10) {
        set_random(&mut f, rng);
        Some((fishing_offset, f))
    } else {
        None
    };
    RandomizedEncounters { land, water, rock_smash, fishing }
}

pub fn randomize_all_encounters(rom: &mut Vec<u8>, table_offset: usize, rng: &mut StdRng) {
    let headers = read_all_headers(rom, table_offset);
    for header in &headers{
        let encounters = randomize_encounters(rom, &header, rng);
        write_encounters(rom, &encounters);
    }
}

pub fn write_species(rom: &mut Vec<u8>, offset: usize, slots: &[WildPokemon]) {
    for (i, slot) in slots.iter().enumerate() {
        let bytes = slot.species.to_le_bytes();
        rom[offset + i * 4+2] = bytes[0];
        rom[offset + 1 + i * 4+2] = bytes[1];
    }
}

pub fn write_encounters(rom: &mut Vec<u8>, encounters: &RandomizedEncounters) {
    if let Some((offset, slots)) = &encounters.land{
        write_species(rom, *offset, slots);
    }
    if let Some((offset, slots)) = &encounters.water{
        write_species(rom, *offset, slots);
    }
    if let Some((offset, slots)) = &encounters.rock_smash{
        write_species(rom, *offset, slots);
    }
    if let Some((offset, slots)) = &encounters.fishing{
        write_species(rom, *offset, slots);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_read_header() {
        let rom = std::fs::read("C:/Users/cihan/Desktop/Projects/pokeRandomizerWEB/Pokemon - Emerald Version (USA, Europe).gba").unwrap();
        let header = read_header(&rom, 0x552D48);
        let info = read_info(&rom, header.land_mons_offset.unwrap().try_into().unwrap());
        let slots = read_wild_pokemon_slots(&rom, info.wild_pokemon_offset.try_into().unwrap(), 12);
        for pokemon in &slots {
            println!("{}", pokemon.species);
        }
    }

    #[test]
    fn find_route_101() {
        let rom = std::fs::read("C:/Users/cihan/Desktop/Projects/pokeRandomizerWEB/Pokemon - Emerald Version (USA, Europe).gba").unwrap();

        let headers = read_all_headers(&rom, 0x552D48);

        for (i, header) in headers.iter().enumerate() {
            if let Some(offset) = header.land_mons_offset {
                let usize_offset: usize = offset.try_into().unwrap();
                let info = read_info(&rom, usize_offset);
                let wild_offset: usize = info.wild_pokemon_offset.try_into().unwrap();
                let slots = read_wild_pokemon_slots(&rom, wild_offset, 12);
                let species_list: Vec<u16> = slots.iter().map(|p| p.species).collect();
                println!("{}: group={} num={} {:?}", i, header.map_group, header.map_num, species_list);
            }
        }
        for i in 0..20 {
            print!("{:02X} ", rom[0x5507E4 + i]);
        }
        println!();
    }

    #[test]
    fn test_random_encounters() {
        let rom = std::fs::read("C:/Users/cihan/Desktop/Projects/pokeRandomizerWEB/Pokemon - Emerald Version (USA, Europe).gba").unwrap();
        let header: WildPokemonHeader = read_header(&rom, 0x552D48);
        let mut rng = StdRng::seed_from_u64(1);
        let mut rng2 = StdRng::seed_from_u64(2);

        assert_eq!(randomize_encounters(&rom, &header, &mut rng), randomize_encounters(&rom, &header, &mut rng));
        assert_ne!(randomize_encounters(&rom, &header, &mut rng), randomize_encounters(&rom, &header, &mut rng2));  
    }

    #[test]
    fn test_full_rom_randomization() {
        let original = std::fs::read("C:/Users/cihan/Desktop/Projects/pokeRandomizerWEB/Pokemon - Emerald Version (USA, Europe).gba").unwrap();
        let mut randomized = original.clone();
        let mut rng = StdRng::seed_from_u64(1);


        randomize_all_encounters(&mut randomized, 0x552D48, &mut rng);

        let original_headers = read_all_headers(&original, 0x552D48);
        let randomized_headers = read_all_headers(&randomized, 0x552D48);

        let mut changed_count = 0;
        let mut total_checked = 0;

        for (i, (orig_header, rand_header)) in original_headers.iter().zip(randomized_headers.iter()).enumerate() {
            if let (Some(orig_offset), Some(rand_offset)) = (orig_header.land_mons_offset, rand_header.land_mons_offset) {
                let orig_offset: usize = orig_offset.try_into().unwrap();
                let rand_offset: usize = rand_offset.try_into().unwrap();

                let orig_info = read_info(&original, orig_offset);
                let rand_info = read_info(&randomized, rand_offset);

                let orig_slots = read_wild_pokemon_slots(&original, orig_info.wild_pokemon_offset.try_into().unwrap(), 12);
                let rand_slots = read_wild_pokemon_slots(&randomized, rand_info.wild_pokemon_offset.try_into().unwrap(), 12);

                let orig_species: Vec<u16> = orig_slots.iter().map(|p| p.species).collect();
                let rand_species: Vec<u16> = rand_slots.iter().map(|p| p.species).collect();
                let orig_levels: Vec<(u8, u8)> = orig_slots.iter().map(|p| (p.min_level, p.max_level)).collect();
                let rand_levels: Vec<(u8, u8)> = rand_slots.iter().map(|p| (p.min_level, p.max_level)).collect();

                assert_eq!(orig_levels, rand_levels, "Level bei Header {} veraendert — sollte nie passieren", i);
                for s in &rand_species {
                    assert!(*s >= 1 && *s <= 411, "Species {} bei Header {} ausserhalb des gueltigen Bereichs", s, i);
                }

                total_checked += 1;
                if orig_species != rand_species {
                    changed_count += 1;
                }

                println!("{}: original={:?}  randomisiert={:?}", i, orig_species, rand_species);
            }
        }

        println!("{} von {} Land-Tabellen unterscheiden sich vom Original", changed_count, total_checked);
        assert!(changed_count > total_checked / 2, "Zu wenige Maps veraendert — Randomisierung greift vermutlich nicht ueberall");
    }
}

