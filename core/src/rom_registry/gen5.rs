//! Gen 5 ROMs (Black, White, Black 2, White 2), from `gen5_offsets.ini`.
//! Like Gen 4, identified by the DS header's game code and version byte.

use std::sync::OnceLock;

use crate::ini::{parse_field, parse_file_offsets, parse_number, resolve_copy_from, split_section};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gen5Kind {
    BlackWhite,
    Black2White2,
}

/// One scripted encounter: the species sits as a `u16` at every `(script file, offset)`.
pub struct Gen5Static {
    pub species: Vec<(u16, usize)>,
    pub forme: Vec<(u16, usize)>,
}

pub struct Gen5RomInfo {
    pub name: String,
    pub game_code: String,
    pub version: u8,
    pub kind: Gen5Kind,
    files: Vec<(String, String)>,
    /// Per starter, every place in the `Scripts` NARC that names it.
    pub starters: [Vec<(u16, usize)>; 3],
    pub starter_cry_overlay: Option<u32>,
    pub starter_cry_prefix: Vec<u8>,
    pub statics: Vec<Gen5Static>,
    /// Which half of each Hidden Hollow entry belongs to this version (B2W2).
    pub hidden_hollow_index: Option<usize>,
}

impl Gen5RomInfo {
    pub fn file(&self, key: &str) -> Option<&str> {
        self.files.iter().find(|(k, _)| k == key).map(|(_, path)| path.as_str())
    }
}

const RAW_INI: &str = include_str!("../../../romentries/gen5_offsets.ini");

/// "Black 2 (J Rev 1)" → "Pokemon - Black Version 2 (Japan) (Rev 1)", like the other names.
fn friendly_name(section: &str) -> String {
    let (game, rest) = section.split_once(" (").unwrap_or((section, ")"));
    let inner = rest.trim_end_matches(')');
    let (region, revision) = inner.split_once(' ').map_or((inner, None), |(r, rev)| (r, Some(rev)));
    let region = match region {
        "U" => "USA",
        "J" => "Japan",
        "G" => "Germany",
        "F" => "France",
        "S" => "Spain",
        "I" => "Italy",
        "K" => "Korea",
        other => other,
    };
    let game = match game.split_once(' ') {
        Some((color, number)) => format!("{color} Version {number}"),
        None => format!("{game} Version"),
    };
    match revision {
        Some(revision) => format!("Pokemon - {game} ({region}) ({revision})"),
        None => format!("Pokemon - {game} ({region})"),
    }
}

fn hex_bytes(hex: &str) -> Vec<u8> {
    (0..hex.len() / 2).filter_map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()).collect()
}

fn parse_rom_info(section: &str, content: &str) -> Option<Gen5RomInfo> {
    let kind = match parse_field(content, "Type")? {
        "BW1" => Gen5Kind::BlackWhite,
        "BW2" => Gen5Kind::Black2White2,
        _ => return None,
    };
    let files = content
        .lines()
        .filter_map(|line| {
            let (key, value) = line.strip_prefix("File<")?.split_once(">=<")?;
            Some((key.to_string(), value.split_once(',')?.0.trim().to_string()))
        })
        .collect();
    let starter = |n: u8| parse_file_offsets(&format!("X={}", parse_field(content, &format!("StarterOffsets{n}")).unwrap_or("[]")), "X");
    let statics = content
        .lines()
        .filter(|line| line.starts_with("StaticPokemon{}=") || line.starts_with("StaticPokemonFakeBall{}="))
        .map(|line| Gen5Static { species: parse_file_offsets(line, "Species"), forme: parse_file_offsets(line, "Forme") })
        .filter(|s| !s.species.is_empty())
        .collect();
    Some(Gen5RomInfo {
        name: friendly_name(section),
        game_code: parse_field(content, "Game")?.to_string(),
        version: parse_field(content, "Version")?.parse().ok()?,
        kind,
        files,
        starters: [starter(1), starter(2), starter(3)],
        starter_cry_overlay: parse_field(content, "StarterCryOvlNumber").and_then(|n| n.parse().ok()),
        starter_cry_prefix: parse_field(content, "StarterCryTablePrefix").map(hex_bytes).unwrap_or_default(),
        statics,
        hidden_hollow_index: parse_field(content, "HiddenHollowIndex").and_then(parse_number).map(|n| n as usize),
    })
}

fn known_roms() -> &'static Vec<Gen5RomInfo> {
    static ROMS: OnceLock<Vec<Gen5RomInfo>> = OnceLock::new();
    ROMS.get_or_init(|| {
        let sections = split_section(RAW_INI, |_| true);
        sections
            .iter()
            .filter_map(|(name, content)| parse_rom_info(name, &resolve_copy_from(&sections, content)))
            .collect()
    })
}

pub fn lookup_rom(game_code: &str, version: u8) -> Option<&'static Gen5RomInfo> {
    known_roms().iter().find(|info| info.game_code == game_code && info.version == version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_official_gen5_release_is_known_once_with_what_the_randomizers_need() {
        let roms = known_roms();
        assert_eq!(roms.len(), 28);
        for (i, a) in roms.iter().enumerate() {
            for b in &roms[i + 1..] {
                assert!((a.game_code.as_str(), a.version) != (b.game_code.as_str(), b.version), "{} and {} collide", a.name, b.name);
            }
            for file in ["WildPokemon", "TrainerData", "TrainerPokemon", "Scripts", "PokemonStats"] {
                assert!(a.file(file).is_some(), "{}: no {}", a.name, file);
            }
            assert!(a.starters.iter().all(|s| !s.is_empty()), "{}: starters", a.name);
            assert!(!a.statics.is_empty(), "{}: statics", a.name);
        }
    }

    #[test]
    fn black_usa_reads_decimal_and_hex_starter_offsets() {
        let black = lookup_rom("IRBO", 0).expect("Black (U)");
        assert_eq!(black.name, "Pokemon - Black Version (USA)");
        assert_eq!(black.starters[0][..3], [(782, 639), (782, 644), (782, 0x361)]);
        assert_eq!(black.starter_cry_overlay, Some(223));
        assert_eq!(black.starter_cry_prefix, [0x08, 0x0A, 0x07, 0x00, 0x08, 0x00, 0x00]);
        let black2 = lookup_rom("IREO", 0).expect("Black 2 (U)");
        assert_eq!(black2.name, "Pokemon - Black Version 2 (USA)");
        assert_eq!(black2.kind, Gen5Kind::Black2White2);
        assert_eq!(black2.file("WildPokemon"), Some("a/1/2/7"), "its own files, not Black's via CopyFrom");
    }
}
