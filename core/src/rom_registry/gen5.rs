//! Gen 5 ROMs (Black, White, Black 2, White 2), from `gen5_offsets.ini`.
//! Like Gen 4, identified by the DS header's game code and version byte.

use std::sync::OnceLock;

use super::{DsStatic, ds_files, ds_statics, friendly_name};
use super::{DS_LISTS, DsRoamer, DsText, ds_roamers, ds_text, hex_bytes, ini_number};
use crate::ini::{parse_field, parse_file_offsets, parse_number, resolve_copy_from, split_section};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gen5Kind {
    BlackWhite,
    Black2White2,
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
    pub statics: Vec<DsStatic>,
    /// Which half of each Hidden Hollow entry belongs to this version (B2W2).
    pub hidden_hollow_index: Option<usize>,
    /// Thundurus and Tornadus (Black/White): species in overlay `roamer_overlay`.
    pub roamers: Vec<DsRoamer>,
    pub roamer_overlay: Option<u32>,
    /// `GetRoamerFlagOffsetStartOffset`: the overlay function UPR-FVX patches.
    pub roamer_flag_function: Option<usize>,
    pub text: Option<DsText>,
    /// `TextStory` member of the starter scene ("The Grass-type Pokémon").
    pub starter_scene_text: Option<usize>,
}

impl Gen5RomInfo {
    pub fn file(&self, key: &str) -> Result<&str, String> {
        let path = self.files.iter().find(|(k, _)| k == key).map(|(_, path)| path.as_str());
        path.ok_or_else(|| format!("The ini has no {} file for {}.", key, self.name))
    }
}

const RAW_INI: &str = include_str!("../../../romentries/gen5_offsets.ini");

fn parse_rom_info(section: &str, content: &str) -> Option<Gen5RomInfo> {
    let kind = match parse_field(content, "Type")? {
        "BW1" => Gen5Kind::BlackWhite,
        "BW2" => Gen5Kind::Black2White2,
        _ => return None,
    };
    let starter = |n: u8| parse_file_offsets(&format!("X={}", parse_field(content, &format!("StarterOffsets{n}")).unwrap_or("[]")), "X");
    Some(Gen5RomInfo {
        name: friendly_name(section, "USA"),
        game_code: parse_field(content, "Game")?.to_string(),
        version: parse_field(content, "Version")?.parse().ok()?,
        kind,
        files: ds_files(content),
        starters: [starter(1), starter(2), starter(3)],
        starter_cry_overlay: parse_field(content, "StarterCryOvlNumber").and_then(|n| n.parse().ok()),
        starter_cry_prefix: parse_field(content, "StarterCryTablePrefix").map(hex_bytes).unwrap_or_default(),
        statics: ds_statics(content, &["StaticPokemon{}=", "StaticPokemonFakeBall{}="]),
        hidden_hollow_index: parse_field(content, "HiddenHollowIndex").and_then(parse_number).map(|n| n as usize),
        roamers: ds_roamers(content),
        roamer_overlay: ini_number(content, "RoamerOvlNumber").map(|n| n as u32),
        roamer_flag_function: ini_number(content, "GetRoamerFlagOffsetStartOffset"),
        text: ds_text(content),
        starter_scene_text: ini_number(content, "StarterLocationTextOffset"),
    })
}

fn known_roms() -> &'static Vec<Gen5RomInfo> {
    static ROMS: OnceLock<Vec<Gen5RomInfo>> = OnceLock::new();
    ROMS.get_or_init(|| {
        let sections = split_section(RAW_INI, |_| true);
        sections
            .iter()
            .filter_map(|(name, content)| parse_rom_info(name, &resolve_copy_from(&sections, content, DS_LISTS)))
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
                assert!(a.file(file).is_ok(), "{}: no {}", a.name, file);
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
        assert_eq!(black2.file("WildPokemon"), Ok("a/1/2/7"), "its own files, not Black's via CopyFrom");
    }
}
