use crate::gen3::roamers::{RoamerPatch, roamer_patch};
use crate::gen3::static_encounters::StaticEncounter;
use crate::ini::{parse_field, parse_hex_u32, resolve_copy_from, split_section};

use std::sync::OnceLock;

/// Parsed metadata for one known Gen3 ROM version (offsets, trainer/static-encounter data, etc.).
/// FRLG: where Prof. Oak names a starter, and UPR-FVX's text for it (`StarterText[]`).
#[derive(Debug, Clone)]
pub struct StarterText {
    /// Which starter (0-2) the text names.
    pub ball: usize,
    pub map_bank: usize,
    pub map_number: usize,
    /// 1-based, in the map's people list.
    pub person: usize,
    /// From the person's script: read a pointer at each step but the last; the text pointer
    /// sits at the last step.
    pub path: Vec<usize>,
    /// With `[starter]`, `[type]` and the game's `\p`, `\n`, `\v01` codes.
    pub template: String,
}

/// `[0,4,3,5,[0x28;0x18;0x2],Text with [starter]] // comment`
fn parse_starter_text(line: &str) -> Option<StarterText> {
    let body = line.split(" //").next()?.trim().strip_prefix("StarterText[]=[")?.strip_suffix(']')?;
    let mut fields = body.splitn(5, ',');
    let mut number = || fields.next()?.trim().parse::<usize>().ok();
    let (ball, map_bank, map_number, person) = (number()?, number()?, number()?, number()?);
    let (path, template) = fields.next()?.strip_prefix('[')?.split_once("],")?;
    let path = path.split(';').map(|step| usize::from_str_radix(step.trim().trim_start_matches("0x"), 16).ok()).collect::<Option<Vec<_>>>()?;
    Some(StarterText { ball, map_bank, map_number, person, path, template: template.to_string() })
}

pub struct RomInfo {
    pub crc32: u32,
    pub name: String,
    /// FireRed/LeafGreen store their starters differently from Ruby/Sapphire/Emerald.
    pub is_frlg: bool,
    pub wild_pokemon_table_offset: u32,
    pub starter_pokemon_offset: u32,
    pub static_encounters: Vec<StaticEncounter>,
    /// `RoamingPokemon{}`: species places in the code that creates each roamer.
    pub roamers: Vec<StaticEncounter>,
    pub roamer_patch: RoamerPatch,
    /// Emerald: the index in `static_encounters` of each roamer's Southern Island encounter.
    pub southern_island_statics: Vec<usize>,
    pub trainer_data_offset: u32,
    pub trainer_entry_size: u32,
    pub trainer_count: u32,
    pub mossdeep_steven_offset: Option<u32>,
    pub pokedex_order_offset: u32,
    pub pokemon_count: u32,
    pub pc_potion_offset: u32,
    /// Japanese ROMs use the kana character set and shorter names.
    pub is_japanese: bool,
    pub pokemon_name_length: usize,
    pub trainer_name_length: usize,
    pub trainer_class_names_offset: u32,
    pub trainer_class_name_length: usize,
    /// `gMapGroups`: pointers to each map group's list of map header pointers.
    pub map_headers_offset: u32,
    /// Map section names: RSE region map entries (8 bytes, name pointer at +4), FRLG name pointers.
    pub map_labels_offset: u32,
    pub starter_texts: Vec<StarterText>,
    /// Where UPR starts looking for unused space (`FreeSpace`).
    pub free_space: Option<usize>,
}

const RAW_INI: &str = include_str!("../../../romentries/gen3_offsets.ini");

/// Parses one `StaticPokemon{}=...` INI line into a `StaticEncounter`.
fn parse_static_pokemon_line(line: &str) -> StaticEncounter {
    let name = line.split("//").nth(1).unwrap().trim().to_string();
    let mut species_offsets: Vec<usize> = Vec::new();

    if let Some(s) = line
        .split_once("Species=[")
        .and_then(|(_, s)| s.split_once("]"))
        .map(|(s, _)| s)
    {
        species_offsets = s
            .split(",")
            .map(|s| parse_hex_u32(s.trim()) as usize)
            .collect();
    }
    StaticEncounter {
        name,
        species_offsets,
    }
}

/// Maps an INI section header (e.g. `"Ruby (U)"`) to a human-readable ROM name.
fn friendly_name(code: &str) -> &'static str {
    match code {
        "Ruby (U)" => "Pokemon - Ruby Version (USA, Europe)",
        "Ruby (E)" => "Pokemon - Ruby Version (USA, Europe) (Rev 1)",
        "Ruby (U, E) 1.2" => "Pokemon - Ruby Version (USA, Europe) (Rev 2)",
        "Ruby (F)" => "Pokemon - Ruby Version (France)",
        "Ruby (F) 1.1" => "Pokemon - Ruby Version (France) (Rev 1)",
        "Ruby (G)" => "Pokemon - Ruby Version (Germany)",
        "Ruby (G) 1.1" => "Pokemon - Ruby Version (Germany) (Rev 1)",
        "Ruby (S)" => "Pokemon - Ruby Version (Spain)",
        "Ruby (S) 1.1" => "Pokemon - Ruby Version (Spain) (Rev 1)",
        "Ruby (I)" => "Pokemon - Ruby Version (Italy)",
        "Ruby (I) 1.1" => "Pokemon - Ruby Version (Italy) (Rev 1)",
        "Ruby (J)" => "Pokemon - Ruby Version (Japan)",

        "Sapphire (U)" => "Pokemon - Sapphire Version (USA, Europe)",
        "Sapphire (E)" => "Pokemon - Sapphire Version (USA, Europe) (Rev 1)",
        "Sapphire (U, E) 1.2" => "Pokemon - Sapphire Version (USA, Europe) (Rev 2)",
        "Sapphire (F)" => "Pokemon - Sapphire Version (France)",
        "Sapphire (F) 1.1" => "Pokemon - Sapphire Version (France) (Rev 1)",
        "Sapphire (G)" => "Pokemon - Sapphire Version (Germany)",
        "Sapphire (G) 1.1" => "Pokemon - Sapphire Version (Germany) (Rev 1)",
        "Sapphire (S)" => "Pokemon - Sapphire Version (Spain)",
        "Sapphire (S) 1.1" => "Pokemon - Sapphire Version (Spain) (Rev 1)",
        "Sapphire (I)" => "Pokemon - Sapphire Version (Italy)",
        "Sapphire (I) 1.1" => "Pokemon - Sapphire Version (Italy) (Rev 1)",
        "Sapphire (J)" => "Pokemon - Sapphire Version (Japan)",

        "Emerald (U)" => "Pokemon - Emerald Version (USA, Europe)",
        "Emerald (F)" => "Pokemon - Emerald Version (France)",
        "Emerald (G)" => "Pokemon - Emerald Version (Germany)",
        "Emerald (S)" => "Pokemon - Emerald Version (Spain)",
        "Emerald (I)" => "Pokemon - Emerald Version (Italy)",
        "Emerald (J)" => "Pokemon - Emerald Version (Japan)",
        "Emerald (T-Eng)" => "Pokemon - Emerald Version (Japan, English Fan Translation)",

        "Fire Red (U) 1.0" => "Pokemon - FireRed Version (USA)",
        "Fire Red (U) 1.1" => "Pokemon - FireRed Version (USA, Europe) (Rev 1)",
        "Fire Red (F)" => "Pokemon - FireRed Version (France)",
        "Fire Red (G)" => "Pokemon - FireRed Version (Germany)",
        "Fire Red (S)" => "Pokemon - FireRed Version (Spain)",
        "Fire Red (I)" => "Pokemon - FireRed Version (Italy)",
        "Fire Red (J)" => "Pokemon - FireRed Version (Japan)",
        "Fire Red (J) 1.1" => "Pokemon - FireRed Version (Japan) (Rev 1)",

        "Leaf Green (U) 1.0" => "Pokemon - LeafGreen Version (USA)",
        "Leaf Green (U) 1.1" => "Pokemon - LeafGreen Version (USA, Europe) (Rev 1)",
        "Leaf Green (F)" => "Pokemon - LeafGreen Version (France)",
        "Leaf Green (G)" => "Pokemon - LeafGreen Version (Germany)",
        "Leaf Green (S)" => "Pokemon - LeafGreen Version (Spain)",
        "Leaf Green (I)" => "Pokemon - LeafGreen Version (Italy)",
        "Leaf Green (J)" => "Pokemon - LeafGreen Version (Japan)",

        _ => "Unknown",
    }
}

fn parse_rom_info(section_name: &str, section_content: &str) -> RomInfo {
    let crc32 = parse_hex_u32(parse_field(section_content, "CRC32").unwrap());
    let name = friendly_name(section_name).to_string();
    let is_frlg = parse_field(section_content, "Type") == Some("FRLG");
    let wild_pokemon_table_offset =
        parse_hex_u32(parse_field(section_content, "WildPokemon").unwrap());
    let starter_pokemon_offset =
        parse_hex_u32(parse_field(section_content, "StarterPokemon").unwrap());
    let trainer_data_offset = parse_hex_u32(parse_field(section_content, "TrainerData").unwrap());
    let trainer_entry_size: u32 = parse_field(section_content, "TrainerEntrySize")
        .unwrap()
        .parse()
        .unwrap();
    let trainer_count = parse_hex_u32(parse_field(section_content, "TrainerCount").unwrap());
    let mossdeep_steven_offset =
        parse_field(section_content, "MossdeepStevenTeamOffset").map(parse_hex_u32);
    let pokedex_order_offset = parse_hex_u32(parse_field(section_content, "PokedexOrder").unwrap());
    let pokemon_count: u32 = parse_field(section_content, "PokemonCount")
        .unwrap()
        .parse()
        .unwrap();

    let pc_potion_offset = parse_hex_u32(parse_field(section_content, "PCPotionOffset").unwrap());
    let number = |key: &str| -> usize { parse_field(section_content, key).unwrap().parse().unwrap() };
    let hex = |key: &str| parse_hex_u32(parse_field(section_content, key).unwrap());

    let static_encounters = section_content
        .lines()
        .filter(|l| l.starts_with("StaticPokemon{}="))
        .map(parse_static_pokemon_line)
        .collect::<Vec<StaticEncounter>>();
    let roamers = section_content.lines().filter(|l| l.starts_with("RoamingPokemon{}=")).map(parse_static_pokemon_line).collect();
    let optional_hex = |key: &str| parse_field(section_content, key).map(|v| parse_hex_u32(v) as usize);
    let game = section_name.split(" (").next().unwrap_or(section_name);
    let roamer_patch = roamer_patch(
        game,
        optional_hex("FindMapsWithMonFunctionStartOffset"),
        optional_hex("CreateInitialRoamerMonFunctionStartOffset"),
        parse_field(section_content, "RoamingPokemonTweak"),
    );
    let southern_island_statics = parse_field(section_content, "StaticSouthernIslandOffsets")
        .map(|list| list.trim_matches(['[', ']']).split(',').filter_map(|n| n.trim().parse().ok()).collect())
        .unwrap_or_default();

    RomInfo {
        crc32,
        name,
        is_frlg,
        wild_pokemon_table_offset,
        starter_pokemon_offset,
        static_encounters,
        roamers,
        roamer_patch,
        southern_island_statics,
        trainer_data_offset,
        trainer_entry_size,
        trainer_count,
        mossdeep_steven_offset,
        pokedex_order_offset,
        pokemon_count,
        pc_potion_offset,
        is_japanese: parse_field(section_content, "TableFile") == Some("gba_jpn"),
        pokemon_name_length: number("PokemonNameLength"),
        trainer_name_length: number("TrainerNameLength"),
        trainer_class_names_offset: hex("TrainerClassNames"),
        trainer_class_name_length: number("TrainerClassNameLength"),
        map_headers_offset: hex("MapHeaders"),
        map_labels_offset: hex("MapLabels"),
        starter_texts: section_content.lines().filter_map(parse_starter_text).collect(),
        free_space: optional_hex("FreeSpace"),
    }
}

/// Returns all known Gen3 ROMs, parsed from the INI once and cached for the program's lifetime.
fn known_roms() -> &'static Vec<RomInfo> {
    static ROMS: OnceLock<Vec<RomInfo>> = OnceLock::new();
    ROMS.get_or_init(|| {
        const GAMES: [&str; 5] = ["Ruby (", "Sapphire (", "Emerald (", "Fire Red (", "Leaf Green ("];
        let sections = split_section(RAW_INI, |header| GAMES.iter().any(|game| header.starts_with(game)));
        sections
            .iter()
            // sections that only inherit CRC32 via CopyFrom (e.g. "Emerald (T-Eng)") can't be
            // told apart from the ROM they copy from, so they're not identifiable by hash
            .filter(|(_, content)| parse_field(content, "CRC32").is_some())
            .map(|(name, content)| {
                // Gen 3 copies the roamers together with the statics
                let lists = [("StaticPokemon{}", "CopyStaticPokemon"), ("RoamingPokemon{}", "CopyStaticPokemon"), ("StarterText[]", "CopyStarterText")];
                let resolved = resolve_copy_from(&sections, content, &lists);
                parse_rom_info(name, &resolved)
            })
            .collect()
    })
}

/// Finds the `RomInfo` for a ROM by its CRC32 hash, if it's a known Gen3 ROM.
pub fn lookup_rom(hash: u32) -> Option<&'static RomInfo> {
    known_roms().iter().find(|info| info.crc32 == hash)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_known_crc32_resolves_to_its_own_entry() {
        for info in known_roms() {
            let found = lookup_rom(info.crc32).expect("a known CRC32 must resolve via lookup_rom");
            assert_eq!(found.name, info.name);
        }
    }

    #[test]
    fn unknown_crc32_returns_none() {
        // not one of the CRC32 values in known_roms()
        assert!(lookup_rom(0xDEAD_BEEF).is_none());
    }

    #[test]
    fn crc32_keys_are_unique() {
        let roms = known_roms();
        for (i, info_a) in roms.iter().enumerate() {
            for info_b in &roms[i + 1..] {
                assert_ne!(
                    info_a.crc32, info_b.crc32,
                    "duplicate CRC32 key in known_roms() — two entries would be indistinguishable"
                );
            }
        }
    }

    #[test]
    fn every_known_rom_has_nonzero_core_offsets() {
        for info in known_roms() {
            assert_ne!(
                info.wild_pokemon_table_offset, 0,
                "{}: wild_pokemon_table_offset is 0",
                info.name
            );
            assert_ne!(
                info.starter_pokemon_offset, 0,
                "{}: starter_pokemon_offset is 0",
                info.name
            );
            assert_ne!(
                info.trainer_data_offset, 0,
                "{}: trainer_data_offset is 0",
                info.name
            );
            assert_ne!(
                info.pokedex_order_offset, 0,
                "{}: pokedex_order_offset is 0",
                info.name
            );
            assert_ne!(
                info.pokemon_count, 0,
                "{}: pokemon_count is 0",
                info.name
            );
        }
    }

    #[test]
    fn every_known_rom_has_static_encounters() {
        for info in known_roms() {
            assert!(
                !info.static_encounters.is_empty(),
                "{}: static_encounters is empty",
                info.name
            );
        }
    }

    #[test]
    fn roamers_are_reached_only_with_offsets_of_their_own_version() {
        for info in known_roms() {
            let patched = !matches!(info.roamer_patch, RoamerPatch::Unavailable);
            // FRLG outside the USA inherits the tweak key but no RoamingPokemon{} (no CopyStaticPokemon)
            assert_eq!(patched && !info.roamers.is_empty(), !info.roamers.is_empty(), "{}", info.name);
            if matches!(info.roamer_patch, RoamerPatch::Frlg(_)) && !info.roamers.is_empty() {
                assert!(info.name.contains("(USA"), "{}: the IPS patches are for the US ROMs", info.name);
            }
        }
    }

    #[test]
    fn every_official_rse_and_frlg_release_is_known() {
        let roms = known_roms();
        // 12 Ruby + 12 Sapphire + 6 Emerald + 15 FireRed/LeafGreen sections with their own CRC32
        assert_eq!(roms.len(), 45);
        assert_eq!(roms.iter().filter(|info| info.is_frlg).count(), 15);
        assert!(roms.iter().all(|info| info.name != "Unknown"), "every section needs a friendly_name");

        let fire_red = lookup_rom(0xDD88761C).expect("Fire Red (U) 1.0");
        assert!(fire_red.is_frlg);
        assert_eq!(fire_red.starter_pokemon_offset, 0x169BB5);
        assert!(!lookup_rom(0x1F1C08FB).expect("Emerald (U)").is_frlg);
    }

    #[test]
    fn only_emerald_roms_have_mossdeep_steven_offset() {
        for info in known_roms() {
            let is_emerald = info.name.contains("Emerald");
            assert_eq!(
                info.mossdeep_steven_offset.is_some(),
                is_emerald,
                "{}: mossdeep_steven_offset presence should match whether this is an Emerald ROM",
                info.name
            );
        }
    }
}
