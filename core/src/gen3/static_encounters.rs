use rand::{Rng, rngs::StdRng};

pub struct StaticEncounter {
    pub name: &'static str,
    pub species_offsets: &'static [usize],
}

pub const STATIC_ENCOUNTERS: &[StaticEncounter] = &[
    StaticEncounter { name: "Lileep", species_offsets: &[0x211A1C, 0x211A41, 0x211A44, 0x211AC6, 0x211AD4] },
    StaticEncounter { name: "Anorith", species_offsets: &[0x211A2E, 0x211AE4, 0x211AE7, 0x211B69, 0x211B77] },
    StaticEncounter { name: "Kyogre", species_offsets: &[0x23B032, 0x23B040, 0x23B095, 0x1E5982, 0x1E5A02, 0x1E5ABE, 0x1E5B3E] },
    StaticEncounter { name: "Groudon", species_offsets: &[0x23B103, 0x23B111, 0x23B166, 0x1E59C2, 0x1E5AFE] },
    StaticEncounter { name: "Regirock", species_offsets: &[0x22DA06, 0x22DA0F, 0x22DA55] },
    StaticEncounter { name: "Regice", species_offsets: &[0x238F5C, 0x238F65, 0x238FAB] },
    StaticEncounter { name: "Registeel", species_offsets: &[0x23905E, 0x239067, 0x2390AD] },
    StaticEncounter { name: "Rayquaza", species_offsets: &[0x239725, 0x23972E, 0x239774, 0x2397C3, 0x2397E1, 0x1E5C60, 0x1E5C7E, 0x1E5D14, 0x1E5D32] },
    StaticEncounter { name: "Kecleons on OW (7)", species_offsets: &[0x272384, 0x27238D] },
    StaticEncounter { name: "Kecleon w/ Steven", species_offsets: &[0x1F56D6, 0x1F56DF] },
    StaticEncounter { name: "Voltorb 1", species_offsets: &[0x2377B2, 0x2377B9] },
    StaticEncounter { name: "Voltorb 2", species_offsets: &[0x2377FF, 0x237806] },
    StaticEncounter { name: "Voltorb 3", species_offsets: &[0x23784C, 0x237853] },
    StaticEncounter { name: "Electrode 1", species_offsets: &[0x2339EE, 0x2339F5] },
    StaticEncounter { name: "Electrode 2", species_offsets: &[0x233A3B, 0x233A42] },
    StaticEncounter { name: "Sudowoodo in Battle Frontier", species_offsets: &[0x242D1B, 0x242D29] },
    StaticEncounter { name: "Latios on Southern Island", species_offsets: &[0x242A92, 0x242BA7] },
    StaticEncounter { name: "Latias on Southern Island", species_offsets: &[0x242A9D, 0x242BBA] },
    StaticEncounter { name: "Deoxys on Birth Island", species_offsets: &[0x267FE7, 0x267FF7, 0x268041, 0x26804C] },
    StaticEncounter { name: "Mew on Faraway Island", species_offsets: &[0x267E0D, 0x267E47, 0x267E9C, 0x267EA7] },
    StaticEncounter { name: "Ho-Oh on Navel Rock", species_offsets: &[0x26919F, 0x2691CE, 0x26921D, 0x269228] },
    StaticEncounter { name: "Lugia on Navel Rock", species_offsets: &[0x2692E7, 0x2692F2, 0x26933C, 0x269347] },
    StaticEncounter { name: "Wynaut Egg", species_offsets: &[0x1EA783] },
    StaticEncounter { name: "Beldum", species_offsets: &[0x222868, 0x22286B, 0x2228ED, 0x2228FE] },
    StaticEncounter { name: "Castform", species_offsets: &[0x270058, 0x27005B, 0x2700E7] },
];

pub const STATIC_ENCOUNTERS_FR: &[StaticEncounter] = &[
    StaticEncounter { name: "Lileep", species_offsets: &[0x2142C0, 0x2142E5, 0x2142E8, 0x21436A, 0x214378] },
    StaticEncounter { name: "Anorith", species_offsets: &[0x2142D2, 0x214388, 0x21438B, 0x21440D, 0x21441B] },
    StaticEncounter { name: "Kyogre", species_offsets: &[0x23FEE1, 0x23FEEF, 0x23FF44, 0x1E5FD2, 0x1E6052, 0x1E610E, 0x1E618E] },
    StaticEncounter { name: "Groudon", species_offsets: &[0x23FFB2, 0x23FFC0, 0x240015, 0x1E6012, 0x1E614E] },
    StaticEncounter { name: "Regirock", species_offsets: &[0x231B1F, 0x231B28, 0x231B6E] },
    StaticEncounter { name: "Regice", species_offsets: &[0x23DC62, 0x23DC6B, 0x23DCB1] },
    StaticEncounter { name: "Registeel", species_offsets: &[0x23DD64, 0x23DD6D, 0x23DDB3] },
    StaticEncounter { name: "Rayquaza", species_offsets: &[0x23E449, 0x23E452, 0x23E498, 0x23E4E7, 0x23E505, 0x1E62B0, 0x1E62CE, 0x1E6364, 0x1E6382] },
    StaticEncounter { name: "Kecleons on OW (7)", species_offsets: &[0x277645, 0x27764E] },
    StaticEncounter { name: "Kecleon w/ Steven", species_offsets: &[0x1F68F4, 0x1F68FD] },
    StaticEncounter { name: "Voltorb 1", species_offsets: &[0x23C389, 0x23C390] },
    StaticEncounter { name: "Voltorb 2", species_offsets: &[0x23C3D6, 0x23C3DD] },
    StaticEncounter { name: "Voltorb 3", species_offsets: &[0x23C423, 0x23C42A] },
    StaticEncounter { name: "Electrode 1", species_offsets: &[0x23827E, 0x238285] },
    StaticEncounter { name: "Electrode 2", species_offsets: &[0x2382CB, 0x2382D2] },
    StaticEncounter { name: "Sudowoodo in Battle Frontier", species_offsets: &[0x247FC7, 0x247FD5] },
    StaticEncounter { name: "Latios on Southern Island", species_offsets: &[0x247D3E, 0x247E53] },
    StaticEncounter { name: "Latias on Southern Island", species_offsets: &[0x247D49, 0x247E66] },
    StaticEncounter { name: "Deoxys on Birth Island", species_offsets: &[0x26CE61, 0x26CE71, 0x26CEBB, 0x26CEC6] },
    StaticEncounter { name: "Mew on Faraway Island", species_offsets: &[0x26CC78, 0x26CCB2, 0x26CD07, 0x26CD12] },
    StaticEncounter { name: "Ho-Oh on Navel Rock", species_offsets: &[0x26E00D, 0x26E03C, 0x26E08B, 0x26E096] },
    StaticEncounter { name: "Lugia on Navel Rock", species_offsets: &[0x26E155, 0x26E160, 0x26E1AA, 0x26E1B5] },
    StaticEncounter { name: "Wynaut Egg", species_offsets: &[0x1EB1A5] },
    StaticEncounter { name: "Beldum", species_offsets: &[0x22607E, 0x226081, 0x226103, 0x226114] },
    StaticEncounter { name: "Castform", species_offsets: &[0x275296, 0x275299, 0x275325] },
];

pub const STATIC_ENCOUNTERS_DE: &[StaticEncounter] = &[
    StaticEncounter { name: "Lileep", species_offsets: &[0x215CD3, 0x215CF8, 0x215CFB, 0x215D7D, 0x215D8B] },
    StaticEncounter { name: "Anorith", species_offsets: &[0x215CE5, 0x215D9B, 0x215D9E, 0x215E20, 0x215E2E] },
    StaticEncounter { name: "Kyogre", species_offsets: &[0x24354E, 0x24355C, 0x2435B1, 0x1E6397, 0x1E6417, 0x1E64D3, 0x1E6553] },
    StaticEncounter { name: "Groudon", species_offsets: &[0x24361F, 0x24362D, 0x243682, 0x1E63D7, 0x1E6513] },
    StaticEncounter { name: "Regirock", species_offsets: &[0x234815, 0x23481E, 0x234864] },
    StaticEncounter { name: "Regice", species_offsets: &[0x2411BD, 0x2411C6, 0x24120C] },
    StaticEncounter { name: "Registeel", species_offsets: &[0x2412BF, 0x2412C8, 0x24130E] },
    StaticEncounter { name: "Rayquaza", species_offsets: &[0x2419BC, 0x2419C5, 0x241A0B, 0x241A5A, 0x241A78, 0x1E6675, 0x1E6693, 0x1E6729, 0x1E6747] },
    StaticEncounter { name: "Kecleons on OW (7)", species_offsets: &[0x27DA85, 0x27DA8E] },
    StaticEncounter { name: "Kecleon w/ Steven", species_offsets: &[0x1F7227, 0x1F7230] },
    StaticEncounter { name: "Voltorb 1", species_offsets: &[0x23F82B, 0x23F832] },
    StaticEncounter { name: "Voltorb 2", species_offsets: &[0x23F878, 0x23F87F] },
    StaticEncounter { name: "Voltorb 3", species_offsets: &[0x23F8C5, 0x23F8CC] },
    StaticEncounter { name: "Electrode 1", species_offsets: &[0x23B4C0, 0x23B4C7] },
    StaticEncounter { name: "Electrode 2", species_offsets: &[0x23B50D, 0x23B514] },
    StaticEncounter { name: "Sudowoodo in Battle Frontier", species_offsets: &[0x24B918, 0x24B926] },
    StaticEncounter { name: "Latios on Southern Island", species_offsets: &[0x24B68F, 0x24B7A4] },
    StaticEncounter { name: "Latias on Southern Island", species_offsets: &[0x24B69A, 0x24B7B7] },
    StaticEncounter { name: "Deoxys on Birth Island", species_offsets: &[0x272CA4, 0x272CB4, 0x272CFE, 0x272D09] },
    StaticEncounter { name: "Mew on Faraway Island", species_offsets: &[0x272AB8, 0x272AF2, 0x272B47, 0x272B52] },
    StaticEncounter { name: "Ho-Oh on Navel Rock", species_offsets: &[0x273F63, 0x273F92, 0x273FE1, 0x273FEC] },
    StaticEncounter { name: "Lugia on Navel Rock", species_offsets: &[0x2740AB, 0x2740B6, 0x274100, 0x27410B] },
    StaticEncounter { name: "Wynaut Egg", species_offsets: &[0x1EB5E8] },
    StaticEncounter { name: "Beldum", species_offsets: &[0x228813, 0x228816, 0x228898, 0x2288A9] },
    StaticEncounter { name: "Castform", species_offsets: &[0x27B588, 0x27B58B, 0x27B617] },
];

pub const STATIC_ENCOUNTERS_ES: &[StaticEncounter] = &[
    StaticEncounter { name: "Lileep", species_offsets: &[0x21307F, 0x2130A4, 0x2130A7, 0x213129, 0x213137] },
    StaticEncounter { name: "Anorith", species_offsets: &[0x213091, 0x213147, 0x21314A, 0x2131CC, 0x2131DA] },
    StaticEncounter { name: "Kyogre", species_offsets: &[0x23DCC5, 0x23DCD3, 0x23DD28, 0x1E5B08, 0x1E5B88, 0x1E5C44, 0x1E5CC4] },
    StaticEncounter { name: "Groudon", species_offsets: &[0x23DD96, 0x23DDA4, 0x23DDF9, 0x1E5B48, 0x1E5C84] },
    StaticEncounter { name: "Regirock", species_offsets: &[0x22FD3F, 0x22FD48, 0x22FD8E] },
    StaticEncounter { name: "Regice", species_offsets: &[0x23BB32, 0x23BB3B, 0x23BB81] },
    StaticEncounter { name: "Registeel", species_offsets: &[0x23BC34, 0x23BC3D, 0x23BC83] },
    StaticEncounter { name: "Rayquaza", species_offsets: &[0x23C305, 0x23C30E, 0x23C354, 0x23C3A3, 0x23C3C1, 0x1E5DE6, 0x1E5E04, 0x1E5E9A, 0x1E5EB8] },
    StaticEncounter { name: "Kecleons on OW (7)", species_offsets: &[0x276188, 0x276191] },
    StaticEncounter { name: "Kecleon w/ Steven", species_offsets: &[0x1F5CDA, 0x1F5CE3] },
    StaticEncounter { name: "Voltorb 1", species_offsets: &[0x23A38F, 0x23A396] },
    StaticEncounter { name: "Voltorb 2", species_offsets: &[0x23A3DC, 0x23A3E3] },
    StaticEncounter { name: "Voltorb 3", species_offsets: &[0x23A429, 0x23A430] },
    StaticEncounter { name: "Electrode 1", species_offsets: &[0x236418, 0x23641F] },
    StaticEncounter { name: "Electrode 2", species_offsets: &[0x236465, 0x23646C] },
    StaticEncounter { name: "Sudowoodo in Battle Frontier", species_offsets: &[0x245C8C, 0x245C9A] },
    StaticEncounter { name: "Latios on Southern Island", species_offsets: &[0x245A03, 0x245B18] },
    StaticEncounter { name: "Latias on Southern Island", species_offsets: &[0x245A0E, 0x245B2B] },
    StaticEncounter { name: "Deoxys on Birth Island", species_offsets: &[0x26B948, 0x26B958, 0x26B9A2, 0x26B9AD] },
    StaticEncounter { name: "Mew on Faraway Island", species_offsets: &[0x26B75A, 0x26B794, 0x26B7E9, 0x26B7F4] },
    StaticEncounter { name: "Ho-Oh on Navel Rock", species_offsets: &[0x26CBEA, 0x26CC19, 0x26CC68, 0x26CC73] },
    StaticEncounter { name: "Lugia on Navel Rock", species_offsets: &[0x26CD32, 0x26CD3D, 0x26CD87, 0x26CD92] },
    StaticEncounter { name: "Wynaut Egg", species_offsets: &[0x1EA97A] },
    StaticEncounter { name: "Beldum", species_offsets: &[0x22477B, 0x22477E, 0x224800, 0x224811] },
    StaticEncounter { name: "Castform", species_offsets: &[0x273D60, 0x273D63, 0x273DEF] },
];

pub const STATIC_ENCOUNTERS_IT: &[StaticEncounter] = &[
    StaticEncounter { name: "Lileep", species_offsets: &[0x211669, 0x21168E, 0x211691, 0x211713, 0x211721] },
    StaticEncounter { name: "Anorith", species_offsets: &[0x21167B, 0x211731, 0x211734, 0x2117B6, 0x2117C4] },
    StaticEncounter { name: "Kyogre", species_offsets: &[0x23B0B6, 0x23B0C4, 0x23B119, 0x1E54AB, 0x1E552B, 0x1E55E7, 0x1E5667] },
    StaticEncounter { name: "Groudon", species_offsets: &[0x23B187, 0x23B195, 0x23B1EA, 0x1E54EB, 0x1E5627] },
    StaticEncounter { name: "Regirock", species_offsets: &[0x22D8D2, 0x22D8DB, 0x22D921] },
    StaticEncounter { name: "Regice", species_offsets: &[0x239092, 0x23909B, 0x2390E1] },
    StaticEncounter { name: "Registeel", species_offsets: &[0x239194, 0x23919D, 0x2391E3] },
    StaticEncounter { name: "Rayquaza", species_offsets: &[0x23983F, 0x239848, 0x23988E, 0x2398DD, 0x2398FB, 0x1E5789, 0x1E57A7, 0x1E583D, 0x1E585B] },
    StaticEncounter { name: "Kecleons on OW (7)", species_offsets: &[0x271FDB, 0x271FE4] },
    StaticEncounter { name: "Kecleon w/ Steven", species_offsets: &[0x1F51E3, 0x1F51EC] },
    StaticEncounter { name: "Voltorb 1", species_offsets: &[0x23794B, 0x237952] },
    StaticEncounter { name: "Voltorb 2", species_offsets: &[0x237998, 0x23799F] },
    StaticEncounter { name: "Voltorb 3", species_offsets: &[0x2379E5, 0x2379EC] },
    StaticEncounter { name: "Electrode 1", species_offsets: &[0x233AB2, 0x233AB9] },
    StaticEncounter { name: "Electrode 2", species_offsets: &[0x233AFF, 0x233B06] },
    StaticEncounter { name: "Sudowoodo in Battle Frontier", species_offsets: &[0x242D25, 0x242D33] },
    StaticEncounter { name: "Latios on Southern Island", species_offsets: &[0x242A9C, 0x242BB1] },
    StaticEncounter { name: "Latias on Southern Island", species_offsets: &[0x242AA7, 0x242BC4] },
    StaticEncounter { name: "Deoxys on Birth Island", species_offsets: &[0x267A89, 0x267A99, 0x267AE3, 0x267AEE] },
    StaticEncounter { name: "Mew on Faraway Island", species_offsets: &[0x2678A1, 0x2678DB, 0x267930, 0x26793B] },
    StaticEncounter { name: "Ho-Oh on Navel Rock", species_offsets: &[0x268C5D, 0x268C8C, 0x268CDB, 0x268CE6] },
    StaticEncounter { name: "Lugia on Navel Rock", species_offsets: &[0x268DA5, 0x268DB0, 0x268DFA, 0x268E05] },
    StaticEncounter { name: "Wynaut Egg", species_offsets: &[0x1EA261] },
    StaticEncounter { name: "Beldum", species_offsets: &[0x222657, 0x22265A, 0x2226DC, 0x2226ED] },
    StaticEncounter { name: "Castform", species_offsets: &[0x26FC1D, 0x26FC20, 0x26FCAC] },
];

pub const STATIC_ENCOUNTERS_JP: &[StaticEncounter] = &[
    StaticEncounter { name: "Lileep", species_offsets: &[0x2015EE, 0x201613, 0x201616, 0x201698, 0x2016A6] },
    StaticEncounter { name: "Anorith", species_offsets: &[0x201600, 0x2016B6, 0x2016B9, 0x20173B, 0x201749] },
    StaticEncounter { name: "Kyogre", species_offsets: &[0x21D057, 0x21D065, 0x21D0BA, 0x1E201C, 0x1E209C, 0x1E2158, 0x1E21D8] },
    StaticEncounter { name: "Groudon", species_offsets: &[0x21D128, 0x21D136, 0x21D18B, 0x1E205C, 0x1E2198] },
    StaticEncounter { name: "Regirock", species_offsets: &[0x213E8A, 0x213E93, 0x213ED9] },
    StaticEncounter { name: "Regice", species_offsets: &[0x21B8A1, 0x21B8AA, 0x21B8F0] },
    StaticEncounter { name: "Registeel", species_offsets: &[0x21B9A3, 0x21B9AC, 0x21B9F2] },
    StaticEncounter { name: "Rayquaza", species_offsets: &[0x21BF95, 0x21BF9E, 0x21BFE4, 0x21C033, 0x21C051, 0x1E22FA, 0x1E2318, 0x1E23AE, 0x1E23CC] },
    StaticEncounter { name: "Kecleons on OW (7)", species_offsets: &[0x243407, 0x243410] },
    StaticEncounter { name: "Kecleon w/ Steven", species_offsets: &[0x1EDB4E, 0x1EDB57] },
    StaticEncounter { name: "Voltorb 1", species_offsets: &[0x21A80D, 0x21A814] },
    StaticEncounter { name: "Voltorb 2", species_offsets: &[0x21A85A, 0x21A861] },
    StaticEncounter { name: "Voltorb 3", species_offsets: &[0x21A8A7, 0x21A8AE] },
    StaticEncounter { name: "Electrode 1", species_offsets: &[0x217CF7, 0x217CFE] },
    StaticEncounter { name: "Electrode 2", species_offsets: &[0x217D44, 0x217D4B] },
    StaticEncounter { name: "Sudowoodo in Battle Frontier", species_offsets: &[0x222AB7, 0x222AC5] },
    StaticEncounter { name: "Latios on Southern Island", species_offsets: &[0x22282F, 0x222944] },
    StaticEncounter { name: "Latias on Southern Island", species_offsets: &[0x22283A, 0x222957] },
    StaticEncounter { name: "Deoxys on Birth Island", species_offsets: &[0x23B6A0, 0x23B6B0, 0x23B6FA, 0x23B705] },
    StaticEncounter { name: "Mew on Faraway Island", species_offsets: &[0x23B4DB, 0x23B515, 0x23B56A, 0x23B575] },
    StaticEncounter { name: "Ho-Oh on Navel Rock", species_offsets: &[0x23C1AE, 0x23C1DD, 0x23C22C, 0x23C237] },
    StaticEncounter { name: "Lugia on Navel Rock", species_offsets: &[0x23C2F6, 0x23C301, 0x23C34B, 0x23C356] },
    StaticEncounter { name: "Wynaut Egg", species_offsets: &[0x1E5912] },
    StaticEncounter { name: "Beldum", species_offsets: &[0x20C8FA, 0x20C8FD, 0x20C97F, 0x20C990] },
    StaticEncounter { name: "Castform", species_offsets: &[0x24161F, 0x241622, 0x2416AE] },
];

pub fn randomize_static_encounter(rom : &mut Vec<u8>, encounter: &StaticEncounter, rng: &mut StdRng) {
    let species: u16 = rng.gen_range(1..387);
    let bytes = species.to_le_bytes();
    for offset in encounter.species_offsets {
        rom[*offset] = bytes[0];
        rom[*offset+1] = bytes[1];
    }
}

pub fn randomize_static_encounters(rom : &mut Vec<u8>, encounters: &[StaticEncounter], rng: &mut StdRng) {
    for encounter in encounters {
        randomize_static_encounter(rom, encounter, rng);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    fn species_at(rom: &[u8], offset: usize) -> u16 {
        u16::from_le_bytes([rom[offset], rom[offset + 1]])
    }

    #[test]
    fn writes_the_same_species_to_every_offset() {
        let encounter = StaticEncounter { name: "Test", species_offsets: &[10, 100, 250] };
        let mut rom = vec![0u8; 300];
        let mut rng = StdRng::seed_from_u64(3);
        randomize_static_encounter(&mut rom, &encounter, &mut rng);

        let first = species_at(&rom, 10);
        assert_eq!(species_at(&rom, 100), first, "all offsets of one static encounter must get the same species");
        assert_eq!(species_at(&rom, 250), first, "all offsets of one static encounter must get the same species");
        assert!(first >= 1 && first < 387);
    }

    #[test]
    fn single_offset_encounter_does_not_panic() {
        // mirrors real entries like "Wynaut Egg" that only have one species offset
        let encounter = StaticEncounter { name: "Single", species_offsets: &[5] };
        let mut rom = vec![0u8; 16];
        let mut rng = StdRng::seed_from_u64(1);
        randomize_static_encounter(&mut rom, &encounter, &mut rng);

        let species = species_at(&rom, 5);
        assert!(species >= 1 && species < 387);
    }

    #[test]
    fn does_not_touch_bytes_outside_its_offsets() {
        let encounter = StaticEncounter { name: "Test", species_offsets: &[10] };
        let mut rom = vec![0xAAu8; 32];
        let mut rng = StdRng::seed_from_u64(4);
        randomize_static_encounter(&mut rom, &encounter, &mut rng);

        assert!(rom[..10].iter().all(|&b| b == 0xAA));
        assert!(rom[12..].iter().all(|&b| b == 0xAA));
    }

    #[test]
    fn randomize_static_encounters_covers_every_entry_in_the_slice() {
        let encounters = [
            StaticEncounter { name: "A", species_offsets: &[0] },
            StaticEncounter { name: "B", species_offsets: &[10] },
            StaticEncounter { name: "C", species_offsets: &[20] },
        ];
        let mut rom = vec![0xFFu8; 30];
        let mut rng = StdRng::seed_from_u64(9);
        randomize_static_encounters(&mut rom, &encounters, &mut rng);

        for offset in [0usize, 10, 20] {
            let species = species_at(&rom, offset);
            assert!(species >= 1 && species < 387, "encounter at offset {} was not randomized", offset);
        }
    }

    #[test]
    fn all_language_tables_have_the_same_number_of_entries() {
        let tables = [
            STATIC_ENCOUNTERS,
            STATIC_ENCOUNTERS_FR,
            STATIC_ENCOUNTERS_DE,
            STATIC_ENCOUNTERS_ES,
            STATIC_ENCOUNTERS_IT,
            STATIC_ENCOUNTERS_JP,
        ];
        let expected_len = STATIC_ENCOUNTERS.len();
        for table in tables {
            assert_eq!(table.len(), expected_len, "a language's static encounter table is missing or has extra entries");
        }
    }

    #[test]
    fn no_static_encounter_has_empty_offsets() {
        let tables = [
            STATIC_ENCOUNTERS,
            STATIC_ENCOUNTERS_FR,
            STATIC_ENCOUNTERS_DE,
            STATIC_ENCOUNTERS_ES,
            STATIC_ENCOUNTERS_IT,
            STATIC_ENCOUNTERS_JP,
        ];
        for table in tables {
            for encounter in table {
                assert!(!encounter.species_offsets.is_empty(), "{} has no species offsets", encounter.name);
            }
        }
    }
}