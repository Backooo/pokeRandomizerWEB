use rand::{Rng, rngs::StdRng};

/// Bulbasaur's base stats, types, catch rate and EXP yield are the same in every Gen 3 ROM,
/// so they locate the base stats table, which the ini only lists for Ruby/Sapphire.
const BULBASAUR_SIGNATURE: [u8; 10] = [45, 49, 49, 45, 65, 65, 0x0C, 0x03, 45, 64];
const BASE_STATS_ENTRY_SIZE: usize = 28;
/// A similar-strength replacement starts within ±10 % of the original's base stat total; the
/// window widens by 5 % until at least this many species qualify (the approach UPR uses).
const MIN_SIMILAR_CANDIDATES: usize = 3;

/// The species a randomizer may pick from.
pub struct SpeciesPool {
    species: Vec<u16>,
    /// Base stat total per internal ID; `Some` when a replacement must be of similar strength.
    base_stat_totals: Option<Vec<u16>>,
}

impl SpeciesPool {
    pub fn new(species: Vec<u16>, base_stat_totals: Option<Vec<u16>>) -> Self {
        SpeciesPool { species, base_stat_totals }
    }

    #[cfg(test)]
    pub fn uniform(species: Vec<u16>) -> Self {
        Self::new(species, None)
    }

    /// Picks the replacement for `original`.
    pub fn pick(&self, original: u16, rng: &mut StdRng) -> u16 {
        let Some(totals) = &self.base_stat_totals else {
            return self.any(rng);
        };
        let total = |species: u16| totals.get(species as usize).copied().unwrap_or(0) as i32;
        let target = total(original);
        if target == 0 {
            return self.any(rng); // no strength to match, e.g. an empty placeholder slot
        }

        let wanted = MIN_SIMILAR_CANDIDATES.min(self.species.len());
        let mut window = target / 10;
        loop {
            let candidates: Vec<u16> =
                self.species.iter().copied().filter(|&s| (total(s) - target).abs() <= window).collect();
            if candidates.len() >= wanted {
                return candidates[rng.gen_range(0..candidates.len())];
            }
            window += (target / 20).max(1);
        }
    }

    // the exact draw every randomizer used before similar strength existed, so seeds stay stable
    fn any(&self, rng: &mut StdRng) -> u16 {
        self.species[rng.gen_range(0..self.species.len())]
    }
}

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
    use rand::SeedableRng;

    #[test]
    fn without_strength_data_the_draw_matches_the_old_uniform_draw() {
        let species: Vec<u16> = (1..387).collect();
        let pool = SpeciesPool::uniform(species.clone());
        let mut rng_pool = StdRng::seed_from_u64(9);
        let mut rng_old = StdRng::seed_from_u64(9);

        for original in 0..200u16 {
            let old = species[rng_old.gen_range(0..species.len())];
            assert_eq!(pool.pick(original, &mut rng_pool), old, "seeds must keep giving the same species");
        }
    }

    // internal IDs 1..=6 with base stat totals 100, 105, 110, 300, 305, 600
    fn strength_pool() -> SpeciesPool {
        SpeciesPool::new((1..=6).collect(), Some(vec![0, 100, 105, 110, 300, 305, 600]))
    }

    #[test]
    fn similar_strength_picks_within_ten_percent_when_enough_species_qualify() {
        let pool = strength_pool();
        for seed in 0..100 {
            let picked = pool.pick(1, &mut StdRng::seed_from_u64(seed));
            assert!([1, 2, 3].contains(&picked), "picked {} for a 100-total original", picked);
        }
    }

    #[test]
    fn similar_strength_widens_the_window_until_three_species_qualify() {
        let pool = strength_pool();
        for seed in 0..100 {
            let picked = pool.pick(6, &mut StdRng::seed_from_u64(seed));
            assert!([4, 5, 6].contains(&picked), "picked {} for a 600-total original", picked);
        }
    }

    #[test]
    fn an_original_without_stats_gets_any_species() {
        let pool = strength_pool();
        let mut seen = Vec::new();
        for seed in 0..200 {
            seen.push(pool.pick(0, &mut StdRng::seed_from_u64(seed)));
        }
        assert!(seen.contains(&1) && seen.contains(&6), "the whole pool must be reachable");
    }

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
