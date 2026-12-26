//! Gen 4 ROMs (Diamond, Pearl, Platinum, HeartGold, SoulSilver), from `gen4_offsets.ini`.
//! A DS ROM is identified by its header's game code and version byte, not by a CRC.

use std::sync::OnceLock;

use super::{DsStatic, ds_files, ds_statics, friendly_name};
use super::{DS_LISTS, DsRoamer, DsText, ds_roamers, ds_text, hex_bytes, ini_number};
use crate::ini::{parse_field, resolve_copy_from, split_section};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gen4Kind {
    DiamondPearl,
    Platinum,
    HeartGoldSoulSilver,
}

/// Where each kind of list starts in the Pokédex area NARC (`PokedexAreaData...Index`). DPPt
/// keep their special lists twice, before and after the National Dex; HGSS once.
#[derive(Debug, Clone)]
pub struct DexAreaIndices {
    pub dungeon: usize,
    pub overworld: usize,
    pub dungeon_special: Vec<usize>,
    pub overworld_special: Vec<usize>,
}

pub struct Gen4RomInfo {
    pub name: String,
    pub game_code: String,
    pub version: u8,
    pub kind: Gen4Kind,
    /// `File<Name>=<path, crc>` entries: name and path in the ROM's file system.
    files: Vec<(String, String)>,
    pub starter_overlay: u32,
    /// `FieldOvlNumber` (Platinum and HGSS): the overlay with the battle intro jump table.
    pub field_overlay: Option<u32>,
    /// Diamond/Pearl/Platinum only; HeartGold/SoulSilver keep their starters in the ARM9.
    pub starter_offset: Option<usize>,
    pub statics: Vec<DsStatic>,
    /// DPPt: the bytes before the selection screen's graphics code and its inner function.
    pub starter_graphics_prefix: Vec<u8>,
    pub starter_graphics_prefix_inner: Vec<u8>,
    /// Members of the `ExtraEncounters` NARC that are honey trees (Diamond/Pearl/Platinum).
    pub honey_trees: Vec<usize>,
    pub roamers: Vec<DsRoamer>,
    /// Diamond/Pearl: `RoamingPokemonFunctionStartOffset` in the ARM9.
    pub roamer_function: Option<usize>,
    /// Platinum/HGSS: UPR-FVX's `NewRoamerSubroutineTweak`, which lives in the extended ARM9.
    pub roamer_patch: Option<&'static [u8]>,
    /// UPR-FVX grows the ARM9's ITCM part by `Arm9PatchExtensionSize + Arm9RepointExtensionSize`
    /// after the bytes `TCMCopyingPrefix`; the patch expects exactly that layout.
    pub arm9_extension: usize,
    pub tcm_prefix: Vec<u8>,
    pub text: Option<DsText>,
    /// `MapTableARM9Offset`: 24 bytes per map; the map name index is `map_name_index_size` bytes.
    pub map_table: Option<usize>,
    pub map_name_index_size: usize,
    pub dex_areas: Option<DexAreaIndices>,
}

impl Gen4RomInfo {
    pub fn file(&self, key: &str) -> Result<&str, String> {
        let path = self.files.iter().find(|(k, _)| k == key).map(|(_, path)| path.as_str());
        path.ok_or_else(|| format!("The ini has no {} file for {}.", key, self.name))
    }
}

const RAW_INI: &str = include_str!("../../../romentries/gen4_offsets.ini");

fn parse_rom_info(section: &str, content: &str) -> Option<Gen4RomInfo> {
    let kind = match parse_field(content, "Type")? {
        "DP" => Gen4Kind::DiamondPearl,
        "Plat" => Gen4Kind::Platinum,
        "HGSS" => Gen4Kind::HeartGoldSoulSilver,
        _ => return None,
    };
    let honey_trees = parse_field(content, "HoneyTreeOffsets")
        .map(|list| list.trim_matches(['[', ']']).split(',').filter_map(|n| n.trim().parse().ok()).collect())
        .unwrap_or_default();
    Some(Gen4RomInfo {
        name: friendly_name(section, "USA"),
        game_code: parse_field(content, "Game")?.to_string(),
        version: parse_field(content, "Version")?.parse().ok()?,
        kind,
        files: ds_files(content),
        starter_overlay: parse_field(content, "StarterPokemonOvlNumber")?.parse().ok()?,
        field_overlay: parse_field(content, "FieldOvlNumber").and_then(|n| n.parse().ok()),
        starter_offset: parse_field(content, "StarterPokemonOffset").map(|o| crate::ini::parse_hex_u32(o) as usize),
        statics: ds_statics(content, &["StaticPokemon{}=", "StaticPokemonGameCorner{}="]),
        honey_trees,
        starter_graphics_prefix: parse_field(content, "StarterPokemonGraphicsPrefix").map(hex_bytes).unwrap_or_default(),
        starter_graphics_prefix_inner: parse_field(content, "StarterPokemonGraphicsPrefixInner").map(hex_bytes).unwrap_or_default(),
        roamers: ds_roamers(content),
        roamer_function: ini_number(content, "RoamingPokemonFunctionStartOffset"),
        roamer_patch: match parse_field(content, "NewRoamerSubroutineTweak") {
            Some("hardcoded_statics/roamers/plat_roamers") => Some(include_bytes!("../../patches/roamers/plat_roamers.ips")),
            Some("hardcoded_statics/roamers/hgss_roamers") => Some(include_bytes!("../../patches/roamers/hgss_roamers.ips")),
            _ => None,
        },
        arm9_extension: ini_number(content, "Arm9PatchExtensionSize").unwrap_or(0) + ini_number(content, "Arm9RepointExtensionSize").unwrap_or(0),
        tcm_prefix: parse_field(content, "TCMCopyingPrefix").map(hex_bytes).unwrap_or_default(),
        text: ds_text(content),
        map_table: ini_number(content, "MapTableARM9Offset"),
        map_name_index_size: ini_number(content, "MapTableNameIndexSize").unwrap_or(1),
        dex_areas: dex_areas(content),
    })
}

fn dex_areas(content: &str) -> Option<DexAreaIndices> {
    let index = |key: &str| ini_number(content, &format!("PokedexAreaData{key}Index"));
    let both = |kind: &str| match index(&format!("{kind}Special")) {
        Some(one) => Some(vec![one]),
        None => Some(vec![index(&format!("{kind}SpecialPreNational"))?, index(&format!("{kind}SpecialPostNational"))?]),
    };
    Some(DexAreaIndices { dungeon: index("Dungeon")?, overworld: index("Overworld")?, dungeon_special: both("Dungeon")?, overworld_special: both("Overworld")? })
}

fn known_roms() -> &'static Vec<Gen4RomInfo> {
    static ROMS: OnceLock<Vec<Gen4RomInfo>> = OnceLock::new();
    ROMS.get_or_init(|| {
        let sections = split_section(RAW_INI, |_| true);
        sections
            .iter()
            .filter_map(|(name, content)| parse_rom_info(name, &resolve_copy_from(&sections, content, DS_LISTS)))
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
                assert!(info.file(file).is_ok(), "{}: no {}", info.name, file);
            }
            let is_hgss = info.kind == Gen4Kind::HeartGoldSoulSilver;
            assert_eq!(info.starter_offset.is_none(), is_hgss, "{}: starter offset", info.name);
            if is_hgss {
                assert!(info.file("HeadbuttPokemon").is_ok() && info.file("BCCWilds").is_ok(), "{}", info.name);
            }
            assert!(!info.statics.is_empty(), "{}: no static encounters", info.name);
        }
    }

    #[test]
    fn diamond_usa_matches_its_ini_section() {
        let diamond = lookup_rom("ADAE", 5).expect("Diamond (U)");
        assert_eq!(diamond.name, "Pokemon - Diamond Version (USA)");
        assert_eq!(diamond.kind, Gen4Kind::DiamondPearl);
        assert_eq!(diamond.file("WildPokemon"), Ok("fielddata/encountdata/d_enc_data.narc"));
        assert_eq!((diamond.starter_overlay, diamond.starter_offset), (64, Some(0x1B88)));
        let starly = &diamond.statics[0];
        assert_eq!(starly.species, [(342, 0x261), (342, 0x2BE)], "Starly");
        assert_eq!(lookup_rom("CPUE", 1).unwrap().name, "Pokemon - Platinum Version (USA) (Rev 1)");
    }

    #[test]
    fn roamers_come_with_the_patch_their_version_needs() {
        let diamond = lookup_rom("ADAE", 5).unwrap();
        assert_eq!((diamond.roamers.len(), diamond.roamer_function), (2, Some(0x60490)));
        assert_eq!(diamond.roamers[0].genders, [(344, 0x1C)], "Mesprit");
        for info in known_roms().iter().filter(|info| !info.roamers.is_empty()) {
            let patched = match info.kind {
                Gen4Kind::DiamondPearl => info.roamer_function.is_some(),
                _ => info.roamer_patch.is_some() && info.arm9_extension > 0 && !info.tcm_prefix.is_empty(),
            };
            assert!(patched, "{}", info.name);
        }
        let platinum = lookup_rom("CPUE", 0).unwrap();
        assert_eq!((platinum.roamers.len(), platinum.arm9_extension), (5, 624));
    }
}
