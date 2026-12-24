//! DS game text: the message files Gen 4 and Gen 5 keep in a NARC (one member per list of
//! strings). Both encrypt their strings; ported from UPR-FVX `PokeTextData` (Gen 4) and
//! `PPTxtHandler` (Gen 5), with their character tables (`romentries/texttables`).

use std::collections::HashMap;
use std::sync::OnceLock;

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

/// A Gen 4 message file: u16 count and key, then (offset, length) pairs XORed with a key per
/// string; each string's characters are XORed with a key that steps by 0x493D.
pub fn gen4_strings(data: &[u8]) -> Vec<String> {
    let (Some(count), Some(seed)) = (u16_at(data, 0), u16_at(data, 2)) else { return Vec::new() };
    let pointer_key = (seed as u32 * 0x2FD) & 0xFFFF;
    (0..count as usize)
        .map(|i| {
            let key = (pointer_key * (i as u32 + 1)) & 0xFFFF;
            let key = (key | key << 16) as usize;
            let (Some(offset), Some(length)) = (u32_at(data, 4 + i * 8), u32_at(data, 8 + i * 8)) else { return String::new() };
            let (offset, length) = (offset ^ key, length ^ key);
            let mut key = (0x91BD3u32 * (i as u32 + 1)) & 0xFFFF;
            let mut chars = Vec::new();
            for j in 0..length.min(data.len() / 2) {
                let Some(c) = u16_at(data, offset + j * 2) else { break };
                chars.push(c ^ key as u16);
                key = (key + 0x493D) & 0xFFFF;
            }
            if chars.first() == Some(&COMPRESSED) {
                chars = decompress(&chars, 15);
            }
            to_text(&chars, VARIABLE_GEN4, gen4_table(), false)
        })
        .collect()
}

/// A Gen 5 message file: section count, entry count, section offsets from 12; in the first
/// section, (u32 offset, u16 length, u16 unknown) per entry. The key comes from the last
/// character (XOR 0xFFFF) and rotates right by 3 per character, going backwards.
pub fn gen5_strings(data: &[u8]) -> Vec<String> {
    let (Some(sections), Some(count), Some(section)) = (u16_at(data, 0), u16_at(data, 2), u32_at(data, 12)) else {
        return Vec::new();
    };
    if sections == 0 {
        return Vec::new();
    }
    (0..count as usize)
        .map(|j| {
            let entry = section + 4 + j * 8;
            let (Some(offset), Some(length)) = (u32_at(data, entry), u16_at(data, entry + 4)) else { return String::new() };
            let start = section + offset;
            let Some(mut chars) = (0..length as usize).map(|k| u16_at(data, start + k * 2)).collect::<Option<Vec<u16>>>() else {
                return String::new();
            };
            let Some(&last) = chars.last() else { return String::new() };
            let mut key = last ^ 0xFFFF;
            for c in chars.iter_mut().rev() {
                *c ^= key;
                key = key.rotate_right(3);
            }
            if chars.first() == Some(&COMPRESSED) {
                chars = decompress(&chars, 16);
            }
            to_text(&chars, VARIABLE_GEN5, gen5_table(), true)
        })
        .collect()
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
