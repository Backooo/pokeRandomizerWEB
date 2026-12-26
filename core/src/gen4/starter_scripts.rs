//! What else names the Gen 4 starters, as UPR-FVX patches it: scripts pick the rival's starter
//! (and in Diamond/Pearl/Platinum the tag battle partners') by comparing yours with fixed species,
//! the Diamond/Pearl/Platinum selection screen draws its Pokémon from code that computes them,
//! and the screen's text names them.

use crate::bytes::{read_u16, read_u32, write_u16};
use crate::nds::NdsRom;
use crate::nds::text::{Messages, read_messages, replace_all, write_messages};
use crate::nds::type_words::swap_starter_types;
use crate::rom_registry::gen4::{Gen4Kind, Gen4RomInfo};

const TURTWIG: u16 = 387;
const CYNDAQUIL: u8 = 155;
/// Script command that compares a variable with a value.
const COMPARE: u8 = 0x11;
const DP_RIVAL_SCRIPTS: &[usize] = &[34, 90, 118, 180, 195, 394];
const PT_RIVAL_SCRIPTS: &[usize] = &[31, 36, 112, 123, 186, 427, 429, 1096];
const HGSS_RIVAL_SCRIPTS: &[usize] = &[7, 23, 96, 110, 819, 850, 866];
/// Store the starter in 0x800C, compare it with Turtwig, jump if equal.
const DPPT_RIVAL_MAGIC: [u8; 13] = [0xDE, 0x00, 0x0C, 0x80, COMPARE, 0x00, 0x0C, 0x80, 0x83, 0x01, 0x1C, 0x00, 0x01];
/// Store the starter in 0x800C, compare it with Chikorita, jump if not equal.
const HGSS_RIVAL_MAGIC: [u8; 13] = [0xCE, 0x00, 0x0C, 0x80, COMPARE, 0x00, 0x0C, 0x80, 152, 0x00, 0x1C, 0x00, 0x05];
/// What a DPPt rival check jumps to: a trainer battle, the Hall of Fame check, Platinum's starter battle.
const RIVAL_TARGETS: [u16; 2] = [0xE5, 0x28F];
const PLATINUM_STARTER_BATTLE: u16 = 0x125;
const DP_TAG_SCRIPTS: &[usize] = &[2, 131, 230];
const PT_TAG_SCRIPTS: &[usize] = &[2, 136, 201, 236];
const TAG_MAGIC: [u8; 8] = [0xDE, 0x00, 0x0C, 0x80, 0x28, 0x00, 0x04, 0x80];
/// Compare 0x800C with Chimchar, jump if equal.
const TAG_MAGIC_2: [u8; 9] = [COMPARE, 0x00, 0x0C, 0x80, 0x86, 0x01, 0x1C, 0x00, 0x01];
const RETURN: u16 = 0x1B;

fn occurrences(data: &[u8], needle: &[u8]) -> Vec<usize> {
    data.windows(needle.len()).enumerate().filter(|(_, w)| *w == needle).map(|(i, _)| i).collect()
}

/// Where a relative script jump whose 4-byte distance sits at `at` lands, if inside `len` bytes.
fn jump_target(data: &[u8], at: usize, len: usize) -> Option<usize> {
    let distance = read_u32(data, at) as i32 as i64;
    usize::try_from(at as i64 + 4 + distance).ok().filter(|&target| target + 6 <= len)
}

/// The rival (and DPPt's tag partners) check your starter against the original first and second
/// starter; those checks get the new ones. Scripts that don't match stay as they are.
pub fn patch_rival_scripts(nds: &mut NdsRom, info: &Gen4RomInfo, starters: [u16; 3]) -> Result<(), String> {
    let scripts = nds.view().narc_members(info.file("Scripts")?)?;
    let (rival_scripts, tag_scripts) = match info.kind {
        Gen4Kind::DiamondPearl => (DP_RIVAL_SCRIPTS, DP_TAG_SCRIPTS),
        Gen4Kind::Platinum => (PT_RIVAL_SCRIPTS, PT_TAG_SCRIPTS),
        Gen4Kind::HeartGoldSoulSilver => (HGSS_RIVAL_SCRIPTS, &[][..]),
    };
    for range in rival_scripts.iter().filter_map(|&n| scripts.get(n)) {
        let data = &mut nds.bytes[range.clone()];
        let len = data.len();
        if info.kind == Gen4Kind::HeartGoldSoulSilver {
            // if Chikorita, else if Cyndaquil, else: the second compare lies where the jump lands
            let [base] = occurrences(data, &HGSS_RIVAL_MAGIC)[..] else { continue };
            write_u16(data, base + 8, starters[0]);
            if let Some(second) = jump_target(data, base + HGSS_RIVAL_MAGIC.len(), len)
                && data[second] == COMPARE
                && data[second + 4] == CYNDAQUIL
            {
                write_u16(data, second + 4, starters[1]);
            }
            continue;
        }
        for base in occurrences(data, &DPPT_RIVAL_MAGIC) {
            let Some(target) = jump_target(data, base + DPPT_RIVAL_MAGIC.len(), len) else { continue };
            let command = read_u16(data, target);
            let platinum_battle = info.kind == Gen4Kind::Platinum && command == PLATINUM_STARTER_BATTLE;
            if (RIVAL_TARGETS.contains(&command) || platinum_battle) && base + 0x17 <= len {
                write_u16(data, base + 8, starters[0]);
                write_u16(data, base + 0x15, starters[1]);
            }
        }
    }
    for range in tag_scripts.iter().filter_map(|&n| scripts.get(n)) {
        let data = &mut nds.bytes[range.clone()];
        let len = data.len();
        for base in occurrences(data, &TAG_MAGIC) {
            let second = base + TAG_MAGIC.len() + 2;
            if data.get(second..second + TAG_MAGIC_2.len()) != Some(&TAG_MAGIC_2) || base + 0x23 > len {
                continue;
            }
            let Some(target) = jump_target(data, second + TAG_MAGIC_2.len(), len) else { continue };
            if read_u16(data, target) != RETURN {
                continue;
            }
            let first_or_third = if read_u16(data, base + 0x21) == TURTWIG { starters[0] } else { starters[2] };
            write_u16(data, base + 0x21, first_or_third);
            write_u16(data, base + 0xE, starters[1]);
        }
    }
    Ok(())
}

/// The DPPt selection screen loads each starter's graphics from `0x200 + 4 * (i + 1)` through a
/// pointer; UPR-FVX moves that pointer's base so two `add`/`sub` instructions per starter fit,
/// which turn `4 * (i + 1)` into the new species. Cosmetic, so a ROM without the code stays alone;
/// returns whether it was patched.
pub fn patch_starter_graphics(overlay: &mut [u8], info: &Gen4RomInfo, starters: [u16; 3]) -> bool {
    if info.kind == Gen4Kind::HeartGoldSoulSilver {
        return false;
    }
    let Some(mut at) = crate::bytes::find_unique(overlay, &info.starter_graphics_prefix).map(|o| o + info.starter_graphics_prefix.len()) else {
        return false;
    };
    const ADD_R5_R5_R0: u16 = 0x182D;
    const LDR_R0_R5: u16 = 0x6828;
    const ADD_R0: u16 = 0x3200;
    const SUB_INSTEAD: u16 = 0x0800;
    if at + 0x20 + 3 * 0xE + 1 > overlay.len() {
        return false;
    }
    // a ROM randomized before keeps its moved instructions; only the adds change
    if read_u16(overlay, at) != ADD_R5_R5_R0 {
        let word = |o: &[u8], i: usize| read_u16(o, at + i);
        let moved = word(overlay, 0xA);
        write_u16(overlay, at + 0xC, moved);
        if at.is_multiple_of(4) {
            overlay[at + 0xC] = overlay[at + 0xC].wrapping_sub(1); // the pc-relative load moved closer to its constant
        }
        let moved = word(overlay, 0x8);
        write_u16(overlay, at + 0xA, moved);
        overlay[at + 0xA] = overlay[at + 0xA].wrapping_sub(1); // the bl moved 2 bytes away from its target
        for i in [0x8, 0x6, 0x4] {
            let moved = word(overlay, i - 2);
            write_u16(overlay, at + i, moved);
        }
        write_u16(overlay, at + 0x2, LDR_R0_R5);
        write_u16(overlay, at, ADD_R5_R5_R0);
        write_u16(overlay, at + 0x16, LDR_R0_R5);
        for i in 0..3 {
            let starter = at + 0x20 + i * 0xE;
            let moved = read_u16(overlay, starter + 4);
            write_u16(overlay, starter + 2, moved);
        }
    }
    at += 0x20;
    for (i, &species) in starters.iter().enumerate() {
        let base = 4 * (i as i32 + 1);
        let difference = species as i32 - base;
        let (mut first, mut second) = (ADD_R0, ADD_R0);
        let amount = if difference < 0 {
            first |= SUB_INSTEAD;
            -difference
        } else if difference > 255 {
            second |= 0xFF;
            difference - 255
        } else {
            difference
        };
        first |= amount as u16 & 0xFF;
        overlay[at] = base as u8;
        write_u16(overlay, at + 4, first);
        write_u16(overlay, at + 8, second);
        at += 0xE;
    }
    overlay[at] = 1; // was 0x81 with the old base
    if let Some(inner) = crate::bytes::find_unique(overlay, &info.starter_graphics_prefix_inner) {
        overlay[inner + info.starter_graphics_prefix_inner.len() + 1] = 0x68;
    }
    true
}

/// The selection screen's text names starter i in string i + 1 (HGSS also in i + 4, UPR's
/// indices), DPPt with its Pokédex category. Unlike UPR, which writes English sentences, only the
/// names (and categories) change, so the text stays in the ROM's language. Cosmetic: strings
/// without the old name stay as they are.
/// The HGSS selection screen strings naming each starter's type.
const HGSS_TYPE_TEXTS: [&[usize]; 3] = [&[1, 4], &[2, 5], &[3, 6]];

pub fn rename_starters_in_text(nds: &mut NdsRom, info: &Gen4RomInfo, old: [u16; 3], new: [u16; 3]) -> Option<()> {
    let text = info.text.as_ref()?;
    let path = info.file("Text").ok()?;
    let read = |index| read_messages(nds.view(), path, index);
    let names = read(text.pokemon_names)?;
    let hgss = info.kind == Gen4Kind::HeartGoldSoulSilver;
    let categories = if hgss { None } else { Some(read(text.pokedex_categories?)?) };
    let index = text.starter_screen?;
    let mut screen = read(index)?;
    let entry = |list: &Messages, species: u16| list.strings.get(species as usize).cloned();
    // types first, so a new name can't be taken for a type word; HGSS names them twice
    let mut changed = hgss
        && swap_starter_types(nds.view(), info.file("PokemonStats").ok()?, path, false, old, new, &mut screen.strings, HGSS_TYPE_TEXTS);
    for i in 0..3 {
        let mut pairs = vec![(entry(&names, old[i])?, entry(&names, new[i])?)];
        if let Some(categories) = &categories {
            pairs.push((entry(categories, old[i])?, entry(categories, new[i])?));
        }
        let strings = if hgss { vec![i + 1, i + 4] } else { vec![i + 1] };
        for n in strings {
            if let Some(string) = screen.strings.get_mut(n) {
                changed |= replace_all(string, &pairs);
            }
        }
    }
    changed.then_some(())?;
    write_messages(nds, path, index, &screen)
}

#[cfg(test)]
mod real_rom_tests {
    use super::*;
    use crate::nds::NdsView;
    use crate::rom_registry::gen4::lookup_rom;

    #[test]
    #[ignore = "requires the local Diamond, Pearl, Platinum, HeartGold and SoulSilver (U) ROMs"]
    fn the_selection_screen_code_and_text_fit_the_real_roms() {
        for file in crate::test_roms::GEN4 {
            let mut nds = NdsRom::new(crate::read_test_rom(file)).unwrap();
            let view = NdsView { bytes: &nds.bytes };
            let info = lookup_rom(&view.game_code(), view.version()).unwrap();
            let hgss = info.kind == Gen4Kind::HeartGoldSoulSilver;
            let old = if hgss { [152, 155, 158] } else { [387, 390, 393] };
            assert!(rename_starters_in_text(&mut nds, info, old, [25, 1, 4]).is_some(), "{file}: text");
            if hgss {
                let text = &info.text.as_ref().unwrap();
                let screen = read_messages(nds.view(), info.file("Text").unwrap(), text.starter_screen.unwrap()).unwrap();
                let screen: Vec<String> = screen.strings.iter().map(|s| crate::nds::text::to_plain(s)).collect();
                assert!(screen[1].ends_with("PIKACHU,the Electric-type Pokémon?"), "{file}: {}", screen[1]);
                assert!(screen[5].starts_with("BULBASAUR, the Grass-type Pokémon"), "{file}: {}", screen[5]);
                assert!(screen[6].starts_with("CHARMANDER, the Fire-type Pokémon"), "{file}: {}", screen[6]);
            }
            if !hgss {
                let mut overlay = nds.view().overlay(info.starter_overlay).unwrap();
                assert!(patch_starter_graphics(&mut overlay, info, [25, 1, 4]), "{file}: selection screen");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytes::write_u32;
    use crate::nds::{narc, test_rom::Builder};
    use crate::rom_registry::gen4::lookup_rom;

    fn rom_with_scripts(info: &Gen4RomInfo, scripts: Vec<(usize, Vec<u8>)>) -> NdsRom {
        let mut members = vec![vec![0u8; 4]; 1100];
        for (n, data) in scripts {
            members[n] = data;
        }
        let mut builder = Builder::new();
        builder.files.push((info.file("Scripts").unwrap().into(), narc::build(&members)));
        NdsRom::new(builder.build()).unwrap()
    }

    fn script(rom: &NdsRom, info: &Gen4RomInfo, n: usize) -> Vec<u8> {
        let range = rom.view().narc_members(info.file("Scripts").unwrap()).unwrap()[n].clone();
        rom.bytes[range].to_vec()
    }

    #[test]
    fn platinum_rival_and_tag_checks_get_the_new_starters() {
        let info = lookup_rom("CPUE", 0).unwrap();
        // rival: magic, jump +8 to a trainer battle; the Chimchar compare's value sits at 0x15
        let mut rival = vec![0u8; 0x40];
        rival[..13].copy_from_slice(&DPPT_RIVAL_MAGIC);
        write_u32(&mut rival, 13, 8);
        write_u16(&mut rival, 0x15, 390);
        write_u16(&mut rival, 13 + 4 + 8, 0xE5);
        let mut not_rival = rival.clone();
        write_u16(&mut not_rival, 13 + 4 + 8, 0x2);
        // tag battle: magic, 2 bytes, Chimchar compare, jump +0x10 to a return, Turtwig at 0x21
        let mut tag = vec![0u8; 0x50];
        tag[..8].copy_from_slice(&TAG_MAGIC);
        tag[10..19].copy_from_slice(&TAG_MAGIC_2);
        write_u32(&mut tag, 19, 0x10);
        write_u16(&mut tag, 19 + 4 + 0x10, RETURN);
        write_u16(&mut tag, 0x21, TURTWIG);
        let mut rom = rom_with_scripts(info, vec![(31, rival), (36, not_rival), (2, tag)]);

        patch_rival_scripts(&mut rom, info, [10, 20, 30]).unwrap();
        let rival = script(&rom, info, 31);
        assert_eq!((read_u16(&rival, 8), read_u16(&rival, 0x15)), (10, 20));
        assert_eq!(read_u16(&script(&rom, info, 36), 8), TURTWIG, "a check that leads elsewhere stays");
        let tag = script(&rom, info, 2);
        assert_eq!((read_u16(&tag, 0x21), read_u16(&tag, 0xE)), (10, 20));
    }

    #[test]
    fn heartgold_rival_checks_follow_the_jump_to_the_second_compare() {
        let info = lookup_rom("IPKE", 0).unwrap();
        let mut rival = vec![0u8; 0x40];
        rival[..13].copy_from_slice(&HGSS_RIVAL_MAGIC);
        write_u32(&mut rival, 13, 6); // to 13 + 4 + 6 = 23
        rival[23..29].copy_from_slice(&[COMPARE, 0x00, 0x0C, 0x80, CYNDAQUIL, 0x00]);
        let mut rom = rom_with_scripts(info, vec![(7, rival)]);
        patch_rival_scripts(&mut rom, info, [10, 20, 30]).unwrap();
        let rival = script(&rom, info, 7);
        assert_eq!((read_u16(&rival, 8), read_u16(&rival, 27)), (10, 20));
    }

    #[test]
    fn the_selection_screen_text_names_the_new_starters_in_its_own_words() {
        use crate::nds::text::{gen4_decrypt, gen4_encrypt};
        let info = lookup_rom("CPUE", 0).unwrap();
        let text = info.text.as_ref().unwrap();
        // species 1..=3 named [1, 1], [2, 2], [3, 3]; categories [11], [12], [13]
        let mut names = vec![vec![]; 4];
        let mut categories = vec![vec![]; 4];
        for s in 1..4u16 {
            names[s as usize] = vec![s, s];
            categories[s as usize] = vec![10 + s];
        }
        // string 1 names starter 0: "[11] [1 1]!"
        let screen = vec![vec![0x50], vec![11, 0x1DE, 1, 1, 0x1AB], vec![0x60], vec![0x70]];
        let mut members = vec![vec![0u8; 4]; text.starter_screen.unwrap().max(text.pokemon_names).max(text.pokedex_categories.unwrap()) + 1];
        members[text.pokemon_names] = gen4_encrypt(&Messages::gen4(names));
        members[text.pokedex_categories.unwrap()] = gen4_encrypt(&Messages::gen4(categories));
        members[text.starter_screen.unwrap()] = gen4_encrypt(&Messages::gen4(screen));
        let mut builder = Builder::new();
        builder.files.push((info.file("Text").unwrap().into(), narc::build(&members)));
        let mut rom = NdsRom::new(builder.build()).unwrap();

        rename_starters_in_text(&mut rom, info, [1, 2, 3], [3, 1, 2]).unwrap();
        let range = rom.view().narc_members(info.file("Text").unwrap()).unwrap()[text.starter_screen.unwrap()].clone();
        let strings = gen4_decrypt(&rom.bytes[range]).unwrap().strings;
        assert_eq!(strings[1], [13, 0x1DE, 3, 3, 0x1AB], "category and name of the new starter, the rest kept");
        assert_eq!(strings[2], [0x60]);
        assert!(rename_starters_in_text(&mut rom, info, [1, 2, 3], [3, 1, 2]).is_none(), "the old names are gone now");
    }

    #[test]
    fn the_selection_screen_code_computes_the_new_starters() {
        let info = lookup_rom("ADAE", 5).unwrap();
        let prefix = &info.starter_graphics_prefix;
        let mut overlay = vec![0u8; 0x200];
        let at = 0x40 + prefix.len(); // a multiple of 4, so the load's offset shrinks as well
        overlay[0x40..at].copy_from_slice(prefix);
        for i in (0..0x60).step_by(2) {
            write_u16(&mut overlay, at + i, 0x1000 + i as u16);
        }
        patch_starter_graphics(&mut overlay, info, [1, 300, 151]);
        let words: Vec<u16> = (0..0xE).step_by(2).map(|i| read_u16(&overlay, at + i)).collect();
        assert_eq!(words, [0x182D, 0x6828, 0x1002, 0x1004, 0x1006, 0x1007, 0x1009]);
        assert_eq!(read_u16(&overlay, at + 0x16), 0x6828);
        let first = at + 0x20;
        assert_eq!((overlay[first], read_u16(&overlay, first + 4), read_u16(&overlay, first + 8)), (4, 0x3A03, 0x3200), "4 - 3");
        let second = first + 0xE;
        assert_eq!((overlay[second], read_u16(&overlay, second + 4), read_u16(&overlay, second + 8)), (8, 0x3200 | 37, 0x32FF), "8 + 255 + 37");
        assert_eq!(read_u16(&overlay, second + 2), 0x1000 + 0x20 + 0xE + 4, "the instruction moved up");
        let before = overlay.clone();
        patch_starter_graphics(&mut overlay, info, [1, 300, 151]);
        assert_eq!(overlay, before, "patching again only rewrites the same adds");
    }
}

