//! Gen 3 base stats, for similar strength.

/// Bulbasaur's base stats, types, catch rate and EXP yield are the same in every Gen 3 ROM,
/// so they locate the base stats table, which the ini only lists for Ruby/Sapphire.
const BULBASAUR_SIGNATURE: [u8; 10] = [45, 49, 49, 45, 65, 65, 0x0C, 0x03, 45, 64];
pub const BASE_STATS_ENTRY_SIZE: usize = 28;
/// File offset of the base stats table (entry 0 is the empty species), if found.
pub fn find_base_stats_table(rom: &[u8]) -> Option<usize> {
    let bulbasaur = rom.windows(BULBASAUR_SIGNATURE.len()).position(|w| w == BULBASAUR_SIGNATURE)?;
    bulbasaur.checked_sub(BASE_STATS_ENTRY_SIZE)
}

/// Base stat total per internal species ID `0..=pokemon_count`.
pub fn read_base_stat_totals(rom: &[u8], table_offset: usize, pokemon_count: usize) -> Option<Vec<u16>> {
    (0..=pokemon_count)
        .map(|i| {
            let start = table_offset + i * BASE_STATS_ENTRY_SIZE;
            let stats = rom.get(start..start + 6)?; // HP, Attack, Defense, Speed, Sp. Atk, Sp. Def
            Some(stats.iter().map(|&s| s as u16).sum())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_table_one_entry_before_bulbasaur_and_sums_six_stats() {
        let mut rom = vec![0xFFu8; 4]; // unrelated bytes before the table
        rom.extend_from_slice(&[0; BASE_STATS_ENTRY_SIZE]); // entry 0: empty species
        let mut bulbasaur = BULBASAUR_SIGNATURE.to_vec();
        bulbasaur.resize(BASE_STATS_ENTRY_SIZE, 0);
        rom.extend_from_slice(&bulbasaur);
        let mut ivysaur = vec![60, 62, 63, 60, 80, 80];
        ivysaur.resize(BASE_STATS_ENTRY_SIZE, 0);
        rom.extend_from_slice(&ivysaur);

        let table = find_base_stats_table(&rom).expect("table");
        assert_eq!(table, 4);
        assert_eq!(read_base_stat_totals(&rom, table, 2), Some(vec![0, 318, 405]));
        assert_eq!(read_base_stat_totals(&rom, table, 3), None, "a table running past the ROM is an error");
    }

    #[test]
    #[ignore = "requires local Emerald (U) and Sapphire (U) ROM files that are not checked into the repo"]
    fn finds_the_real_tables() {
        let emerald = crate::read_test_rom(crate::EMERALD_U);
        let table = find_base_stats_table(&emerald).expect("Emerald base stats");
        let totals = read_base_stat_totals(&emerald, table, 411).expect("411 species");
        assert_eq!(table, 0x3203CC);
        assert_eq!(totals[1], 318, "Bulbasaur");
        assert_eq!(totals[411], 425, "Chimecho, the last internal ID");

        // the ini lists the table for Sapphire (U): PokemonStats=0x1FEBA8
        let sapphire = crate::read_test_rom("Pokemon - Sapphire Version (USA).gba");
        assert_eq!(find_base_stats_table(&sapphire), Some(0x1FEBA8));
    }
}
