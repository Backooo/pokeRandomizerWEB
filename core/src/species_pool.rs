use rand::{Rng, rngs::StdRng};

/// A similar-strength replacement starts within ±10 % of the original's base stat total; the
/// window widens by 5 % until at least this many species qualify (the approach UPR uses).
const MIN_SIMILAR_CANDIDATES: usize = 3;
/// Legendaries and mythicals by National Dex number, Gen 1 to 5. A game's own species never
/// reach past its last generation, so one list serves every game.
pub const LEGENDARIES: [u16; 48] = [
    144, 145, 146, 150, 151, 243, 244, 245, 249, 250, 251, 377, 378, 379, 380, 381, 382, 383, 384, 385, 386,
    480, 481, 482, 483, 484, 485, 486, 487, 488, 489, 490, 491, 492, 493, 494, 638, 639, 640, 641, 642, 643,
    644, 645, 646, 647, 648, 649,
];

/// The species a randomizer may pick from.
pub struct SpeciesPool {
    species: Vec<u16>,
    /// Base stat total per internal ID; `Some` when a replacement must be of similar strength.
    base_stat_totals: Option<Vec<u16>>,
    /// Internal IDs of the legendaries; `Some` when legendaries only swap with legendaries.
    legendaries: Option<Vec<u16>>,
}

impl SpeciesPool {
    pub fn new(species: Vec<u16>, base_stat_totals: Option<Vec<u16>>, legendaries: Option<Vec<u16>>) -> Self {
        SpeciesPool { species, base_stat_totals, legendaries }
    }

    #[cfg(test)]
    pub fn uniform(species: Vec<u16>) -> Self {
        Self::new(species, None, None)
    }

    pub fn species(&self) -> &[u16] {
        &self.species
    }

    /// The same pool without `banned`, for places that must never get it (unless it is all there is).
    pub fn without(&self, banned: &[u16]) -> SpeciesPool {
        let species: Vec<u16> = self.species.iter().copied().filter(|s| !banned.contains(s)).collect();
        SpeciesPool {
            species: if species.is_empty() { self.species.clone() } else { species },
            base_stat_totals: self.base_stat_totals.clone(),
            legendaries: self.legendaries.clone(),
        }
    }

    /// Picks the replacement for `original`.
    pub fn pick(&self, original: u16, rng: &mut StdRng) -> u16 {
        match self.legendaries {
            None => self.pick_among(&self.species, original, rng),
            Some(_) => self.pick_where(original, rng, |_| true),
        }
    }

    /// Like `pick`, but only from species `allowed` accepts (e.g. ones not used yet), unless
    /// none of the right kind is left; then it falls back to any species of the right kind.
    pub fn pick_where(&self, original: u16, rng: &mut StdRng, allowed: impl Fn(u16) -> bool) -> u16 {
        let same_kind = |s: u16| self.legendaries.as_ref().is_none_or(|l| l.contains(&s) == l.contains(&original));
        let keep = |filter: &dyn Fn(u16) -> bool| -> Vec<u16> { self.species.iter().copied().filter(|&s| filter(s)).collect() };
        let mut candidates = keep(&|s| same_kind(s) && allowed(s));
        if candidates.is_empty() {
            candidates = keep(&same_kind);
        }
        if candidates.is_empty() {
            candidates = self.species.clone(); // no legendary left to swap in, e.g. all banned
        }
        self.pick_among(&candidates, original, rng)
    }

    fn pick_among(&self, candidates: &[u16], original: u16, rng: &mut StdRng) -> u16 {
        // with no strength to match, this is the exact draw the randomizers always made, so seeds stay stable
        let Some(totals) = &self.base_stat_totals else {
            return draw(candidates, rng);
        };
        let total = |species: u16| totals.get(species as usize).copied().unwrap_or(0) as i32;
        let target = total(original);
        if target == 0 {
            return draw(candidates, rng); // e.g. an empty placeholder slot
        }

        let wanted = MIN_SIMILAR_CANDIDATES.min(candidates.len());
        let mut window = target / 10;
        loop {
            let similar: Vec<u16> =
                candidates.iter().copied().filter(|&s| (total(s) - target).abs() <= window).collect();
            if similar.len() >= wanted {
                return draw(&similar, rng);
            }
            window += (target / 20).max(1);
        }
    }
}

/// One uniform draw. The range is `u32` because a `usize` range samples a word of the platform's
/// width: the 32-bit WASM build and 64-bit native tests would draw different species.
fn draw(items: &[u16], rng: &mut StdRng) -> u16 {
    items[rng.gen_range(0..items.len() as u32) as usize]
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
            let old = species[rng_old.gen_range(0..species.len() as u32) as usize];
            assert_eq!(pool.pick(original, &mut rng_pool), old, "seeds must keep giving the same species");
        }
    }

    // internal IDs 1..=6 with base stat totals 100, 105, 110, 300, 305, 600
    fn strength_pool() -> SpeciesPool {
        SpeciesPool::new((1..=6).collect(), Some(vec![0, 100, 105, 110, 300, 305, 600]), None)
    }

    #[test]
    fn legendaries_only_swap_with_legendaries() {
        let pool = SpeciesPool::new((1..=10).collect(), None, Some(vec![9, 10]));
        for seed in 0..100 {
            let mut rng = StdRng::seed_from_u64(seed);
            assert!([9, 10].contains(&pool.pick(10, &mut rng)), "a legendary must get a legendary");
            assert!(pool.pick(1, &mut rng) <= 8, "a regular Pokémon must not get a legendary");
        }
    }

    #[test]
    fn legendary_slots_fall_back_to_regular_species_when_none_are_in_the_pool() {
        // legendaries banned: 9 and 10 are not in the pool, but still known as legendaries
        let pool = SpeciesPool::new((1..=8).collect(), None, Some(vec![9, 10]));
        assert!(pool.pick(10, &mut StdRng::seed_from_u64(1)) <= 8);
    }

    #[test]
    fn pick_where_prefers_allowed_species_and_falls_back_when_none_are_left() {
        let pool = SpeciesPool::uniform((1..=6).collect());
        for seed in 0..50 {
            let mut rng = StdRng::seed_from_u64(seed);
            assert!(pool.pick_where(1, &mut rng, |s| s > 4) > 4);
            assert!((1..=6).contains(&pool.pick_where(1, &mut rng, |_| false)), "nothing allowed: any species");
        }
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


}
