use rand::{Rng, rngs::StdRng};

pub struct StaticEncounter {
    #[allow(dead_code)] // shown in the spoiler log later
    pub name: String,
    pub species_offsets: Vec<usize>,
}

pub fn randomize_static_encounter(rom : &mut Vec<u8>, encounter: &StaticEncounter, valid_species: &[u16], rng: &mut StdRng) {
    let species = valid_species[rng.gen_range(0..valid_species.len())];
    let bytes = species.to_le_bytes();
    for offset in &encounter.species_offsets {
        rom[*offset] = bytes[0];
        rom[*offset+1] = bytes[1];
    }
}

pub fn randomize_static_encounters(rom : &mut Vec<u8>, encounters: &[StaticEncounter], valid_species: &[u16], rng: &mut StdRng) {
    for encounter in encounters {
        randomize_static_encounter(rom, encounter, valid_species, rng);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    fn species_at(rom: &[u8], offset: usize) -> u16 {
        u16::from_le_bytes([rom[offset], rom[offset + 1]])
    }

    fn all_species() -> Vec<u16> {
        (1..387).collect()
    }

    #[test]
    fn writes_the_same_species_to_every_offset() {
        let encounter = StaticEncounter { name: "Test".to_string(), species_offsets: vec![10, 100, 250] };
        let mut rom = vec![0u8; 300];
        let mut rng = StdRng::seed_from_u64(3);
        randomize_static_encounter(&mut rom, &encounter, &all_species(), &mut rng);

        let first = species_at(&rom, 10);
        assert_eq!(species_at(&rom, 100), first, "all offsets of one static encounter must get the same species");
        assert_eq!(species_at(&rom, 250), first, "all offsets of one static encounter must get the same species");
        assert!(first >= 1 && first < 387);
    }

    #[test]
    fn single_offset_encounter_does_not_panic() {
        // mirrors real entries like "Wynaut Egg" that only have one species offset
        let encounter = StaticEncounter { name: "Single".to_string(), species_offsets: vec![5] };
        let mut rom = vec![0u8; 16];
        let mut rng = StdRng::seed_from_u64(1);
        randomize_static_encounter(&mut rom, &encounter, &all_species(), &mut rng);

        let species = species_at(&rom, 5);
        assert!(species >= 1 && species < 387);
    }

    #[test]
    fn only_picks_from_the_given_valid_species() {
        let encounter = StaticEncounter { name: "Test".to_string(), species_offsets: vec![0] };
        let mut rom = vec![0u8; 4];
        let mut rng = StdRng::seed_from_u64(2);
        let valid_species = vec![42u16, 99u16];

        randomize_static_encounter(&mut rom, &encounter, &valid_species, &mut rng);

        let species = species_at(&rom, 0);
        assert!(species == 42 || species == 99, "species {} was not one of the valid entries", species);
    }

    #[test]
    fn does_not_touch_bytes_outside_its_offsets() {
        let encounter = StaticEncounter { name: "Test".to_string(), species_offsets: vec![10] };
        let mut rom = vec![0xAAu8; 32];
        let mut rng = StdRng::seed_from_u64(4);
        randomize_static_encounter(&mut rom, &encounter, &all_species(), &mut rng);

        assert!(rom[..10].iter().all(|&b| b == 0xAA));
        assert!(rom[12..].iter().all(|&b| b == 0xAA));
    }

    #[test]
    fn randomize_static_encounters_covers_every_entry_in_the_slice() {
        let encounters = [
            StaticEncounter { name: "A".to_string(), species_offsets: vec![0] },
            StaticEncounter { name: "B".to_string(), species_offsets: vec![10] },
            StaticEncounter { name: "C".to_string(), species_offsets: vec![20] },
        ];
        let mut rom = vec![0xFFu8; 30];
        let mut rng = StdRng::seed_from_u64(9);
        randomize_static_encounters(&mut rom, &encounters, &all_species(), &mut rng);

        for offset in [0usize, 10, 20] {
            let species = species_at(&rom, offset);
            assert!(species >= 1 && species < 387, "encounter at offset {} was not randomized", offset);
        }
    }
}
