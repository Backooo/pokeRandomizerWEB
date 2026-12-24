//! Gen 4 ROMs (Diamond, Pearl, Platinum, HeartGold, SoulSilver), from `gen4_offsets.ini`.
//! A DS ROM is identified by its header's game code and version byte, not by a CRC.

use std::sync::OnceLock;

use crate::ini::{parse_field, parse_file_offsets, resolve_copy_from, split_section};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gen4Kind {
    DiamondPearl,
    Platinum,
    HeartGoldSoulSilver,
}

/// One scripted encounter: the species sits as a `u16` at every `(script file, offset)`.
pub struct Gen4Static {
    #[allow(dead_code)] // for a Gen 4 spoiler log
    pub name: String,
    pub species: Vec<(u16, usize)>,
    pub forme: Vec<(u16, usize)>,
}

pub struct Gen4RomInfo {
    pub name: String,
    pub game_code: String,
    pub version: u8,
    pub kind: Gen4Kind,
    /// `File<Name>=<path, crc>` entries: name and path in the ROM's file system.
    files: Vec<(String, String)>,
    pub starter_overlay: u32,
    /// Diamond/Pearl/Platinum only; HeartGold/SoulSilver keep their starters in the ARM9.
    pub starter_offset: Option<usize>,
    pub statics: Vec<Gen4Static>,
    /// Members of the `ExtraEncounters` NARC that are honey trees (Diamond/Pearl/Platinum).
    pub honey_trees: Vec<usize>,
}

impl Gen4RomInfo {
    pub fn file(&self, key: &str) -> Option<&str> {
        self.files.iter().find(|(k, _)| k == key).map(|(_, path)| path.as_str())
    }
}

const RAW_INI: &str = include_str!("../../../romentries/gen4_offsets.ini");

/// "Platinum (U Rev 1)" → "Pokemon - Platinum Version (USA) (Rev 1)", like the Gen 3 names.
fn friendly_name(section: &str) -> String {
    let (game, rest) = section.split_once(" (").unwrap_or((section, ")"));
    let inner = rest.trim_end_matches(')');
    let (region, revision) = inner.split_once(' ').map_or((inner, None), |(r, rev)| (r, Some(rev)));
    let region = match region {
        "U" => "USA",
        "E" => "Europe",
        "J" => "Japan",
        "G" => "Germany",
        "F" => "France",
        "S" => "Spain",
        "I" => "Italy",
        "K" => "Korea",
        other => other,
    };
    match revision {
        Some(revision) => format!("Pokemon - {game} Version ({region}) ({revision})"),
        None => format!("Pokemon - {game} Version ({region})"),
    }
}

fn parse_rom_info(section: &str, content: &str) -> Option<Gen4RomInfo> {
    let kind = match parse_field(content, "Type")? {
        "DP" => Gen4Kind::DiamondPearl,
        "Plat" => Gen4Kind::Platinum,
        "HGSS" => Gen4Kind::HeartGoldSoulSilver,
        _ => return None,
    };
    let files = content
        .lines()
        .filter_map(|line| {
            let (key, value) = line.strip_prefix("File<")?.split_once(">=<")?;
            Some((key.to_string(), value.split_once(',')?.0.trim().to_string()))
        })
        .collect();
    let statics = content
        .lines()
        .filter(|line| line.starts_with("StaticPokemon{}=") || line.starts_with("StaticPokemonGameCorner{}="))
        .map(|line| Gen4Static {
            name: line.split_once("//").map_or("", |(_, name)| name).trim().to_string(),
            species: parse_file_offsets(line, "Species"),
            forme: parse_file_offsets(line, "Forme"),
        })
        .filter(|s| !s.species.is_empty())
        .collect();
    let honey_trees = parse_field(content, "HoneyTreeOffsets")
        .map(|list| list.trim_matches(['[', ']']).split(',').filter_map(|n| n.trim().parse().ok()).collect())
        .unwrap_or_default();
    Some(Gen4RomInfo {
        name: friendly_name(section),
        game_code: parse_field(content, "Game")?.to_string(),
        version: parse_field(content, "Version")?.parse().ok()?,
        kind,
        files,
        starter_overlay: parse_field(content, "StarterPokemonOvlNumber")?.parse().ok()?,
        starter_offset: parse_field(content, "StarterPokemonOffset").map(|o| crate::ini::parse_hex_u32(o) as usize),
        statics,
        honey_trees,
    })
}

fn known_roms() -> &'static Vec<Gen4RomInfo> {
    static ROMS: OnceLock<Vec<Gen4RomInfo>> = OnceLock::new();
    ROMS.get_or_init(|| {
        let sections = split_section(RAW_INI, |_| true);
        sections
            .iter()
            .filter_map(|(name, content)| parse_rom_info(name, &resolve_copy_from(&sections, content)))
            .collect()
    })
}

pub fn lookup_rom(game_code: &str, version: u8) -> Option<&'static Gen4RomInfo> {
    known_roms().iter().find(|info| info.game_code == game_code && info.version == version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_official_gen4_release_is_known_once() {
        let roms = known_roms();
        assert_eq!(roms.len(), 42);
        for (i, a) in roms.iter().enumerate() {
            for b in &roms[i + 1..] {
                assert!((a.game_code.as_str(), a.version) != (b.game_code.as_str(), b.version), "{} and {} collide", a.name, b.name);
            }
        }
    }

    #[test]
    fn every_rom_has_the_files_and_starters_the_randomizers_need() {
        for info in known_roms() {
            for file in ["WildPokemon", "TrainerData", "TrainerPokemon", "Scripts", "PokemonStats"] {
                assert!(info.file(file).is_some(), "{}: no {}", info.name, file);
            }
            let is_hgss = info.kind == Gen4Kind::HeartGoldSoulSilver;
            assert_eq!(info.starter_offset.is_none(), is_hgss, "{}: starter offset", info.name);
            if is_hgss {
                assert!(info.file("HeadbuttPokemon").is_some() && info.file("BCCWilds").is_some(), "{}", info.name);
            }
            assert!(!info.statics.is_empty(), "{}: no static encounters", info.name);
        }
    }

    #[test]
    fn diamond_usa_matches_its_ini_section() {
        let diamond = lookup_rom("ADAE", 5).expect("Diamond (U)");
        assert_eq!(diamond.name, "Pokemon - Diamond Version (USA)");
        assert_eq!(diamond.kind, Gen4Kind::DiamondPearl);
        assert_eq!(diamond.file("WildPokemon"), Some("fielddata/encountdata/d_enc_data.narc"));
        assert_eq!((diamond.starter_overlay, diamond.starter_offset), (64, Some(0x1B88)));
        let starly = &diamond.statics[0];
        assert_eq!((starly.name.as_str(), starly.species.as_slice()), ("Starly", &[(342u16, 0x261usize), (342, 0x2BE)][..]));
        assert_eq!(lookup_rom("CPUE", 1).unwrap().name, "Pokemon - Platinum Version (USA) (Rev 1)");
    }
}
