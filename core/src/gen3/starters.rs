use rand::rngs::StdRng;
use crate::gen3::species_pool::SpeciesPool;
use crate::gen3::{read_u16, write_u16};

pub fn randomize_starters(rom: &mut Vec<u8>, offset: usize, pool: &SpeciesPool, rng: &mut StdRng) {
    for i in 0..3 {
        let pos = offset + i * 2;
        let species = pool.pick(read_u16(rom, pos), rng);
        write_u16(rom, pos, species);
    }
}

/// Start of each Poké Ball script's species, relative to `StarterPokemon` (UPR-FVX `Gen3Constants`).
const FRLG_STARTER_OFFSETS: [usize; 3] = [0, 515, 461];

/// Where the three starters' species sit, for reading them back.
pub fn starter_offsets(offset: usize, is_frlg: bool) -> [usize; 3] {
    if is_frlg { FRLG_STARTER_OFFSETS.map(|o| offset + o) } else { [offset, offset + 2, offset + 4] }
}
/// 5 bytes after its own species, each script names the rival's pick: the next starter.
const FRLG_RIVAL_PICK_OFFSET: usize = 5;

pub fn randomize_frlg_starters(rom: &mut Vec<u8>, offset: usize, pool: &SpeciesPool, rng: &mut StdRng) {
    let starters: Vec<u16> =
        FRLG_STARTER_OFFSETS.iter().map(|ball| pool.pick(read_u16(rom, offset + ball), rng)).collect();
    for (i, ball_offset) in FRLG_STARTER_OFFSETS.iter().enumerate() {
        write_u16(rom, offset + ball_offset, starters[i]);
        write_u16(rom, offset + ball_offset + FRLG_RIVAL_PICK_OFFSET, starters[(i + 1) % 3]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    fn species_at(rom: &[u8], offset: usize) -> u16 {
        u16::from_le_bytes([rom[offset], rom[offset + 1]])
    }

    fn all_species() -> SpeciesPool {
        SpeciesPool::uniform((1..387).collect())
    }

    #[test]
    fn writes_three_species_within_valid_range() {
        for seed in 0..50 {
            let mut rom = vec![0u8; 32];
            let mut rng = StdRng::seed_from_u64(seed);
            randomize_starters(&mut rom, 10, &all_species(), &mut rng);

            for slot in 0..3 {
                let species = species_at(&rom, 10 + slot * 2);
                assert!(species >= 1 && species < 387, "species {} out of valid range 1..387", species);
            }
        }
    }

    #[test]
    fn only_picks_from_the_given_valid_species() {
        let mut rom = vec![0u8; 32];
        let mut rng = StdRng::seed_from_u64(11);
        let valid_species = SpeciesPool::uniform(vec![7, 13]);

        randomize_starters(&mut rom, 10, &valid_species, &mut rng);

        for slot in 0..3 {
            let species = species_at(&rom, 10 + slot * 2);
            assert!(species == 7 || species == 13, "species {} was not one of the valid entries", species);
        }
    }

    #[test]
    fn same_seed_is_deterministic() {
        let mut rom_a = vec![0u8; 32];
        let mut rom_b = vec![0u8; 32];
        randomize_starters(&mut rom_a, 10, &all_species(), &mut StdRng::seed_from_u64(42));
        randomize_starters(&mut rom_b, 10, &all_species(), &mut StdRng::seed_from_u64(42));
        assert_eq!(rom_a, rom_b);
    }

    #[test]
    fn different_seeds_usually_produce_different_starters() {
        let mut rom_a = vec![0u8; 32];
        let mut rom_b = vec![0u8; 32];
        randomize_starters(&mut rom_a, 10, &all_species(), &mut StdRng::seed_from_u64(1));
        randomize_starters(&mut rom_b, 10, &all_species(), &mut StdRng::seed_from_u64(2));
        assert_ne!(rom_a, rom_b);
    }

    #[test]
    fn only_touches_the_six_target_bytes() {
        let mut rom = vec![0xAAu8; 32];
        randomize_starters(&mut rom, 10, &all_species(), &mut StdRng::seed_from_u64(7));

        assert!(rom[..10].iter().all(|&b| b == 0xAA), "bytes before the starter offset were touched");
        assert!(rom[16..].iter().all(|&b| b == 0xAA), "bytes after the 6-byte starter window were touched");
    }

    #[test]
    fn frlg_writes_each_starter_to_its_ball_and_as_the_previous_balls_rival_pick() {
        let mut rom = vec![0xAAu8; 600];
        randomize_frlg_starters(&mut rom, 10, &all_species(), &mut StdRng::seed_from_u64(3));

        let first = species_at(&rom, 10);
        let second = species_at(&rom, 10 + 515);
        let third = species_at(&rom, 10 + 461);
        assert_eq!(species_at(&rom, 10 + 5), second, "ball 1 names starter 2 as the rival's pick");
        assert_eq!(species_at(&rom, 10 + 515 + 5), third, "ball 2 names starter 3 as the rival's pick");
        assert_eq!(species_at(&rom, 10 + 461 + 5), first, "ball 3 names starter 1 as the rival's pick");

        let written = [0, 5, 461, 466, 515, 520].map(|o| 10 + o);
        for (i, &b) in rom.iter().enumerate() {
            if !written.iter().any(|&w| i == w || i == w + 1) {
                assert_eq!(b, 0xAA, "byte {} outside the six species fields was touched", i);
            }
        }
    }
}