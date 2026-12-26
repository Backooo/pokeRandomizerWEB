use crate::gen3::constants::START_ADDRESS;
use crate::tables::{Kind, Slot, Table, Width};

pub struct WildPokemonHeader {
    pub map_group: u8,
    pub map_num: u8,
    pub land_mons_offset: Option<u32>,
    pub water_mons_offset: Option<u32>,
    pub rock_smash_mons_offset: Option<u32>,
    pub fishing_mons_offset: Option<u32>,
}

impl WildPokemonHeader {
    /// Each encounter type's info offset with its slot count: land, water, rock smash, fishing.
    pub fn encounter_types(&self) -> [(Option<u32>, usize); 4] {
        [
            (self.land_mons_offset, 12),
            (self.water_mons_offset, 5),
            (self.rock_smash_mons_offset, 5),
            (self.fishing_mons_offset, 10),
        ]
    }
}

pub struct WildPokemonInfo {
    pub wild_pokemon_offset: u32,
}

pub struct WildPokemon {
    pub min_level: u8,
    pub max_level: u8,
    pub species: u16,
}

/// Reads a GBA pointer as a file offset; a null pointer means the map has no such table.
fn read_pointer(rom: &[u8], offset: usize) -> Option<u32> {
    let raw = u32::from_le_bytes(rom[offset..offset + 4].try_into().unwrap());
    if raw == 0 { None } else { Some(raw - START_ADDRESS) }
}

pub fn read_header(rom: &[u8], offset: usize) -> WildPokemonHeader {
    WildPokemonHeader {
        map_group: rom[offset],
        map_num: rom[offset + 1],
        land_mons_offset: read_pointer(rom, offset + 4),
        water_mons_offset: read_pointer(rom, offset + 8),
        rock_smash_mons_offset: read_pointer(rom, offset + 12),
        fishing_mons_offset: read_pointer(rom, offset + 16),
    }
}

pub fn read_info(rom: &[u8], offset: usize) -> WildPokemonInfo {
    let wild_pokemon_offset = u32::from_le_bytes(rom[offset+4..offset+8].try_into().unwrap()) - START_ADDRESS;

    WildPokemonInfo { wild_pokemon_offset }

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
        if header.map_group == 0xFF {
            break;
        }
        headers.push(header);
        index += 1;
    }
    headers
}

/// Every map's slots as encounter tables, map by map: land, water, Rock Smash, fishing. Unique
/// wild Pokémon then goes by kind, grass first, where a Nuzlocke's first encounter usually is.
/// `banned` is a species no slot may get (FRLG: Unown).
pub fn encounter_tables(rom: &[u8], table_offset: usize, banned: Option<u16>) -> Vec<Table> {
    let kinds = [Kind::Grass, Kind::Surfing, Kind::RockSmash, Kind::Fishing];
    let mut tables = Vec::new();
    for header in read_all_headers(rom, table_offset) {
        for ((info_offset, count), kind) in header.encounter_types().into_iter().zip(kinds) {
            let Some(info_offset) = info_offset else { continue };
            let slots_offset = read_info(rom, info_offset as usize).wild_pokemon_offset as usize;
            // 4 bytes per slot: min level, max level, u16 species
            let slots = (0..count).map(|i| Slot { offset: slots_offset + i * 4 + 2, width: Width::U16 }).collect();
            tables.push(Table { kind, slots, banned: banned.into_iter().collect() });
        }
    }
    tables
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    use rand::SeedableRng;
    use rand::rngs::StdRng;

    use crate::species_pool::SpeciesPool;
    use crate::tables::randomize_tables;

    fn randomize(rom: &mut [u8], pool: &SpeciesPool, seed: u64, unique: bool) {
        let tables = encounter_tables(rom, 0x552D48, None);
        randomize_tables(rom, &tables, pool, &mut StdRng::seed_from_u64(seed), unique);
    }

    #[test]
    #[ignore = "requires a local Emerald (U) ROM file that is not checked into the repo"]
    fn test_read_header() {
        let rom = crate::read_test_rom(crate::EMERALD_U);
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
        let rom = crate::read_test_rom(crate::EMERALD_U);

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
        let rom = crate::read_test_rom(crate::EMERALD_U);
        let pool = SpeciesPool::uniform(crate::gen3::read_valid_species(&rom, 0x31DC82, 411, false));
        let randomized = |seed| {
            let mut out = rom.clone();
            randomize(&mut out, &pool, seed, false);
            out
        };

        // assert! instead of assert_eq!, which would print 16 MB on failure
        assert!(randomized(1) == randomized(1), "same seed must produce the same result");
        assert!(randomized(1) != randomized(2), "different seeds should usually produce different results");
    }

    #[test]
    #[ignore = "requires a local Emerald (U) ROM file that is not checked into the repo"]
    fn test_full_rom_randomization() {
        let original = crate::read_test_rom(crate::EMERALD_U);
        let mut randomized = original.clone();
        let valid_species = crate::gen3::read_valid_species(&original, 0x31DC82, 411, false);
        randomize(&mut randomized, &SpeciesPool::uniform(valid_species.clone()), 1, false);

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

    #[test]
    #[ignore = "requires a local Emerald (U) ROM file that is not checked into the repo"]
    fn unique_encounters_give_every_grass_table_its_own_species_while_the_pool_lasts() {
        let mut rom = crate::read_test_rom(crate::EMERALD_U);
        let pool = SpeciesPool::uniform(crate::gen3::read_valid_species(&rom, 0x31DC82, 411, false));
        randomize(&mut rom, &pool, 3, true);

        let mut seen: HashSet<u16> = HashSet::new();
        let mut tables = 0;
        for header in read_all_headers(&rom, 0x552D48) {
            let Some(land) = header.land_mons_offset else { continue };
            let slots = read_wild_pokemon_slots(&rom, read_info(&rom, land as usize).wild_pokemon_offset as usize, 12);
            let species: HashSet<u16> = slots.iter().map(|s| s.species).collect();
            if seen.len() + species.len() > pool.species().len() {
                break; // the pool ran out, a second round may repeat species
            }
            assert!(seen.is_disjoint(&species), "grass table {} repeats a species from an earlier one", tables);
            seen.extend(species);
            tables += 1;
        }
        assert!(tables > 50, "only {} grass tables checked", tables);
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
}
