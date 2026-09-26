use crc32fast::hash;
use rand::SeedableRng;
use rand::Rng;
use rand::rngs::StdRng;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::JsValue;
use crate::gen3::HasSpecies;
use crate::gen3::constants::START_ADDRESS;
use crate::gen3::set_random;
use crate::rom_registry::*;
use crate::gen3::starters::randomize_starters;

impl HasSpecies for WildPokemon {
    fn set_species(&mut self, species: u16) {
        self.species = species;
    }
}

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
    let land_mons_offset = if land_mons_offset_raw == 0 { None } else {Some(land_mons_offset_raw - START_ADDRESS)};
    let water_mons_offset_raw = u32::from_le_bytes(rom[offset+8..offset+12].try_into().unwrap());
    let water_mons_offset = if water_mons_offset_raw == 0 { None } else {Some(water_mons_offset_raw - START_ADDRESS)};
    let rock_smash_mons_offset_raw = u32::from_le_bytes(rom[offset+12..offset+16].try_into().unwrap());
    let rock_smash_mons_offset = if rock_smash_mons_offset_raw == 0 { None } else {Some(rock_smash_mons_offset_raw - START_ADDRESS)};
    let fishing_mons_offset_raw = u32::from_le_bytes(rom[offset+16..offset+20].try_into().unwrap());
    let fishing_mons_offset = if fishing_mons_offset_raw == 0 { None } else {Some(fishing_mons_offset_raw - START_ADDRESS)};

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
    let wild_pokemon_offset = u32::from_le_bytes(rom[offset+4..offset+8].try_into().unwrap()) - START_ADDRESS;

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

pub fn randomize_encounters(rom: &[u8], header: &WildPokemonHeader, valid_species: &[u16], rng: &mut StdRng) -> RandomizedEncounters {
    let land = if let Some((land_offset, mut l)) = read_encounter(rom, header.land_mons_offset, 12) {
        set_random(&mut l, valid_species, rng);
        Some((land_offset, l))
    } else {
        None
    };
    let water = if let Some((water_offset, mut w)) = read_encounter(rom, header.water_mons_offset,5) {
        set_random(&mut w, valid_species, rng);
        Some((water_offset, w))
    } else {
        None
    };
    let rock_smash = if let Some((rock_offset, mut r)) = read_encounter(rom, header.rock_smash_mons_offset, 5) {
        set_random(&mut r, valid_species, rng);
        Some((rock_offset, r))
    } else {
        None
    };
    let fishing = if let Some((fishing_offset, mut f)) = read_encounter(rom, header.fishing_mons_offset, 10) {
        set_random(&mut f, valid_species, rng);
        Some((fishing_offset, f))
    } else {
        None
    };
    RandomizedEncounters { land, water, rock_smash, fishing }
}

pub fn randomize_all_encounters(rom: &mut Vec<u8>, table_offset: usize, valid_species: &[u16], rng: &mut StdRng) {
    let headers = read_all_headers(rom, table_offset);
    for header in &headers{
        let encounters = randomize_encounters(rom, &header, valid_species, rng);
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
    #[ignore = "requires a local Emerald (U) ROM file that is not checked into the repo"]
    fn test_read_header() {
        let rom = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../roms/Pokemon - Emerald Version (USA, Europe).gba")).unwrap();
        let header = read_header(&rom, 0x552D48);
        let info = read_info(&rom, header.land_mons_offset.unwrap().try_into().unwrap());
        let slots = read_wild_pokemon_slots(&rom, info.wild_pokemon_offset.try_into().unwrap(), 12);
        for pokemon in &slots {
            println!("{}", pokemon.species);
        }
    }

    #[test]
    #[ignore = "requires a local Emerald (U) ROM file that is not checked into the repo"]
    fn find_route_101() {
        let rom = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../roms/Pokemon - Emerald Version (USA, Europe).gba")).unwrap();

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
    #[ignore = "requires a local Emerald (U) ROM file that is not checked into the repo"]
    fn test_random_encounters() {
        let rom = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../roms/Pokemon - Emerald Version (USA, Europe).gba")).unwrap();
        let header: WildPokemonHeader = read_header(&rom, 0x552D48);
        let valid_species = crate::gen3::read_valid_species(&rom, 0x31DC82, 411);

        let mut rng_a1 = StdRng::seed_from_u64(1);
        let result_a1 = randomize_encounters(&rom, &header, &valid_species, &mut rng_a1);
        let mut rng_a2 = StdRng::seed_from_u64(1);
        let result_a2 = randomize_encounters(&rom, &header, &valid_species, &mut rng_a2);
        assert_eq!(result_a1, result_a2, "same seed must produce the same result");

        let mut rng_b = StdRng::seed_from_u64(2);
        let result_b = randomize_encounters(&rom, &header, &valid_species, &mut rng_b);
        assert_ne!(result_a1, result_b, "different seeds should usually produce different results");
    }

    #[test]
    #[ignore = "requires a local Emerald (U) ROM file that is not checked into the repo"]
    fn test_full_rom_randomization() {
        let original = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../roms/Pokemon - Emerald Version (USA, Europe).gba")).unwrap();
        let mut randomized = original.clone();
        let valid_species = crate::gen3::read_valid_species(&original, 0x31DC82, 411);
        let mut rng = StdRng::seed_from_u64(1);

        randomize_all_encounters(&mut randomized, 0x552D48, &valid_species, &mut rng);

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
                    assert!(valid_species.contains(s), "Species {} bei Header {} ist keine gueltige interne Species-ID", s, i);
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

    // The tests below use synthetic byte buffers instead of a real ROM file, so they
    // run without any external dependency and can pin down exact edge cases.

    #[test]
    fn read_header_applies_gba_pointer_offset_and_zero_becomes_none() {
        let mut buf = vec![0u8; 20];
        buf[0] = 3; // map_group
        buf[1] = 7; // map_num
        buf[4..8].copy_from_slice(&0x08123456u32.to_le_bytes()); // land
        buf[8..12].copy_from_slice(&0u32.to_le_bytes()); // water: absent
        buf[12..16].copy_from_slice(&0x08222222u32.to_le_bytes()); // rock smash
        buf[16..20].copy_from_slice(&0x08333333u32.to_le_bytes()); // fishing

        let header = read_header(&buf, 0);

        assert_eq!(header.map_group, 3);
        assert_eq!(header.map_num, 7);
        assert_eq!(header.land_mons_offset, Some(0x00123456));
        assert_eq!(header.water_mons_offset, None, "a zero pointer must decode to None, not 0 - START_ADDRESS");
        assert_eq!(header.rock_smash_mons_offset, Some(0x00222222));
        assert_eq!(header.fishing_mons_offset, Some(0x00333333));
    }

    #[test]
    fn read_wild_pokemon_parses_levels_and_species() {
        let buf = [5u8, 10, 0x2C, 0x01]; // species = 0x012C = 300
        let mon = read_wild_pokemon(&buf, 0);
        assert_eq!(mon.min_level, 5);
        assert_eq!(mon.max_level, 10);
        assert_eq!(mon.species, 300);
    }

    #[test]
    fn read_wild_pokemon_slots_reads_the_requested_count() {
        let mut buf = Vec::new();
        for i in 0..12u8 {
            buf.extend_from_slice(&[i, i + 1, i, 0]);
        }
        let slots = read_wild_pokemon_slots(&buf, 0, 12);
        assert_eq!(slots.len(), 12);
        assert_eq!(slots[5].min_level, 5);
        assert_eq!(slots[5].max_level, 6);
        assert_eq!(slots[5].species, 5);
    }

    #[test]
    fn read_all_headers_stops_at_the_terminator() {
        let mut buf = Vec::new();
        for map_num in 0..3u8 {
            buf.push(0); // map_group
            buf.push(map_num);
            buf.extend_from_slice(&[0u8; 18]); // rest of the 20-byte header, zero pointers
        }
        buf.push(0xFF); // terminator: map_group = 0xFF
        buf.extend_from_slice(&[0u8; 19]);

        let headers = read_all_headers(&buf, 0);
        assert_eq!(headers.len(), 3, "must stop at the 0xFF terminator and not read past it");
    }

    #[test]
    fn set_random_changes_species_but_not_levels() {
        let mut slots = vec![
            WildPokemon { min_level: 5, max_level: 10, species: 1 },
            WildPokemon { min_level: 20, max_level: 25, species: 2 },
        ];
        let valid_species: Vec<u16> = (1..387).collect();
        let mut rng = StdRng::seed_from_u64(1);
        set_random(&mut slots, &valid_species, &mut rng);

        assert_eq!(slots[0].min_level, 5);
        assert_eq!(slots[0].max_level, 10);
        assert_eq!(slots[1].min_level, 20);
        assert_eq!(slots[1].max_level, 25);
        for slot in &slots {
            assert!(slot.species >= 1 && slot.species < 387, "species {} out of valid range 1..387", slot.species);
        }
    }

    #[test]
    fn write_species_only_touches_species_bytes_not_level_bytes() {
        let mut rom = vec![0xAAu8; 16];
        let slots = vec![
            WildPokemon { min_level: 1, max_level: 2, species: 0x1234 },
            WildPokemon { min_level: 1, max_level: 2, species: 0x5678 },
        ];
        write_species(&mut rom, 0, &slots);

        // level bytes of each 4-byte slot must remain untouched
        assert_eq!(rom[0], 0xAA);
        assert_eq!(rom[1], 0xAA);
        assert_eq!(rom[4], 0xAA);
        assert_eq!(rom[5], 0xAA);
        // species bytes must be overwritten with the slot's species
        assert_eq!(&rom[2..4], &0x1234u16.to_le_bytes());
        assert_eq!(&rom[6..8], &0x5678u16.to_le_bytes());
    }
}

