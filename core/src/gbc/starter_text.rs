//! What names the starters outside their species bytes: the lab question ("So! You want
//! CHARMANDER?") and, in Gen 1, the routine that makes the starters owned while the Pokédex shows
//! them in Oak's lab. Both as UPR-FVX writes them, for the versions its ini enables them for.
//! Both are cosmetic: where the bytes aren't what we expect, they stay as they are.

use std::collections::BTreeMap;

use super::{BANK_SIZE, LD_A, LD_ADDRESS_A, pokemon_name};
use crate::rom_registry::gbc::{GbcRomInfo, StarterDex};

const TEXT_START: u8 = 0x00;
const LINE: u8 = 0x4F;
const DONE: u8 = 0x57;
const QUESTION_MARK: u8 = 0xE6;
/// "So! You want", which Gen 1 keeps before the new name
const SO_YOU_WANT: [u8; 12] = [0x92, 0xAE, 0xE7, 0x7F, 0x98, 0xAE, 0xB4, 0x7F, 0xB6, 0xA0, 0xAD, 0xB3];
const JP: u8 = 0xC3;
const XOR_A: u8 = 0xAF;
const NOP: u8 = 0x00;

/// Gen 1: "So! You want / NAME?" over "So! You want the / fire #MON, / CHARMANDER?" (pokered
/// `text/OaksLab.asm`). Gen 2: "NAME?" where the text names the starter, after a line break.
/// Returns how many texts were written.
pub fn write_starter_texts(rom: &mut [u8], info: &GbcRomInfo, starters: &[u8]) -> usize {
    let mut written = 0;
    for (&at, &species) in info.starter_texts.iter().zip(starters) {
        let Ok(mut text) = pokemon_name(rom, info, species) else { continue };
        text.extend([QUESTION_MARK, DONE]);
        let start = if info.generation == 1 {
            if at == 0 || rom.get(at - 1..at + SO_YOU_WANT.len()) != Some(&[[TEXT_START].as_slice(), &SO_YOU_WANT].concat()[..]) {
                continue;
            }
            text.insert(0, LINE);
            at + SO_YOU_WANT.len()
        } else {
            if at == 0 || rom.get(at - 1) != Some(&LINE) {
                continue;
            }
            at
        };
        if let Some(place) = rom.get_mut(start..start + text.len()) {
            place.copy_from_slice(&text);
            written += 1;
        }
    }
    written
}

/// A pointer to `offset` as code in its own bank sees it.
fn bank_pointer(offset: usize) -> [u8; 2] {
    ((offset % BANK_SIZE + BANK_SIZE) as u16).to_le_bytes()
}

/// pokered `StarterDex` sets the owned flags of the original starters (`ld a, flags; ld
/// [wPokedexOwned], a`), shows the entry, then clears them (`xor a; ld [wPokedexOwned], a`).
/// Both parts jump to routines in free space that set and clear the new starters' flags instead.
/// Returns whether the code was where it belongs.
pub fn patch_starter_dex(rom: &mut [u8], dex: StarterDex, starter_dex_numbers: &[u8]) -> bool {
    let mut flags = BTreeMap::new();
    for &number in starter_dex_numbers.iter().filter(|&&n| n > 0) {
        let index = number as usize - 1;
        *flags.entry(dex.owned_flags as usize + index / 8).or_insert(0u8) |= 1 << (index % 8);
    }
    let on_routine = dex.free_space;
    let off_routine = on_routine + 5 * flags.len() + 3;
    let end = off_routine + 1 + 3 * flags.len() + 3;
    let [low, high] = dex.owned_flags.to_le_bytes();
    let jump_to_ours = [JP, bank_pointer(on_routine)[0], bank_pointer(on_routine)[1]];
    let original = rom.get(dex.on..dex.on + 5).is_some_and(|c| c[0] == LD_A && c[2..] == [LD_ADDRESS_A, low, high])
        && rom.get(dex.off..dex.off + 4) == Some(&[XOR_A, LD_ADDRESS_A, low, high]);
    // a ROM randomized before already jumps to our routines, which get rewritten
    let patched = rom.get(dex.on..dex.on + 3) == Some(&jump_to_ours);
    let free = rom.get(on_routine..end).is_some_and(|space| space.iter().all(|&b| b == space[0] && (b == 0x00 || b == 0xFF)));
    let same_bank = [dex.off, on_routine, end - 1].iter().all(|o| o / BANK_SIZE == dex.on / BANK_SIZE);
    // Red/Blue outside the USA inherit the US code offsets with their own RAM address
    if !(same_bank && (patched || (original && free))) {
        return false;
    }
    let mut on = Vec::new();
    let mut off = vec![XOR_A];
    for (&address, &value) in &flags {
        let [low, high] = (address as u16).to_le_bytes();
        on.extend([LD_A, value, LD_ADDRESS_A, low, high]);
        off.extend([LD_ADDRESS_A, low, high]);
    }
    on.push(JP);
    on.extend(bank_pointer(dex.on + 5));
    off.push(JP);
    off.extend(bank_pointer(dex.off + 4));
    rom[on_routine..off_routine].copy_from_slice(&on);
    rom[off_routine..end].copy_from_slice(&off);
    rom[dex.on..dex.on + 5].copy_from_slice(&[jump_to_ours[0], jump_to_ours[1], jump_to_ours[2], NOP, NOP]);
    let [low, high] = bank_pointer(off_routine);
    rom[dex.off..dex.off + 4].copy_from_slice(&[JP, low, high, NOP]);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires the local Red, Blue, Gold, Silver and Crystal (U) ROMs"]
    fn the_lab_texts_and_the_starter_dex_patch_fit_the_real_roms() {
        for file in crate::test_roms::GAME_BOY {
            let mut rom = crate::read_test_rom(file);
            let info = crate::rom_registry::gbc::lookup_rom(&rom).unwrap();
            assert_eq!(write_starter_texts(&mut rom, info, &[0x54, 0x99, 0xB0]), 3, "{file}");
            if let Some(dex) = info.starter_dex {
                assert!(patch_starter_dex(&mut rom, dex, &[25, 1, 4]), "{file}");
            }
        }
    }

    #[test]
    fn the_starter_dex_sets_and_clears_the_new_starters_flags() {
        let dex = StarterDex { on: 0x5C0DC, off: 0x5C0E6, free_space: 0x5E000, owned_flags: 0xD2F7 };
        let mut rom = vec![0u8; 0x60000];
        rom[dex.on..dex.on + 5].copy_from_slice(&[LD_A, 0x4B, LD_ADDRESS_A, 0xF7, 0xD2]);
        rom[dex.off..dex.off + 4].copy_from_slice(&[XOR_A, LD_ADDRESS_A, 0xF7, 0xD2]);
        // Pikachu (25) and Raichu (26) share a flag byte, Mew (151) has its own
        patch_starter_dex(&mut rom, dex, &[25, 26, 151]);

        assert_eq!(&rom[dex.on..dex.on + 5], &[JP, 0x00, 0x60, NOP, NOP]);
        assert_eq!(&rom[0x5E000..0x5E005], &[LD_A, 0b11, LD_ADDRESS_A, 0xFA, 0xD2], "dex 25, 26: byte 3, bits 0 and 1");
        assert_eq!(&rom[0x5E005..0x5E00A], &[LD_A, 0b100_0000, LD_ADDRESS_A, 0x09, 0xD3], "dex 151: byte 18, bit 6");
        assert_eq!(&rom[0x5E00A..0x5E00D], &[JP, 0xE1, 0x40], "back after the original store");
        assert_eq!(&rom[0x5E00D..0x5E017], &[XOR_A, LD_ADDRESS_A, 0xFA, 0xD2, LD_ADDRESS_A, 0x09, 0xD3, JP, 0xEA, 0x40]);
        assert_eq!(&rom[dex.off..dex.off + 4], &[JP, 0x0D, 0x60, NOP]);

        patch_starter_dex(&mut rom, dex, &[1, 4, 7]);
        assert_eq!(&rom[0x5E000..0x5E005], &[LD_A, 0b100_1001, LD_ADDRESS_A, 0xF7, 0xD2], "a patched ROM is patched again");
        let mut other = vec![0u8; 0x60000];
        patch_starter_dex(&mut other, dex, &[1, 4, 7]);
        assert!(other.iter().all(|&b| b == 0), "other code stays untouched");
    }
}

#[cfg(test)]
mod text_tests {
    use super::*;

    #[test]
    fn gen1_keeps_its_opening_and_names_the_new_starter() {
        let info = crate::rom_registry::gbc::lookup_rom(&{
            let mut header = vec![0u8; 0x150];
            header[0x134..0x134 + 11].copy_from_slice(b"POKEMON RED");
            header[0x14A] = 1;
            header
        })
        .unwrap();
        let mut rom = vec![0u8; 0x100000];
        let pikachu = info.pokemon_names + (0x54 - 1) * info.pokemon_name_length; // internal ID of Pikachu
        rom[pikachu..pikachu + 8].copy_from_slice(&[0x8F, 0x88, 0x8A, 0x80, 0x82, 0x87, 0x94, 0x50]);
        let at = info.starter_texts[0];
        rom[at - 1] = TEXT_START;
        rom[at..at + 12].copy_from_slice(&SO_YOU_WANT);
        write_starter_texts(&mut rom, info, &[0x54]);
        assert_eq!(&rom[at + 12..at + 23], &[LINE, 0x8F, 0x88, 0x8A, 0x80, 0x82, 0x87, 0x94, QUESTION_MARK, DONE, 0]);
        let second = info.starter_texts[1];
        write_starter_texts(&mut rom, info, &[0x54, 0x54]);
        assert!(rom[second..second + 12].iter().all(|&b| b == 0), "a text that isn't there stays alone");
    }
}
