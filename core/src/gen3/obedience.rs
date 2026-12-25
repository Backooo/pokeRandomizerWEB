use crate::bytes::find_unique;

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

/// FRLG's evolution code refuses to evolve into species above Mew (151) without the National
/// Dex: `cmp r0, #0x97` followed by `ble` (level-up) or `bls` (stones) to the "allowed" path.
/// Values and the fix come from UPR-FVX (`levelEvoKantoDexCheckCode` etc.).
const KANTO_DEX_CHECKS: [([u8; 4], u8); 2] = [([0x97, 0x28, 0x14, 0xDD], 0x14), ([0x97, 0x28, 0x08, 0xD9], 0x08)];
const THUMB_NOP: [u8; 2] = [0xC0, 0x46];
const THUMB_B: u8 = 0xE0; // unconditional branch, same offset field as the conditional one

/// Lets FRLG evolve randomized Pokémon into non-Kanto species before the National Dex: each
/// check becomes `nop; b <allowed>`. A pattern is only patched if it occurs exactly once, as
/// UPR does. Returns how many checks were patched (FRLG has 2).
pub fn patch_frlg_kanto_dex_evolutions(rom: &mut [u8]) -> usize {
    let mut patched = 0;
    for (pattern, jump) in KANTO_DEX_CHECKS {
        if let Some(pos) = find_unique(rom, &pattern) {
            rom[pos..pos + 2].copy_from_slice(&THUMB_NOP);
            rom[pos + 2..pos + 4].copy_from_slice(&[jump, THUMB_B]);
            patched += 1;
        }
    }
    patched
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kanto_dex_checks_become_unconditional_jumps_when_they_occur_once() {
        let mut rom = vec![0u8; 8];
        rom.extend_from_slice(&[0x97, 0x28, 0x14, 0xDD, 0, 0, 0x97, 0x28, 0x08, 0xD9]);
        assert_eq!(patch_frlg_kanto_dex_evolutions(&mut rom), 2);
        assert_eq!(&rom[8..12], &[0xC0, 0x46, 0x14, 0xE0]);
        assert_eq!(&rom[14..18], &[0xC0, 0x46, 0x08, 0xE0]);
    }

    #[test]
    fn a_kanto_dex_pattern_found_twice_is_left_alone() {
        let mut rom = [0x97, 0x28, 0x14, 0xDD, 0x97, 0x28, 0x14, 0xDD].to_vec();
        let before = rom.clone();
        assert_eq!(patch_frlg_kanto_dex_evolutions(&mut rom), 0);
        assert_eq!(rom, before);
    }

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

    #[test]
    #[ignore = "requires the local FireRed (U) and LeafGreen (U) ROMs"]
    fn both_frlg_patches_find_their_code_once() {
        for file in [crate::test_roms::FIRERED_U, crate::test_roms::LEAFGREEN_U] {
            let mut rom = crate::read_test_rom(file);
            assert!(patch_mew_deoxys_obedience(&mut rom), "{file}");
            assert_eq!(patch_frlg_kanto_dex_evolutions(&mut rom), 2, "{file}: level-up and stone checks");
        }
    }
}
