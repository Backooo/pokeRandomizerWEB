/// Start of the obedience routine's species checks (Emerald, FRLG):
/// `movs r1, #0xCD; lsls r1, r1, #1` (410, Deoxys) `; cmp r0, r1`, followed by a `beq`.
const DEOXYS_CHECK: [u8; 6] = [0xCD, 0x21, 0x49, 0x00, 0x88, 0x42];
const THUMB_BEQ: u8 = 0xD0;
/// `cmp r0, #0x97` (151, Mew) follows 0x16 bytes after the Deoxys check.
const MEW_CHECK_OFFSET: usize = 0x16;
const MEW_CHECK: [u8; 2] = [0x97, 0x28];

/// Emerald and FRLG make Mew and Deoxys disobey unless they come from an event. This turns
/// both species checks into comparisons with species 0, so they obey like any other Pokémon.
/// Returns false when the routine isn't found (Ruby/Sapphire don't have the check).
pub fn patch_mew_deoxys_obedience(rom: &mut [u8]) -> bool {
    let found = rom.windows(MEW_CHECK_OFFSET + MEW_CHECK.len()).position(|w| {
        w[..6] == DEOXYS_CHECK && w[7] == THUMB_BEQ && w[MEW_CHECK_OFFSET..] == MEW_CHECK
    });
    let Some(pos) = found else { return false };
    rom[pos] = 0; // movs r1, #0
    rom[pos + MEW_CHECK_OFFSET] = 0; // cmp r0, #0
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    // the routine as it appears in Emerald (U) at 0x45C70
    const EMERALD_ROUTINE: [u8; 24] = [
        0xCD, 0x21, 0x49, 0x00, 0x88, 0x42, 0x0F, 0xD0, 0x28, 0x88, 0x78, 0x43,
        0x80, 0x19, 0x0B, 0x21, 0x00, 0x22, 0x24, 0xF0, 0x49, 0xFC, 0x97, 0x28,
    ];

    #[test]
    fn zeroes_exactly_the_two_species_constants() {
        // a look-alike Deoxys compare with `bne` (0xD1) comes first and must be skipped
        let mut rom = vec![0xCD, 0x21, 0x49, 0x00, 0x88, 0x42, 0x04, 0xD1];
        rom.extend_from_slice(&EMERALD_ROUTINE);
        let mut expected = rom.clone();
        expected[8] = 0;
        expected[8 + 0x16] = 0;

        assert!(patch_mew_deoxys_obedience(&mut rom));
        assert_eq!(rom, expected);
    }

    #[test]
    fn leaves_a_rom_without_the_routine_alone() {
        let mut rom = EMERALD_ROUTINE.to_vec();
        rom[0x16] = 0x96; // not the Mew compare
        let before = rom.clone();

        assert!(!patch_mew_deoxys_obedience(&mut rom));
        assert_eq!(rom, before);
    }

    #[test]
    #[ignore = "requires local Emerald (U) and Sapphire (U) ROM files that are not checked into the repo"]
    fn finds_the_routine_in_emerald_but_not_in_sapphire() {
        let mut emerald = crate::read_test_rom(crate::EMERALD_U);
        assert!(patch_mew_deoxys_obedience(&mut emerald));
        assert_eq!(emerald[0x45C70], 0);
        assert_eq!(emerald[0x45C70 + 0x16], 0);

        let mut sapphire = crate::read_test_rom("Pokemon - Sapphire Version (USA).gba");
        assert!(!patch_mew_deoxys_obedience(&mut sapphire));
    }
}
