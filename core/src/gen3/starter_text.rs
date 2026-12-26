//! FireRed/LeafGreen: Prof. Oak names the starter in each Poké Ball's script ("So, you want to
//! go with the GRASS POKéMON BULBASAUR?"). UPR-FVX's `StarterText[]` lines say where that text
//! is and give a template; this writes the template for the new starters, wrapped the way UPR's
//! `formatTextWithReplacements` wraps it. A text that no longer fits moves to free space.
//! Cosmetic: anything unexpected leaves the old text alone.

use crate::gen3::base_stats::{BASE_STATS_ENTRY_SIZE, find_base_stats_table};
use crate::gen3::constants::START_ADDRESS;
use crate::gen3::spoiler_log::{find_species_names, pointer};
use crate::gen3::starters::starter_offsets;
use crate::gen3::text::encode_char;
use crate::bytes::read_u16;
use crate::rom_registry::{RomInfo, StarterText};

const END: u8 = 0xFF;
const SPACE: u8 = 0x00;
const NEW_LINE: u8 = 0xFE;
const SCROLL: u8 = 0xFA;
const PARAGRAPH: u8 = 0xFB;
/// `\v01`: the player's name and the other buffers. A name has up to seven characters; counted
/// as eight when wrapping, all six vanilla FRLG (U) starter texts come out byte for byte. UPR
/// counts the code's two bytes, which lets a long name run past the edge.
const BUFFER: u8 = 0xFD;
const BUFFER_WIDTH: usize = 8;
/// UPR `Gen3Constants.regularTextboxCharsPerLine`; a line also breaks after a sentence once it
/// is half full.
const CHARS_PER_LINE: usize = 36;
const SENTENCE_BREAK: usize = CHARS_PER_LINE / 2;
/// `.`, `?`, `!`, `,`
const SENTENCE_ENDS: [u8; 4] = [0xAD, 0xAC, 0xAB, 0xB8];

/// Map header → events at +4 → people at +4, 24 bytes each with the script pointer at +16.
const MAP_EVENTS: usize = 4;
const EVENTS_PEOPLE: usize = 4;
const PERSON_SIZE: usize = 24;
const PERSON_SCRIPT: usize = 16;
/// UPR's free space: runs of at least this many 0xFF bytes from `FreeSpace` on, used after a
/// margin; pointer copies of a moved text are looked for this far around the pointer.
const FREE_RUN: usize = 0x100;
const FREE_MARGIN: usize = 0x10;
const POINTER_SEARCH_RADIUS: usize = 500;

const TYPES: usize = 6;
const NORMAL: u8 = 0;
/// English names (UPR writes these too); only the English templates use `[type]`.
const TYPE_NAMES: [&str; 18] = [
    "NORMAL", "FIGHTING", "FLYING", "POISON", "GROUND", "ROCK", "BUG", "GHOST", "STEEL", "???", "FIRE", "WATER", "GRASS",
    "ELECTRIC", "PSYCHIC", "ICE", "DRAGON", "DARK",
];

/// Rewrites Oak's text for each ball after the starters changed.
pub fn write_frlg_starter_texts(rom: &mut [u8], info: &RomInfo) {
    if info.is_japanese {
        return;
    }
    let (Some(names), Some(stats), Some(free_space)) =
        (find_species_names(rom, info.pokemon_name_length), find_base_stats_table(rom), info.free_space)
    else {
        return;
    };
    let starters = starter_offsets(info.starter_pokemon_offset as usize, true).map(|offset| read_u16(rom, offset) as usize);
    for entry in &info.starter_texts {
        let Some(&species) = starters.get(entry.ball) else { continue };
        let name = &rom[names + species * info.pokemon_name_length..][..info.pokemon_name_length];
        let name = name.split(|&b| b == END).next().unwrap_or_default().to_vec();
        let types = &rom[stats + species * BASE_STATS_ENTRY_SIZE + TYPES..][..2];
        let kind = if types[0] == NORMAL && types[1] != NORMAL { types[1] } else { types[0] };
        let kind = TYPE_NAMES.get(kind as usize).and_then(|n| n.chars().map(encode_char).collect::<Option<Vec<u8>>>());
        let (Some(kind), Some(at)) = (kind, text_pointer(rom, info, entry)) else { continue };
        if let Some(text) = format(&entry.template, &name, &kind) {
            place(rom, at, &text, free_space);
        }
    }
}

/// Where the script holds the pointer to the text.
fn text_pointer(rom: &[u8], info: &RomInfo, entry: &StarterText) -> Option<usize> {
    let group = pointer(rom, info.map_headers_offset as usize + entry.map_bank * 4)?;
    let header = pointer(rom, group + entry.map_number * 4)?;
    let events = pointer(rom, header + MAP_EVENTS)?;
    if entry.person == 0 || (*rom.get(events)? as usize) < entry.person {
        return None;
    }
    let people = pointer(rom, events + EVENTS_PEOPLE)?;
    let mut script = pointer(rom, people + (entry.person - 1) * PERSON_SIZE + PERSON_SCRIPT)?;
    let (last, steps) = entry.path.split_last()?;
    for step in steps {
        script = pointer(rom, script + step)?;
    }
    pointer(rom, script + last).map(|_| script + last)
}

/// The template with the replacements, wrapped into lines and terminated.
fn format(template: &str, starter: &[u8], kind: &[u8]) -> Option<Vec<u8>> {
    let (body, ends_with_paragraph) = match template.strip_suffix("\\p") {
        Some(body) => (body, true),
        None => (template, false),
    };
    let body = body.replace("\\n", " ").replace("\\l", " ");
    let mut out = Vec::new();
    for (p, paragraph) in body.split("\\p").enumerate() {
        if p > 0 {
            out.push(PARAGRAPH);
        }
        let mut lines: Vec<Vec<u8>> = Vec::new();
        let mut line: Vec<u8> = Vec::new();
        let (mut words, mut width) = (0, 0);
        for word in paragraph.split(' ') {
            let (word, word_width) = encode_word(word, starter, kind)?;
            let needed = word_width + usize::from(words > 0);
            let sentence_done = width >= SENTENCE_BREAK && line.last().is_some_and(|b| SENTENCE_ENDS.contains(b));
            if width + needed > CHARS_PER_LINE || sentence_done {
                if words > 0 {
                    lines.push(std::mem::take(&mut line));
                }
                (line, words, width) = (word, 1, word_width);
            } else {
                if words > 0 {
                    line.push(SPACE);
                }
                line.extend(word);
                words += 1;
                width += needed;
            }
        }
        if words > 0 {
            lines.push(line);
        }
        for (i, line) in lines.into_iter().enumerate() {
            match i {
                0 => {}
                1 => out.push(NEW_LINE),
                _ => out.push(SCROLL),
            }
            out.extend(line);
        }
    }
    if ends_with_paragraph {
        out.push(PARAGRAPH);
    }
    out.push(END);
    Some(out)
}

/// One word and its width in characters: text, `[starter]`, `[type]` and `\vXX` buffers.
/// Names stay one word, spaces and all.
fn encode_word(mut word: &str, starter: &[u8], kind: &[u8]) -> Option<(Vec<u8>, usize)> {
    let mut out = Vec::new();
    let mut buffers = 0;
    while !word.is_empty() {
        if let Some(rest) = word.strip_prefix("[starter]") {
            out.extend(starter);
            word = rest;
        } else if let Some(rest) = word.strip_prefix("[type]") {
            out.extend(kind);
            word = rest;
        } else if let Some(rest) = word.strip_prefix("\\v") {
            out.extend([BUFFER, u8::from_str_radix(rest.get(..2)?, 16).ok()?]);
            buffers += 1;
            word = &rest[2..];
        } else {
            let c = word.chars().next()?;
            out.push(encode_char(c)?);
            word = &word[c.len_utf8()..];
        }
    }
    let width = out.len() - 2 * buffers + BUFFER_WIDTH * buffers;
    Some((out, width))
}

/// Writes `text` over the old one if it fits, else into free space, repointing the pointer at
/// `at` and its copies nearby (UPR `searchForPointerCopies`).
fn place(rom: &mut [u8], at: usize, text: &[u8], free_space: usize) -> Option<()> {
    let old = pointer(rom, at)?;
    let old_len = rom[old..].iter().position(|&b| b == END)? + 1;
    if text.len() <= old_len {
        rom[old..old + old_len].fill(END);
        rom[old..old + text.len()].copy_from_slice(text);
        return Some(());
    }
    let target = free_run(rom, free_space, text.len())?;
    let old_pointer: [u8; 4] = rom[at..at + 4].try_into().ok()?;
    let new_pointer = (START_ADDRESS + target as u32).to_le_bytes();
    let window = at.saturating_sub(POINTER_SEARCH_RADIUS)..(at + POINTER_SEARCH_RADIUS).min(rom.len() - 4);
    let copies: Vec<usize> = window.filter(|&i| rom[i..i + 4] == old_pointer).collect();
    rom[target..target + text.len()].copy_from_slice(text);
    for copy in copies {
        rom[copy..copy + 4].copy_from_slice(&new_pointer);
    }
    Some(())
}

/// The first run of unused bytes from `start` that holds `len` bytes after the margin.
fn free_run(rom: &[u8], start: usize, len: usize) -> Option<usize> {
    let needed = FREE_RUN.max(len + 2 * FREE_MARGIN);
    let mut run_start = start;
    for (i, &byte) in rom.iter().enumerate().skip(start) {
        if byte != END {
            run_start = i + 1;
        } else if i + 1 - run_start >= needed {
            return Some(run_start + FREE_MARGIN);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(s: &str) -> Vec<u8> {
        s.chars().map(|c| encode_char(c).unwrap()).collect()
    }

    #[test]
    fn wraps_at_36_characters_and_keeps_names_whole() {
        let template = "I see! [starter] is your choice. It's very easy to raise.\\pSo, \\v01, you want to go with the [type] POKéMON [starter]?";
        let text = format(template, &encode("MR. MIME"), &encode("PSYCHIC")).unwrap();
        let mut expected = encode("I see! MR. MIME is your choice.");
        expected.push(NEW_LINE);
        expected.extend(encode("It's very easy to raise."));
        expected.push(PARAGRAPH);
        expected.extend(encode("So, "));
        expected.extend([BUFFER, 0x01]);
        expected.extend(encode(", you want to go with"));
        expected.push(NEW_LINE);
        expected.extend(encode("the PSYCHIC POKéMON MR. MIME?"));
        expected.push(END);
        assert_eq!(text, expected);
    }

    #[test]
    fn a_longer_text_moves_to_free_space_and_every_nearby_pointer_follows() {
        let mut rom = vec![0u8; 0x1000];
        rom[0x100..0x104].copy_from_slice(&[1, 2, 3, END]); // old text
        let old = (START_ADDRESS + 0x100).to_le_bytes();
        rom[0x200..0x204].copy_from_slice(&old);
        rom[0x220..0x224].copy_from_slice(&old); // a copy in the same script
        rom[0x800..].fill(END);
        place(&mut rom, 0x200, &[7; 10], 0x400).unwrap();
        let moved = (START_ADDRESS + 0x800 + FREE_MARGIN as u32).to_le_bytes();
        assert_eq!((&rom[0x200..0x204], &rom[0x220..0x224]), (&moved[..], &moved[..]));
        assert_eq!(&rom[0x810..0x81A], &[7; 10]);
        place(&mut rom, 0x200, &[9, END], 0x400).unwrap();
        assert_eq!(&rom[0x810..0x81A], &[9, END, END, END, END, END, END, END, END, END], "a shorter text stays in place");
    }
    #[test]
    #[ignore = "requires the local FireRed and LeafGreen (U) ROMs"]
    fn the_templates_rebuild_the_vanilla_texts_and_name_the_new_starters() {
        use crate::gen3::text::decode;
        for file in [crate::test_roms::FIRERED_U, crate::test_roms::LEAFGREEN_U] {
            let rom = crate::read_test_rom(file);
            let info = crate::rom_registry::lookup_rom(crc32fast::hash(&rom)).unwrap();
            assert_eq!(info.starter_texts.len(), 3, "{file}");
            let names = find_species_names(&rom, info.pokemon_name_length).unwrap();
            let name = |rom: &[u8], species: usize| decode(rom, names + species * info.pokemon_name_length, info.pokemon_name_length, false);
            for entry in &info.starter_texts {
                let at = text_pointer(&rom, info, entry).unwrap();
                let old = pointer(&rom, at).unwrap();
                let vanilla = &rom[old..old + rom[old..].iter().position(|&b| b == END).unwrap() + 1];
                let species = read_u16(&rom, starter_offsets(info.starter_pokemon_offset as usize, true)[entry.ball]) as usize;
                let kind = ["GRASS", "FIRE", "WATER"][entry.ball];
                let rebuilt = format(&entry.template, &name(&rom, species).chars().map(|c| encode_char(c).unwrap()).collect::<Vec<_>>(), &kind.chars().map(|c| encode_char(c).unwrap()).collect::<Vec<_>>()).unwrap();
                assert_eq!(rebuilt, vanilla, "{file}, ball {}: line breaks included", entry.ball);
            }
            let randomized = crate::randomize_rom(rom.clone(), 1, crate::Options::new()).unwrap();
            for entry in &info.starter_texts {
                let at = text_pointer(&randomized, info, entry).unwrap();
                let text = decode(&randomized, pointer(&randomized, at).unwrap(), 500, false);
                let species = read_u16(&randomized, starter_offsets(info.starter_pokemon_offset as usize, true)[entry.ball]) as usize;
                println!("{file} ball {}: {text}", entry.ball);
                assert_eq!(text.matches(name(&randomized, species).as_str()).count(), 2, "{text}");
            }
        }
    }
}
