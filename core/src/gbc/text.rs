//! Game Boy text: UPR-FVX's character tables (`romentries/texttables`). Every game starts from the
//! Japanese table; Western sections name an `ExtraTableFile` that overrides part of it.

use crate::gbc::TEXT_END;

const BASE: &str = include_str!("../../../romentries/texttables/gameboy_jpn.tbl");
/// Text control codes for the player's and rival's names; no table lists them.
const NAMES: [(u8, &str); 2] = [(0x52, "PLAYER"), (0x53, "RIVAL")];
/// Gen 2 landmark names break their line here (UPR shows it as a space).
const SOFT_BREAK: u8 = 0x1F;

fn extra_table(name: &str) -> Option<&'static str> {
    Some(match name {
        "rby_english" => include_str!("../../../romentries/texttables/rby_english.tbl"),
        "rby_freger" => include_str!("../../../romentries/texttables/rby_freger.tbl"),
        "rby_espita" => include_str!("../../../romentries/texttables/rby_espita.tbl"),
        "gsc_english" => include_str!("../../../romentries/texttables/gsc_english.tbl"),
        "gsc_freger" => include_str!("../../../romentries/texttables/gsc_freger.tbl"),
        "gsc_espita" => include_str!("../../../romentries/texttables/gsc_espita.tbl"),
        "green_translation" => include_str!("../../../romentries/texttables/green_translation.tbl"),
        _ => return None,
    })
}

pub struct Charset([Option<&'static str>; 256]);

impl Charset {
    pub fn new(extra: Option<&str>) -> Charset {
        let mut chars = [None; 256];
        for (code, text) in NAMES {
            chars[code as usize] = Some(text);
        }
        chars[SOFT_BREAK as usize] = Some(" ");
        for table in [Some(BASE), extra.and_then(extra_table)].into_iter().flatten() {
            // "XX=text" per line; the text may be a single space, so only the line end is cut
            for line in table.lines().filter(|line| !line.trim().is_empty()) {
                if let Some((code, text)) = line.split_once('=')
                    && let Ok(code) = u8::from_str_radix(code, 16)
                {
                    chars[code as usize] = Some(text);
                }
            }
        }
        Charset(chars)
    }

    /// The text at `offset` up to its terminator, at most `max_len` bytes; codes no table knows are left out.
    pub fn decode(&self, rom: &[u8], offset: usize, max_len: usize) -> String {
        let bytes = rom.get(offset..).unwrap_or_default();
        bytes.iter().take(max_len).take_while(|&&c| c != TEXT_END).filter_map(|&c| self.0[c as usize]).collect::<String>().trim().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn western_tables_override_the_japanese_one() {
        let pikachu = [0x8F, 0xA8, 0xAA, 0xA0, 0xA2, 0xA7, 0xB4, TEXT_END, 0x80];
        assert_eq!(Charset::new(Some("rby_english")).decode(&pikachu, 0, 10), "Pikachu");
        assert_eq!(Charset::new(None).decode(&pikachu, 0, 3), "タロヲ", "only the first three bytes");
        let route = [0x91, 0x8E, 0x94, 0x93, 0x84, 0x7F, 0xF7, SOFT_BREAK, 0x52, TEXT_END];
        assert_eq!(Charset::new(Some("gsc_english")).decode(&route, 0, 20), "ROUTE 1 PLAYER");
        assert_eq!(Charset::new(Some("gsc_english")).decode(&route, 100, 20), "", "past the end");
    }
}
