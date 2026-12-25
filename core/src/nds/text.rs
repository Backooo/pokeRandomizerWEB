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

pub fn gen4_strings(data: &[u8]) -> Vec<String> {
    let Some(messages) = gen4_decrypt(data) else { return Vec::new() };
    messages.strings.iter().map(|chars| to_text(chars, VARIABLE_GEN4, gen4_table(), false)).collect()
}

/// A Gen 5 message file: section count, entry count, section offsets from 12; in the first
/// section, (u32 offset, u16 length, u16 unknown) per entry. The key comes from the last
/// character (XOR 0xFFFF) and rotates right by 3 per character, going backwards.
fn gen5_decrypt(data: &[u8]) -> Option<Vec<Vec<u16>>> {
    let (sections, count, section) = (u16_at(data, 0)?, u16_at(data, 2)?, u32_at(data, 12)?);
    if sections == 0 {
        return None;
    }
    let mut strings = Vec::new();
    for j in 0..count as usize {
        let entry = section + 4 + j * 8;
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
        strings.push(until_end(&chars));
    }
    Some(strings)
}

pub fn gen5_strings(data: &[u8]) -> Vec<String> {
    let Some(strings) = gen5_decrypt(data) else { return Vec::new() };
    strings.iter().map(|chars| to_text(chars, VARIABLE_GEN5, gen5_table(), true)).collect()
}

/// Member `index` of the Gen 4 message NARC at `path`.
pub fn read_messages(view: NdsView, path: &str, index: usize) -> Option<Messages> {
    let range = view.narc_members(path).ok()?.get(index)?.clone();
    gen4_decrypt(&view.bytes[range])
}

/// Writes member `index` of the Gen 4 message NARC at `path` back; the NARC is rebuilt.
pub fn write_messages(nds: &mut NdsRom, path: &str, index: usize, messages: &Messages) -> Option<()> {
    let view = nds.view();
    let id = view.file_by_path(path).ok()?;
    let archive = view.file(id);
    let mut members: Vec<Vec<u8>> = narc::members(archive).ok()?.into_iter().map(|range| archive[range].to_vec()).collect();
    *members.get_mut(index)? = gen4_encrypt(messages);
    let rebuilt = narc::rebuild(archive, &members).ok()?;
    nds.replace_file(id, &rebuilt);
    Some(())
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
