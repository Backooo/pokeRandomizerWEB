use rand::{Rng, rngs::StdRng};


pub fn randomize_starters(rom: &mut Vec<u8>, offset: usize, rng: &mut StdRng) {
    let species1: u16 = rng.gen_range(1..412);
    let bytes1 = species1.to_le_bytes();
    rom[offset] = bytes1[0];
    rom[offset+1] = bytes1[1];

    let species2: u16 = rng.gen_range(1..412);
    let bytes2 = species2.to_le_bytes();
    rom[offset+2] = bytes2[0];
    rom[offset+3] = bytes2[1];

    let species3: u16 = rng.gen_range(1..412);
    let bytes3 = species3.to_le_bytes();
    rom[offset+4] = bytes3[0];
    rom[offset+5] = bytes3[1];
    }