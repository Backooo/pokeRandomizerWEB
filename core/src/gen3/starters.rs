use rand::{Rng, rngs::StdRng};


pub fn randomize_starters(rom: &mut Vec<u8>, offset: usize, rng: &mut StdRng) {
    let species1: u16 = rng.gen_range(1..387);
    let bytes1 = species1.to_le_bytes();
    rom[offset] = bytes1[0];
    rom[offset+1] = bytes1[1];

    let species2: u16 = rng.gen_range(1..387);
    let bytes2 = species2.to_le_bytes();
    rom[offset+2] = bytes2[0];
    rom[offset+3] = bytes2[1];

    let species3: u16 = rng.gen_range(1..387);
    let bytes3 = species3.to_le_bytes();
    rom[offset+4] = bytes3[0];
    rom[offset+5] = bytes3[1];
    }

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    fn species_at(rom: &[u8], offset: usize) -> u16 {
        u16::from_le_bytes([rom[offset], rom[offset + 1]])
    }

    #[test]
    fn writes_three_species_within_valid_range() {
        for seed in 0..50 {
            let mut rom = vec![0u8; 32];
            let mut rng = StdRng::seed_from_u64(seed);
            randomize_starters(&mut rom, 10, &mut rng);

            for slot in 0..3 {
                let species = species_at(&rom, 10 + slot * 2);
                assert!(species >= 1 && species < 387, "species {} out of valid range 1..387", species);
            }
        }
    }

    #[test]
    fn same_seed_is_deterministic() {
        let mut rom_a = vec![0u8; 32];
        let mut rom_b = vec![0u8; 32];
        randomize_starters(&mut rom_a, 10, &mut StdRng::seed_from_u64(42));
        randomize_starters(&mut rom_b, 10, &mut StdRng::seed_from_u64(42));
        assert_eq!(rom_a, rom_b);
    }

    #[test]
    fn different_seeds_usually_produce_different_starters() {
        let mut rom_a = vec![0u8; 32];
        let mut rom_b = vec![0u8; 32];
        randomize_starters(&mut rom_a, 10, &mut StdRng::seed_from_u64(1));
        randomize_starters(&mut rom_b, 10, &mut StdRng::seed_from_u64(2));
        assert_ne!(rom_a, rom_b);
    }

    #[test]
    fn only_touches_the_six_target_bytes() {
        let mut rom = vec![0xAAu8; 32];
        randomize_starters(&mut rom, 10, &mut StdRng::seed_from_u64(7));

        assert!(rom[..10].iter().all(|&b| b == 0xAA), "bytes before the starter offset were touched");
        assert!(rom[16..].iter().all(|&b| b == 0xAA), "bytes after the 6-byte starter window were touched");
    }
}