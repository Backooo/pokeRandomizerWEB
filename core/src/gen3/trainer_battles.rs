use rand::rngs::StdRng;
use crate::gen3::HasSpecies;
use crate::gen3::species_pool::SpeciesPool;
use crate::gen3::{read_u16, set_random, write_u16};
use crate::gen3::constants::START_ADDRESS;


pub struct TrainerHeader {
    pub poke_data_type: u8,
    pub num_pokemon: u8,
    pub pokemon_offset: usize,
}

pub struct TrainerPokemon {
    #[allow(dead_code)] // needed for level caps in the spoiler log
    pub level: u8,
    pub species: u16,
}

impl HasSpecies for TrainerPokemon {
    fn species(&self) -> u16 {
        self.species
    }

    fn set_species(&mut self, species: u16) {
        self.species = species;
    }
}

pub fn read_trainer_header(rom: &[u8], offset: usize, entry_size: usize) -> TrainerHeader {
    let poke_data_type = rom[offset];
    // party size and party pointer end every entry; entries are 40 bytes, 32 in Japanese ROMs
    let num_pokemon = rom[offset + entry_size - 8];
    let pointer_pos = offset + entry_size - 4;
    // dummy/unused trainer slots (num_pokemon == 0) store a null pointer here; saturating_sub
    // avoids an underflow panic on those — the offset is never read when num_pokemon is 0 anyway
    let pokemon_offset = u32::from_le_bytes(rom[pointer_pos..pointer_pos + 4].try_into().unwrap())
        .saturating_sub(START_ADDRESS) as usize;

    TrainerHeader { poke_data_type, num_pokemon, pokemon_offset }
}

pub fn read_trainer_pokemon(rom: &[u8], offset: usize) -> TrainerPokemon {
    let level = rom[offset+2];
    let species = u16::from_le_bytes(rom[offset+4..offset+6].try_into().unwrap());

    TrainerPokemon { level, species }
}


pub fn read_trainer_pokemon_slots(rom: &[u8], offset: usize, count: usize, step: usize) -> Vec<TrainerPokemon> {
    let mut slots = Vec::new();
    for i in 0..count {
            slots.push(read_trainer_pokemon(rom, offset + i*step));
        }
    slots
}

pub fn write_trainer_species(rom: &mut Vec<u8>, offset: usize, slots: &[TrainerPokemon], step: usize) {
    for (i, slot) in slots.iter().enumerate() {
        write_u16(rom, offset + i * step + 4, slot.species);
    }
}

pub fn randomize_trainer_slot(rom: &mut Vec<u8>, offset: usize, entry_size: usize, pool: &SpeciesPool, rng: &mut StdRng) {
    let header = read_trainer_header(rom, offset, entry_size);
    let step = if header.poke_data_type & 1 != 0 {16} else {8};
    let count = header.num_pokemon as usize;
    let mut slots = read_trainer_pokemon_slots(rom, header.pokemon_offset, count, step);
    set_random(&mut slots, pool, rng);
    write_trainer_species(rom, header.pokemon_offset, &slots, step);
}

pub fn randomize_all_trainer_battles(rom: &mut Vec<u8>, table_offset: usize, entry_size: usize, trainer_count: usize, pool: &SpeciesPool, rng: &mut StdRng) {
    for i in 0..trainer_count {
        let offset = table_offset + i * entry_size;
        randomize_trainer_slot(rom, offset, entry_size, pool, rng);
    }
}

/// Steven's partner team in the Mossdeep multi battle (Emerald only) lives outside the trainer
/// table: 3 entries of 20 bytes (`species u16`, IV, level, nature, 6 EVs, 4 moves).
pub fn randomize_mossdeep_steven(rom: &mut Vec<u8>, offset: usize, pool: &SpeciesPool, rng: &mut StdRng) {
    for i in 0..3 {
        let pos = offset + i * 20;
        let species = pool.pick(read_u16(rom, pos), rng);
        write_u16(rom, pos, species);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    fn all_species() -> SpeciesPool {
        SpeciesPool::uniform((1..387).collect())
    }

    #[test]
    fn read_trainer_header_parses_fields_and_applies_gba_offset() {
        let mut buf = vec![0xAAu8; 40];
        buf[0] = 3; // poke_data_type
        buf[0x20] = 4; // num_pokemon
        buf[0x24..0x28].copy_from_slice(&0x08123456u32.to_le_bytes());

        let header = read_trainer_header(&buf, 0, 40);

        assert_eq!(header.poke_data_type, 3);
        assert_eq!(header.num_pokemon, 4);
        assert_eq!(header.pokemon_offset, 0x00123456, "GBA pointer must have 0x08000000 subtracted");
    }

    #[test]
    fn read_trainer_header_respects_a_nonzero_base_offset() {
        let mut buf = vec![0xAAu8; 20 + 40];
        buf[20] = 1; // poke_data_type, relative to the trainer's own start
        buf[20 + 0x20] = 6; // num_pokemon
        buf[20 + 0x24..20 + 0x28].copy_from_slice(&0x08000064u32.to_le_bytes());

        let header = read_trainer_header(&buf, 20, 40);

        assert_eq!(header.poke_data_type, 1);
        assert_eq!(header.num_pokemon, 6);
        assert_eq!(header.pokemon_offset, 0x64);
    }

    #[test]
    fn read_trainer_header_reads_party_fields_from_the_end_of_a_32_byte_japanese_entry() {
        // two 32-byte entries; the second one starts where a 40-byte layout would look
        let mut buf = vec![0u8; 64];
        buf[32 - 8] = 2; // num_pokemon of entry 0
        buf[32 - 4..32].copy_from_slice(&0x08000100u32.to_le_bytes());
        buf[32] = 0x99; // entry 1 data at +0x20 of entry 0
        buf[36..40].copy_from_slice(&0x08FFFFFFu32.to_le_bytes()); // entry 1 data at +0x24 of entry 0

        let header = read_trainer_header(&buf, 0, 32);

        assert_eq!(header.num_pokemon, 2);
        assert_eq!(header.pokemon_offset, 0x100);
    }

    #[test]
    fn read_trainer_pokemon_parses_level_and_species_ignoring_iv() {
        let mut buf = vec![0u8; 8];
        buf[0] = 0xFF;
        buf[1] = 0xFF; // IV bytes: must be ignored
        buf[2] = 42; // level
        buf[4..6].copy_from_slice(&300u16.to_le_bytes()); // species

        let mon = read_trainer_pokemon(&buf, 0);

        assert_eq!(mon.level, 42);
        assert_eq!(mon.species, 300);
    }

    #[test]
    fn read_trainer_pokemon_slots_reads_count_entries_with_an_8_byte_step() {
        let mut buf = vec![0u8; 8 * 3];
        for i in 0..3usize {
            buf[i * 8 + 2] = (10 + i) as u8;
            buf[i * 8 + 4..i * 8 + 6].copy_from_slice(&(100 + i as u16).to_le_bytes());
        }

        let slots = read_trainer_pokemon_slots(&buf, 0, 3, 8);

        assert_eq!(slots.len(), 3);
        for i in 0..3 {
            assert_eq!(slots[i].level, (10 + i) as u8, "entry {} level", i);
            assert_eq!(slots[i].species, 100 + i as u16, "entry {} species", i);
        }
    }

    #[test]
    fn read_trainer_pokemon_slots_respects_a_16_byte_step() {
        // a fixed 8-byte step here would read species from the middle of the moves array
        let mut buf = vec![0u8; 16 * 2];
        buf[2] = 5;
        buf[4..6].copy_from_slice(&50u16.to_le_bytes());
        buf[16 + 2] = 6;
        buf[16 + 4..16 + 6].copy_from_slice(&51u16.to_le_bytes());

        let slots = read_trainer_pokemon_slots(&buf, 0, 2, 16);

        assert_eq!(slots.len(), 2);
        assert_eq!(slots[0].level, 5);
        assert_eq!(slots[0].species, 50);
        assert_eq!(slots[1].level, 6);
        assert_eq!(slots[1].species, 51);
    }

    #[test]
    fn write_trainer_species_only_touches_species_bytes() {
        let mut rom = vec![0xAAu8; 16]; // two 8-byte entries
        let slots = vec![
            TrainerPokemon { level: 1, species: 0x1234 },
            TrainerPokemon { level: 1, species: 0x5678 },
        ];

        write_trainer_species(&mut rom, 0, &slots, 8);

        // everything before the species field (IV, level) must stay untouched
        assert_eq!(&rom[0..4], &[0xAA, 0xAA, 0xAA, 0xAA]);
        assert_eq!(&rom[8..12], &[0xAA, 0xAA, 0xAA, 0xAA]);
        // species bytes must be overwritten
        assert_eq!(&rom[4..6], &0x1234u16.to_le_bytes());
        assert_eq!(&rom[12..14], &0x5678u16.to_le_bytes());
        // trailing padding bytes of each entry must stay untouched
        assert_eq!(&rom[6..8], &[0xAA, 0xAA]);
        assert_eq!(&rom[14..16], &[0xAA, 0xAA]);
    }

    #[test]
    fn randomize_trainer_slot_keeps_level_but_randomizes_species() {
        // header at file offset 0, its party placed right after it at file offset 40
        let mut rom = vec![0u8; 40 + 16];
        rom[0] = 0; // poke_data_type: no items, no custom moves -> 8-byte step
        rom[0x20] = 2; // num_pokemon
        rom[0x24..0x28].copy_from_slice(&(START_ADDRESS + 40).to_le_bytes());

        rom[40 + 2] = 5;
        rom[40 + 4..40 + 6].copy_from_slice(&1u16.to_le_bytes());
        rom[48 + 2] = 10;
        rom[48 + 4..48 + 6].copy_from_slice(&2u16.to_le_bytes());

        let mut rng = StdRng::seed_from_u64(1);
        randomize_trainer_slot(&mut rom, 0, 40, &all_species(), &mut rng);

        let slots = read_trainer_pokemon_slots(&rom, 40, 2, 8);
        assert_eq!(slots[0].level, 5, "level must never change");
        assert_eq!(slots[1].level, 10, "level must never change");
        for slot in &slots {
            assert!(slot.species >= 1 && slot.species < 387, "species {} out of valid range", slot.species);
        }
    }

    #[test]
    fn randomize_trainer_slot_is_deterministic_for_the_same_seed() {
        let build_rom = || {
            let mut rom = vec![0u8; 40 + 8];
            rom[0] = 0;
            rom[0x20] = 1;
            rom[0x24..0x28].copy_from_slice(&(START_ADDRESS + 40).to_le_bytes());
            rom[40 + 2] = 7;
            rom[40 + 4..40 + 6].copy_from_slice(&1u16.to_le_bytes());
            rom
        };

        let mut rom_a = build_rom();
        let mut rng_a = StdRng::seed_from_u64(9);
        randomize_trainer_slot(&mut rom_a, 0, 40, &all_species(), &mut rng_a);

        let mut rom_b = build_rom();
        let mut rng_b = StdRng::seed_from_u64(9);
        randomize_trainer_slot(&mut rom_b, 0, 40, &all_species(), &mut rng_b);

        assert_eq!(rom_a, rom_b, "same seed must produce the same randomized bytes");
    }

    #[test]
    fn randomize_all_trainer_battles_processes_every_trainer_in_the_table() {
        let mut rom = vec![0u8; 96];
        let entry_size = 40usize;
        let table_offset = 0usize;

        for i in 0..2usize {
            let header_offset = table_offset + i * entry_size;
            rom[header_offset] = 0; // poke_data_type
            rom[header_offset + 0x20] = 1; // num_pokemon
            let party_offset = 80 + i * 8;
            rom[header_offset + 0x24..header_offset + 0x28]
                .copy_from_slice(&(START_ADDRESS + party_offset as u32).to_le_bytes());
            rom[party_offset + 2] = 7; // level
            rom[party_offset + 4..party_offset + 6].copy_from_slice(&1u16.to_le_bytes());
        }

        let mut rng = StdRng::seed_from_u64(3);
        randomize_all_trainer_battles(&mut rom, table_offset, entry_size, 2, &all_species(), &mut rng);

        for i in 0..2usize {
            let party_offset = 80 + i * 8;
            let mon = read_trainer_pokemon(&rom, party_offset);
            assert_eq!(mon.level, 7, "trainer {}: level must not change", i);
            assert!(mon.species >= 1 && mon.species < 387, "trainer {}: species out of valid range", i);
        }
    }

    #[test]
    fn randomize_mossdeep_steven_only_touches_the_three_species_fields() {
        let mut rom = vec![0xAAu8; 2 + 3 * 20 + 2];
        let mut rng = StdRng::seed_from_u64(5);

        randomize_mossdeep_steven(&mut rom, 2, &SpeciesPool::uniform(vec![7]), &mut rng);

        let mut expected = vec![0xAAu8; rom.len()];
        for i in 0..3 {
            expected[2 + i * 20..2 + i * 20 + 2].copy_from_slice(&7u16.to_le_bytes());
        }
        assert_eq!(rom, expected, "IV, level, nature, EVs and moves must stay untouched");
    }

    #[test]
    #[ignore = "requires a local Emerald (U) ROM file that is not checked into the repo"]
    fn randomize_all_trainer_battles_against_a_real_rom_preserves_levels() {
        let original = crate::read_test_rom(crate::EMERALD_U);
        let mut randomized = original.clone();
        let valid_species = crate::gen3::read_valid_species(&original, 0x31DC82, 411, false);
        let mut rng = StdRng::seed_from_u64(1);

        // Emerald (U): TrainerData=0x310030, TrainerEntrySize=40, TrainerCount=0x357
        let table_offset = 0x310030;
        let entry_size = 40;
        let trainer_count = 0x357;

        let pool = SpeciesPool::uniform(valid_species.clone());
        randomize_all_trainer_battles(&mut randomized, table_offset, entry_size, trainer_count, &pool, &mut rng);

        let mut changed_count = 0;
        for i in 0..trainer_count {
            let offset = table_offset + i * entry_size;
            let orig_header = read_trainer_header(&original, offset, entry_size);
            let rand_header = read_trainer_header(&randomized, offset, entry_size);
            let step = if orig_header.poke_data_type & 1 != 0 { 16 } else { 8 };

            let orig_slots = read_trainer_pokemon_slots(&original, orig_header.pokemon_offset, orig_header.num_pokemon as usize, step);
            let rand_slots = read_trainer_pokemon_slots(&randomized, rand_header.pokemon_offset, rand_header.num_pokemon as usize, step);

            let orig_levels: Vec<u8> = orig_slots.iter().map(|p| p.level).collect();
            let rand_levels: Vec<u8> = rand_slots.iter().map(|p| p.level).collect();
            assert_eq!(orig_levels, rand_levels, "trainer {}: levels must never change", i);

            for s in &rand_slots {
                assert!(valid_species.contains(&s.species), "trainer {}: species {} is not a valid internal species ID", i, s.species);
            }

            let orig_species: Vec<u16> = orig_slots.iter().map(|p| p.species).collect();
            let rand_species: Vec<u16> = rand_slots.iter().map(|p| p.species).collect();
            if orig_species != rand_species {
                changed_count += 1;
            }
        }

        println!("{} of {} trainers had at least one species changed", changed_count, trainer_count);
        assert!(changed_count > trainer_count / 2, "too few trainers changed — randomization likely isn't reaching everywhere");
    }
}
