use rand::rngs::StdRng;

use crate::gen3::constants::GEN3_LEGENDARIES;
use crate::gen3::species_pool::SpeciesPool;

pub mod starters;
pub mod static_encounters;
pub mod trainer_battles;
pub mod wild_encounters;
pub mod constants;
pub mod item_generator;
pub mod obedience;
pub mod save;
pub mod species_pool;
pub mod spoiler_log;
pub mod text;

pub trait HasSpecies {
    fn species(&self) -> u16;
    fn set_species(&mut self, species: u16);
}

/// Reads a little-endian `u16`, the byte order of every Gen 3 value.
pub fn read_u16(rom: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([rom[offset], rom[offset + 1]])
}

/// Writes `value` little-endian at `offset`, the byte order of every Gen 3 value.
pub fn write_u16(rom: &mut [u8], offset: usize, value: u16) {
    rom[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

pub fn set_random<T: HasSpecies>(slots: &mut [T], pool: &SpeciesPool, rng: &mut StdRng) {
    for pokemon in slots {
        pokemon.set_species(pool.pick(pokemon.species(), rng));
    }
}

/// Internal IDs of the 21 legendaries and mythicals, via the ROM's Pokédex order table.
pub fn read_legendary_ids(rom: &[u8], pokedex_order_offset: usize, pokemon_count: usize) -> Vec<u16> {
    (1..=pokemon_count as u16)
        .filter(|&id| GEN3_LEGENDARIES.contains(&read_u16(rom, pokedex_order_offset + (id as usize - 1) * 2)))
        .collect()
}

pub fn read_valid_species(rom: &[u8], pokedex_order_offset: usize, pokemon_count: usize, ban_legendaries: bool) -> Vec<u16> {
    let mut result = Vec::new();
        for i in 1..=pokemon_count{
            let byte_pos = pokedex_order_offset + (i-1)*2;
            let dex_entry = u16::from_le_bytes(rom[byte_pos..byte_pos+2].try_into().unwrap());
            if (1..=386).contains(&dex_entry) && (!ban_legendaries || !GEN3_LEGENDARIES.contains(&dex_entry))  {
                result.push(i as u16);
            }
        }
        result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_valid_species_filters_out_zero_entries() {
        // internal IDs 1..=5, dex entries: 10, 0, 20, 0, 30
        let mut buf = vec![0u8; 10];
        buf[0..2].copy_from_slice(&10u16.to_le_bytes());
        buf[2..4].copy_from_slice(&0u16.to_le_bytes());
        buf[4..6].copy_from_slice(&20u16.to_le_bytes());
        buf[6..8].copy_from_slice(&0u16.to_le_bytes());
        buf[8..10].copy_from_slice(&30u16.to_le_bytes());

        let valid = read_valid_species(&buf, 0, 5, false);

        assert_eq!(valid, vec![1, 3, 5], "must keep the internal IDs, not the dex numbers, and skip zero entries");
    }

    #[test]
    fn read_valid_species_returns_empty_when_every_entry_is_zero() {
        let buf = vec![0u8; 6]; // 3 entries, all zero
        let valid = read_valid_species(&buf, 0, 3, false);
        assert!(valid.is_empty());
    }

    #[test]
    fn read_valid_species_returns_every_id_when_none_are_zero() {
        let mut buf = vec![0u8; 8]; // 4 entries
        for i in 0..4usize {
            buf[i * 2..i * 2 + 2].copy_from_slice(&((i as u16) + 1).to_le_bytes());
        }

        let valid = read_valid_species(&buf, 0, 4, false);

        assert_eq!(valid, vec![1, 2, 3, 4]);
    }

    #[test]
    fn read_valid_species_respects_a_nonzero_table_offset() {
        let mut buf = vec![0xFFu8; 20]; // filler before and after the table
        buf[10..12].copy_from_slice(&5u16.to_le_bytes());
        buf[12..14].copy_from_slice(&0u16.to_le_bytes());

        let valid = read_valid_species(&buf, 10, 2, false);

        assert_eq!(valid, vec![1], "must read from pokedex_order_offset, not from 0");
    }

    #[test]
    fn read_valid_species_stops_exactly_at_pokemon_count() {
        // 3 entries in the table, but only ask for the first 2 -> the 3rd (nonzero) must not appear
        let mut buf = vec![0u8; 6];
        buf[0..2].copy_from_slice(&1u16.to_le_bytes());
        buf[2..4].copy_from_slice(&2u16.to_le_bytes());
        buf[4..6].copy_from_slice(&3u16.to_le_bytes());

        let valid = read_valid_species(&buf, 0, 2, false);

        assert_eq!(valid, vec![1, 2], "must not read past pokemon_count entries");
    }

    #[test]
    #[ignore = "requires a local Emerald (U) ROM file that is not checked into the repo"]
    fn real_emerald_valid_species_excludes_the_placeholder_gap() {
        let rom = crate::read_test_rom(crate::EMERALD_U);
        // Emerald (U): PokedexOrder=0x31DC82, PokemonCount=411
        let valid = read_valid_species(&rom, 0x31DC82, 411, false);

        // internal IDs 252..=276 are empty placeholders between Celebi and Treecko — these showed up as "?" in-game
        for id in 252..=276u16 {
            assert!(!valid.contains(&id), "placeholder internal ID {} must not be a valid species", id);
        }
        assert!(valid.contains(&251), "Celebi (last Gen2 species) must be valid");
        assert!(valid.contains(&277), "Treecko (first Gen3 species) must be valid");
        assert!(valid.contains(&411), "the last internal ID must be valid");
        assert_eq!(valid.len(), 386, "Gen3 has exactly 386 species");
    }

    #[test]
    fn read_valid_species_bans_legendaries_only_when_asked() {
        // internal IDs 1..=3, dex entries: Bulbasaur (1), Mewtwo (150), Rayquaza (384)
        let mut buf = vec![0u8; 6];
        buf[0..2].copy_from_slice(&1u16.to_le_bytes());
        buf[2..4].copy_from_slice(&150u16.to_le_bytes());
        buf[4..6].copy_from_slice(&384u16.to_le_bytes());

        assert_eq!(read_valid_species(&buf, 0, 3, false), vec![1, 2, 3], "without the ban, legendaries stay in");
        assert_eq!(read_valid_species(&buf, 0, 3, true), vec![1], "with the ban, only the non-legendary remains");
    }

    #[test]
    fn read_legendary_ids_maps_dex_numbers_to_internal_ids() {
        // internal IDs 1..=3, dex entries: Bulbasaur (1), Mewtwo (150), Rayquaza (384)
        let mut buf = vec![0u8; 6];
        buf[0..2].copy_from_slice(&1u16.to_le_bytes());
        buf[2..4].copy_from_slice(&150u16.to_le_bytes());
        buf[4..6].copy_from_slice(&384u16.to_le_bytes());
        assert_eq!(read_legendary_ids(&buf, 0, 3), vec![2, 3]);
    }

    #[test]
    #[ignore = "requires a local Emerald (U) ROM file that is not checked into the repo"]
    fn real_emerald_valid_species_without_legendaries() {
        let rom = crate::read_test_rom(crate::EMERALD_U);
        let valid = read_valid_species(&rom, 0x31DC82, 411, true);

        assert_eq!(valid.len(), 365, "386 species minus 21 legendaries");
        assert!(!valid.contains(&150), "Mewtwo (internal ID 150) must be banned");
        assert!(valid.contains(&277), "Treecko must still be valid");
    }
}