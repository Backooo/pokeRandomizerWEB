//! DS game text: the message files Gen 4 and Gen 5 keep in a NARC (one member per list of
//! strings). Both encrypt their strings; ported from UPR-FVX `PokeTextData` (Gen 4) and
//! `PPTxtHandler` (Gen 5), with their character tables (`romentries/texttables`).

use std::collections::HashMap;
use std::sync::OnceLock;

use super::{NdsRom, NdsView, narc};
use crate::bytes::{read_u16, read_u32};

const END: u16 = 0xFFFF;
/// A placeholder (a name, a number) with its argument count; names never hold one.
const VARIABLE_GEN4: u16 = 0xFFFE;
const VARIABLE_GEN5: u16 = 0xF000;
const COMPRESSED: u16 = 0xF100;

fn table(raw: &'static str) -> HashMap<u16, &'static str> {
    raw.lines()
        .filter_map(|line| {
            let (code, text) = line.split_once('=')?;
            // the games draw "PKMN" (as in "PKMN Trainer") with two glyphs
            let text = match text.trim_start_matches('\\') {
                "[PK]" => "PK",
                "[MN]" => "MN",
                _ => text,
            };
            // control codes (`\x0000`, `\n`) aren't part of a name
            (!text.starts_with('\\')).then_some((u16::from_str_radix(code, 16).ok()?, text))
        })
        .collect()
}

fn gen4_table() -> &'static HashMap<u16, &'static str> {
    static TABLE: OnceLock<HashMap<u16, &'static str>> = OnceLock::new();
    TABLE.get_or_init(|| table(include_str!("../../../romentries/texttables/Generation4.tbl")))
}

fn gen5_table() -> &'static HashMap<u16, &'static str> {
    static TABLE: OnceLock<HashMap<u16, &'static str>> = OnceLock::new();
    TABLE.get_or_init(|| table(include_str!("../../../romentries/texttables/Generation5.tbl")))
}

fn u16_at(data: &[u8], offset: usize) -> Option<u16> {
    (offset + 2 <= data.len()).then(|| read_u16(data, offset))
}

fn u32_at(data: &[u8], offset: usize) -> Option<usize> {
    (offset + 4 <= data.len()).then(|| read_u32(data, offset) as usize)
}

/// 9-bit characters packed into the 15 (Gen 4) or 16 (Gen 5) low bits of each word, after the
/// 0xF100 marker; a character with all bits set (Gen 5: its low byte) ends the text.
fn decompress(words: &[u16], bits: u32) -> Vec<u16> {
    let mut out = Vec::new();
    let mut buffer = 0u32;
    let mut held = 0;
    for &word in &words[1..] {
        buffer |= ((word as u32) & ((1 << bits) - 1)) << held;
        held += bits;
        while held >= 9 {
            let c = (buffer & 0x1FF) as u16;
            buffer >>= 9;
            held -= 9;
            let ended = if bits == 15 { c == 0x1FF } else { c & 0xFF == 0xFF };
            if ended {
                return out;
            }
            // Gen 5 drops the padding values 0 and 1
            if bits == 15 || c > 1 {
                out.push(c);
            }
        }
    }
    out
}

fn to_text(chars: &[u16], variable: u16, table: &HashMap<u16, &str>, plain_unicode: bool) -> String {
    let mut text = String::new();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        if c == END {
            break;
        }
        if c == variable {
            // code, argument count, then the arguments
            i += 3 + *chars.get(i + 2).unwrap_or(&0) as usize;
            continue;
        }
        if let Some(t) = table.get(&c) {
            text.push_str(t);
        } else if plain_unicode && c > 20 && c <= 0xFFF0 {
            text.extend(char::from_u32(c as u32));
        }
        i += 1;
    }
    text.trim().to_string()
}

/// A decrypted Gen 4 message file: each string's characters up to its end marker (compressed
/// strings unpacked), and the file's key for writing it back.
pub struct Messages {
    pub strings: Vec<Vec<u16>>,
    key: u16,
}

fn until_end(chars: &[u16]) -> Vec<u16> {
    chars.iter().copied().take_while(|&c| c != END).collect()
}

/// A Gen 4 message file: u16 count and key, then (offset, length) pairs XORed with a key per
/// string; each string's characters are XORed with a key that steps by 0x493D.
pub fn gen4_decrypt(data: &[u8]) -> Option<Messages> {
    let (count, seed) = (u16_at(data, 0)?, u16_at(data, 2)?);
    let strings = (0..count as usize)
        .map(|i| {
            let key = gen4_pointer_key(seed, i);
            let (offset, length) = (u32_at(data, 4 + i * 8)? ^ key, u32_at(data, 8 + i * 8)? ^ key);
            let mut key = gen4_text_key(i);
            let mut chars = Vec::new();
            for j in 0..length {
                chars.push(u16_at(data, offset + j * 2)? ^ key);
                key = key.wrapping_add(0x493D);
            }
            if chars.first() == Some(&COMPRESSED) {
                chars = decompress(&chars, 15);
            }
            Some(until_end(&chars))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Messages { strings, key: seed })
}

fn gen4_pointer_key(seed: u16, i: usize) -> usize {
    let key = (((seed as u32 * 0x2FD) & 0xFFFF) * (i as u32 + 1)) & 0xFFFF;
    (key | key << 16) as usize
}

fn gen4_text_key(i: usize) -> u16 {
    (0x91BD3u32 * (i as u32 + 1)) as u16
}

/// Writes the strings back uncompressed, each with its end marker, under the file's own key.
pub fn gen4_encrypt(messages: &Messages) -> Vec<u8> {
    let count = messages.strings.len();
    let mut data = Vec::new();
    data.extend_from_slice(&(count as u16).to_le_bytes());
    data.extend_from_slice(&messages.key.to_le_bytes());
    let mut offset = 4 + count * 8;
    let mut text = Vec::new();
    for (i, chars) in messages.strings.iter().enumerate() {
        let key = gen4_pointer_key(messages.key, i);
        let length = chars.len() + 1;
        data.extend_from_slice(&((offset ^ key) as u32).to_le_bytes());
        data.extend_from_slice(&((length ^ key) as u32).to_le_bytes());
        let mut key = gen4_text_key(i);
        for &c in chars.iter().chain([END].iter()) {
            text.extend_from_slice(&(c ^ key).to_le_bytes());
            key = key.wrapping_add(0x493D);
        }
        offset += length * 2;
    }
    data.extend_from_slice(&text);
    data
}

#[cfg(test)]
pub fn to_plain(chars: &[u16]) -> String {
    to_text(chars, VARIABLE_GEN4, gen4_table(), false)
}

pub fn gen4_strings(data: &[u8]) -> Vec<String> {
    let Some(messages) = gen4_decrypt(data) else { return Vec::new() };
    messages.strings.iter().map(|chars| to_text(chars, VARIABLE_GEN4, gen4_table(), false)).collect()
}

/// A Gen 5 message file's first section: the strings, and each string's first key and unknown
/// word for writing it back.
pub struct Gen5Messages {
    pub strings: Vec<Vec<u16>>,
    keys: Vec<u16>,
    unknowns: Vec<u16>,
}

const GEN5_SECTIONS: usize = 12;
const GEN5_ENTRY_SIZE: usize = 8;

/// A Gen 5 message file: section count, entry count, section offsets from 12; in the first
/// section (u32 size first), (u32 offset, u16 length, u16 unknown) per entry. The key comes
/// from the last character (XOR 0xFFFF) and rotates right by 3 per character, going backwards.
pub fn gen5_decrypt(data: &[u8]) -> Option<Gen5Messages> {
    let (sections, count, section) = (u16_at(data, 0)?, u16_at(data, 2)?, u32_at(data, GEN5_SECTIONS)?);
    if sections == 0 {
        return None;
    }
    let mut messages = Gen5Messages { strings: Vec::new(), keys: Vec::new(), unknowns: Vec::new() };
    for j in 0..count as usize {
        let entry = section + 4 + j * GEN5_ENTRY_SIZE;
        let (offset, length) = (u32_at(data, entry)?, u16_at(data, entry + 4)?);
        let start = section + offset;
        let mut chars = (0..length as usize).map(|k| u16_at(data, start + k * 2)).collect::<Option<Vec<u16>>>()?;
        let mut key = chars.last()? ^ END;
        for c in chars.iter_mut().rev() {
            *c ^= key;
            key = key.rotate_right(3);
        }
        if chars.first() == Some(&COMPRESSED) {
            chars = decompress(&chars, 16);
        }
        messages.strings.push(until_end(&chars));
        messages.keys.push(key.rotate_left(3));
        messages.unknowns.push(u16_at(data, entry + 6)?);
    }
    Some(messages)
}

/// The file with its first section rebuilt from `messages` (uncompressed, each string under its
/// old first key), later sections moved behind it (UPR-FVX `PPTxtHandler.saveEntry`).
pub fn gen5_encrypt(original: &[u8], messages: &Gen5Messages) -> Option<Vec<u8>> {
    let sections = u16_at(original, 0)? as usize;
    let first = u32_at(original, GEN5_SECTIONS)?;
    let old_size = u32_at(original, first)?;
    let count = messages.strings.len();
    let mut words: Vec<Vec<u16>> = Vec::new();
    let mut next_key = 0;
    for (chars, &key) in messages.strings.iter().zip(&messages.keys) {
        let mut key = key;
        words.push(chars.iter().chain([END].iter()).map(|&c| {
            let word = c ^ key;
            key = key.rotate_left(3);
            word
        }).collect());
        next_key = key;
    }
    // the section stays a multiple of 4 bytes: one more end marker on the last string
    if words.iter().map(Vec::len).sum::<usize>() % 2 == 1 {
        words.last_mut()?.push(END ^ next_key);
    }
    let header = 4 + count * GEN5_ENTRY_SIZE;
    let size = header + words.iter().map(|w| w.len() * 2).sum::<usize>();
    let mut section = Vec::with_capacity(size);
    section.extend_from_slice(&(size as u32).to_le_bytes());
    let mut offset = header;
    for (w, &unknown) in words.iter().zip(&messages.unknowns) {
        section.extend_from_slice(&(offset as u32).to_le_bytes());
        section.extend_from_slice(&(w.len() as u16).to_le_bytes());
        section.extend_from_slice(&unknown.to_le_bytes());
        offset += w.len() * 2;
    }
    section.extend(words.iter().flatten().flat_map(|w| w.to_le_bytes()));
    let mut data = original.get(..first)?.to_vec();
    data.extend_from_slice(&section);
    data.extend_from_slice(original.get(first + old_size..)?);
    data[4..8].copy_from_slice(&(size as u32).to_le_bytes());
    for n in 1..sections {
        let at = GEN5_SECTIONS + n * 4;
        let moved = u32_at(original, at)? + size - old_size;
        data[at..at + 4].copy_from_slice(&(moved as u32).to_le_bytes());
    }
    Some(data)
}

pub fn gen5_strings(data: &[u8]) -> Vec<String> {
    let Some(messages) = gen5_decrypt(data) else { return Vec::new() };
    messages.strings.iter().map(|chars| to_text(chars, VARIABLE_GEN5, gen5_table(), true)).collect()
}

/// Member `index` of the Gen 4 message NARC at `path`.
pub fn read_messages(view: NdsView, path: &str, index: usize) -> Option<Messages> {
    let range = view.narc_members(path).ok()?.get(index)?.clone();
    gen4_decrypt(&view.bytes[range])
}

/// Writes member `index` of the Gen 4 message NARC at `path` back; the NARC is rebuilt.
pub fn write_messages(nds: &mut NdsRom, path: &str, index: usize, messages: &Messages) -> Option<()> {
    write_member(nds, path, index, gen4_encrypt(messages))
}

/// Member `index` of the Gen 5 message NARC at `path`.
pub fn read_gen5_messages(view: NdsView, path: &str, index: usize) -> Option<Gen5Messages> {
    let range = view.narc_members(path).ok()?.get(index)?.clone();
    gen5_decrypt(&view.bytes[range])
}

/// Writes member `index` of the Gen 5 message NARC at `path` back; the NARC is rebuilt.
pub fn write_gen5_messages(nds: &mut NdsRom, path: &str, index: usize, messages: &Gen5Messages) -> Option<()> {
    let view = nds.view();
    let range = view.narc_members(path).ok()?.get(index)?.clone();
    let data = gen5_encrypt(&view.bytes[range], messages)?;
    write_member(nds, path, index, data)
}

fn write_member(nds: &mut NdsRom, path: &str, index: usize, data: Vec<u8>) -> Option<()> {
    let view = nds.view();
    let id = view.file_by_path(path).ok()?;
    let archive = view.file(id);
    let mut members: Vec<Vec<u8>> = narc::members(archive).ok()?.into_iter().map(|range| archive[range].to_vec()).collect();
    *members.get_mut(index)? = data;
    let rebuilt = narc::rebuild(archive, &members).ok()?;
    nds.replace_file(id, &rebuilt);
    Some(())
}

/// One character, through the generation's table (Gen 5 falls back to Unicode).
fn char_of(c: u16, gen5: bool) -> Option<char> {
    match (if gen5 { gen5_table() } else { gen4_table() }).get(&c) {
        Some(text) => {
            let mut chars = text.chars();
            chars.next().filter(|_| chars.as_str().is_empty())
        }
        None if gen5 => char::from_u32(c as u32),
        None => None,
    }
}

/// The same letter in the other case, if the game has it.
fn recase(c: u16, upper: bool, gen5: bool) -> u16 {
    static REVERSE: OnceLock<[HashMap<char, u16>; 2]> = OnceLock::new();
    let reverse = REVERSE.get_or_init(|| {
        [gen4_table(), gen5_table()].map(|table| {
            let mut codes: Vec<(&u16, &&str)> = table.iter().collect();
            codes.sort();
            let mut map = HashMap::new();
            for (&code, text) in codes {
                let mut chars = text.chars();
                if let (Some(ch), None) = (chars.next(), chars.next()) {
                    map.entry(ch).or_insert(code);
                }
            }
            map
        })
    });
    let Some(ch) = char_of(c, gen5) else { return c };
    let other: Vec<char> = if upper { ch.to_uppercase().collect() } else { ch.to_lowercase().collect() };
    let [other] = other[..] else { return c };
    match reverse[usize::from(gen5)].get(&other) {
        Some(&code) => code,
        None if gen5 => u16::try_from(other as u32).unwrap_or(c),
        None => c,
    }
}

/// Every whole-word `from`, in any case, becomes `to` in the case of the word it replaces
/// ("GRASS" from the type list finds "Grass" and puts "Fire"). Letters without case (kana) are
/// no word boundary, so a word glued to more letters ("Pflanzen-") stays.
pub fn swap_word(chars: &mut Vec<u16>, from: &[u16], to: &[u16], gen5: bool) -> bool {
    if from.is_empty() {
        return false;
    }
    let variable = if gen5 { VARIABLE_GEN5 } else { VARIABLE_GEN4 };
    let lower = |c: u16| recase(c, false, gen5);
    let is_upper = |c: u16| char_of(c, gen5).is_some_and(char::is_uppercase);
    let cased = |c: u16| char_of(c, gen5).is_some_and(|ch| ch.is_uppercase() || ch.is_lowercase());
    let mut out = Vec::with_capacity(chars.len());
    let mut changed = false;
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == variable {
            let end = (i + 3 + *chars.get(i + 2).unwrap_or(&0) as usize).min(chars.len());
            out.extend_from_slice(&chars[i..end]);
            i = end;
            continue;
        }
        let word = chars.get(i..i + from.len());
        let found = word.is_some_and(|w| w.iter().zip(from).all(|(&a, &b)| lower(a) == lower(b)))
            && (i == 0 || !cased(chars[i - 1]))
            && chars.get(i + from.len()).is_none_or(|&c| !cased(c));
        if !found {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        let word = &chars[i..i + from.len()];
        let all_upper = word.iter().all(|&c| !cased(c) || is_upper(c));
        let first_upper = is_upper(word[0]);
        let new: Vec<u16> = to
            .iter()
            .enumerate()
            .map(|(k, &c)| recase(c, all_upper || (k == 0 && first_upper), gen5))
            .collect();
        changed |= new != word;
        out.extend(new);
        i += from.len();
    }
    *chars = out;
    changed
}

#[cfg(test)]
impl Messages {
    /// A Gen 4 file's strings under any key, for tests elsewhere.
    pub fn gen4(strings: Vec<Vec<u16>>) -> Messages {
        Messages { strings, key: 0x1234 }
    }
}

/// Every occurrence of a `from` sequence becomes its `to`, in one pass, so a new name that
/// equals another old one stays. Returns whether anything changed.
pub fn replace_all(chars: &mut Vec<u16>, pairs: &[(Vec<u16>, Vec<u16>)]) -> bool {
    // the longest name first, so "Nidorina" isn't read as "Nidoran" plus more
    let mut pairs: Vec<&(Vec<u16>, Vec<u16>)> = pairs.iter().filter(|(from, _)| !from.is_empty()).collect();
    pairs.sort_by_key(|(from, _)| std::cmp::Reverse(from.len()));
    let mut out = Vec::with_capacity(chars.len());
    let mut i = 0;
    let mut changed = false;
    while i < chars.len() {
        match pairs.iter().find(|(from, _)| chars[i..].starts_with(from)) {
            Some((from, to)) => {
                out.extend_from_slice(to);
                i += from.len();
                changed |= from != to;
            }
            None => {
                out.push(chars[i]);
                i += 1;
            }
        }
    }
    *chars = out;
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Encrypts like the games do, for the round trip.
    fn gen4_file(strings: &[&[u16]], seed: u16) -> Vec<u8> {
        let mut data = vec![0u8; 4 + strings.len() * 8];
        data[0..2].copy_from_slice(&(strings.len() as u16).to_le_bytes());
        data[2..4].copy_from_slice(&seed.to_le_bytes());
        let pointer_key = (seed as u32 * 0x2FD) & 0xFFFF;
        for (i, chars) in strings.iter().enumerate() {
            let key = (pointer_key * (i as u32 + 1)) & 0xFFFF;
            let key = key | key << 16;
            let offset = data.len() as u32;
            data[4 + i * 8..8 + i * 8].copy_from_slice(&(offset ^ key).to_le_bytes());
            data[8 + i * 8..12 + i * 8].copy_from_slice(&(chars.len() as u32 ^ key).to_le_bytes());
            let mut key = (0x91BD3u32 * (i as u32 + 1)) & 0xFFFF;
            for &c in chars.iter() {
                data.extend_from_slice(&(c ^ key as u16).to_le_bytes());
                key = (key + 0x493D) & 0xFFFF;
            }
        }
        data
    }

    #[test]
    fn the_pkmn_glyphs_read_as_letters() {
        assert_eq!(to_text(&[0x01E0, 0x01E1, END], VARIABLE_GEN4, gen4_table(), false), "PKMN");
        assert_eq!(to_text(&[0x2486, 0x2487, END], VARIABLE_GEN5, gen5_table(), true), "PKMN");
    }

    #[test]
    fn gen4_strings_decrypt_with_the_table() {
        // "Ps" is 0x013A 0x0157 in the Gen 4 table; a variable in between is left out
        let ps: &[u16] = &[0x013A, VARIABLE_GEN4, 0x0100, 1, 7, 0x0157, END];
        let data = gen4_file(&[ps, &[0x0122, END]], 0x1234);
        assert_eq!(gen4_strings(&data), ["Ps", "1"]);
        assert!(gen4_strings(&data[..3]).is_empty(), "too short for a header");
    }

    #[test]
    fn gen5_strings_decrypt_backwards_from_the_last_character() {
        let plain: Vec<u16> = "Oshawott♂".encode_utf16().map(|c| if c == '♂' as u16 { 0x246D } else { c }).chain([END]).collect();
        let mut encrypted = plain.clone();
        let mut key = END ^ 0x1D2B; // any key whose last character decrypts to END
        for c in encrypted.iter_mut().rev() {
            *c ^= key;
            key = key.rotate_right(3);
        }
        let section = 16;
        let mut data = vec![0u8; section + 4 + 8];
        data[0..2].copy_from_slice(&1u16.to_le_bytes());
        data[2..4].copy_from_slice(&1u16.to_le_bytes());
        data[12..16].copy_from_slice(&(section as u32).to_le_bytes());
        data[section + 4..section + 8].copy_from_slice(&12u32.to_le_bytes());
        data[section + 8..section + 10].copy_from_slice(&(encrypted.len() as u16).to_le_bytes());
        for c in &encrypted {
            data.extend_from_slice(&c.to_le_bytes());
        }
        // the key that makes the last word decrypt to END is the last word ^ END
        assert_eq!(gen5_strings(&data), ["Oshawott♂"]);
    }

    fn gen4_chars(text: &str) -> Vec<u16> {
        text.chars().map(gen4_code).collect()
    }

    fn gen4_code(ch: char) -> u16 {
        *gen4_table().iter().filter(|(_, t)| t.chars().eq([ch])).map(|(c, _)| c).min().unwrap()
    }

    #[test]
    fn type_words_swap_in_the_case_they_stand_in() {
        let mut text = gen4_chars("CHIKORITA, the Grass-type, likes GRASS; grassy");
        assert!(swap_word(&mut text, &gen4_chars("GRASS"), &gen4_chars("FIRE"), false));
        assert_eq!(to_text(&text, VARIABLE_GEN4, gen4_table(), false), "CHIKORITA, the Fire-type, likes FIRE; grassy");
        let mut glued = gen4_chars("Pflanzen-Pokémon");
        assert!(!swap_word(&mut glued, &gen4_chars("PFLANZE"), &gen4_chars("FEUER"), false), "not a whole word");
        let mut gen5: Vec<u16> = "The Water-type Pokémon".encode_utf16().collect();
        assert!(swap_word(&mut gen5, &"WATER".encode_utf16().collect::<Vec<_>>(), &"PSYCHIC".encode_utf16().collect::<Vec<_>>(), true));
        assert_eq!(String::from_utf16(&gen5).unwrap(), "The Psychic-type Pokémon");
    }

    #[test]
    fn gen5_files_round_trip_and_later_sections_move() {
        let strings = vec![vec![0x41u16, 0x42], vec![0x43]];
        let messages = Gen5Messages { strings: strings.clone(), keys: vec![0x1234, 0x0F0F], unknowns: vec![0, 7] };
        // a file with a second section of four bytes behind the first
        let mut original = vec![0u8; 20];
        original[0..2].copy_from_slice(&2u16.to_le_bytes());
        original[2..4].copy_from_slice(&2u16.to_le_bytes());
        original[12..16].copy_from_slice(&20u32.to_le_bytes());
        original.extend_from_slice(&4u32.to_le_bytes()); // an empty first section
        let second = original.len() as u32;
        original[16..20].copy_from_slice(&second.to_le_bytes());
        original.extend_from_slice(&[9, 9, 9, 9]);
        let data = gen5_encrypt(&original, &messages).unwrap();
        let back = gen5_decrypt(&data).unwrap();
        assert_eq!((back.strings, back.keys, back.unknowns), (strings, vec![0x1234, 0x0F0F], vec![0, 7]));
        let size = read_u32(&data, 20) as usize;
        assert_eq!(size % 4, 0);
        assert_eq!(read_u32(&data, 16) as usize, 20 + size);
        assert_eq!(&data[20 + size..], &[9, 9, 9, 9]);
    }

    #[test]
    fn gen4_files_round_trip_through_encryption() {
        let data = gen4_file(&[&[0x013A, 0x0157, END], &[0x0122, END]], 0x1234);
        let mut messages = gen4_decrypt(&data).unwrap();
        assert_eq!(gen4_encrypt(&messages), data, "unchanged strings give the same file");
        messages.strings[0].extend([0x0122, 0x0122]);
        assert_eq!(gen4_strings(&gen4_encrypt(&messages)), ["Ps11", "1"]);
    }

    #[test]
    fn names_are_swapped_in_one_pass() {
        let mut chars = vec![1, 2, 9, 3, 4, 9, 1, 2];
        let pairs = [(vec![1, 2], vec![3, 4]), (vec![3, 4], vec![5])];
        assert!(replace_all(&mut chars, &pairs));
        assert_eq!(chars, [3, 4, 9, 5, 9, 3, 4], "the new name 3 4 isn't replaced again");
        assert!(!replace_all(&mut vec![7, 8], &pairs));
    }

    #[test]
    fn compressed_text_unpacks_nine_bit_characters() {
        // 9-bit values 0x13A, 0x157, then the end marker, packed into 15-bit words
        let values = [0x13Au32, 0x157, 0x1FF];
        let mut bits = 0u64;
        for (i, v) in values.iter().enumerate() {
            bits |= (*v as u64) << (i * 9);
        }
        let words = [COMPRESSED, (bits & 0x7FFF) as u16, (bits >> 15 & 0x7FFF) as u16];
        assert_eq!(decompress(&words, 15), [0x13A, 0x157]);
    }
}
