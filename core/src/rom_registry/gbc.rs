//! Gen 1 and Gen 2 ROMs (Red/Blue/Yellow/Green, Gold/Silver/Crystal), from `gen1_offsets.ini`
//! and `gen2_offsets.ini`. Matched like UPR: header title (Gen 1) or 4-letter code (Gen 2), mask
//! ROM version, non-Japanese flag, and where the ini gives one, the header's global checksum.

use std::sync::OnceLock;

use super::friendly_name;
use crate::ini::{parse_field, parse_number, resolve_copy_from, split_section};

#[derive(Clone)]
pub struct GbcRomInfo {
    pub name: String,
    pub generation: u8,
    /// Gen 1: the title at 0x134; Gen 2: the game code at 0x13F.
    pub signature: String,
    pub version: u8,
    pub non_japanese: u8,
    pub checksum_in_header: Option<u16>,
    pub is_yellow: bool,
    /// Gen 1 only: species bytes are internal indices, mapped to the Pokédex by this table.
    pub internal_pokemon_count: usize,
    pub pokedex_order: usize,
    pub stats: usize,
    /// Red/Blue keep Mew's base stats outside the table.
    pub mew_stats: Option<usize>,
    pub wild: usize,
    pub old_rod: usize,
    pub good_rod: usize,
    pub super_rod: usize,
    pub fishing: usize,
    pub headbutt: usize,
    pub headbutt_areas: usize,
    pub bug_contest: usize,
    pub starters: [Vec<usize>; 3],
    pub pikachu_happiness_check: Option<usize>,
    pub trainer_table: usize,
    pub trainers_per_class: Vec<usize>,
    pub fleeing_data: Option<usize>,
    /// Gen 2 `UnownAvailabilityPatchOffsets`: the wild encounter's `jr nz` past the Unown check
    /// and the `jr c` that rerolls a locked Unown letter in battle.
    pub unown_checks: Option<[usize; 2]>,
    /// Gen 1: the item byte of `ld a, POTION` in the code that fills the new-game PC.
    pub pc_potion: Option<usize>,
    /// Each static encounter's name (the ini's comment) and species byte offsets (not the Game
    /// Corner, ghost Marowak or Odd Egg).
    pub statics: Vec<(String, Vec<usize>)>,
    /// Gen 2 Game Corner prizes: species byte offsets, the last one is the prize menu's name text.
    pub game_corner: Vec<Vec<usize>>,
    /// Crystal's Odd Eggs: where the first one starts and the size of each (a nicknamed party
    /// Pokémon). Japanese Crystal has no entry.
    pub odd_eggs: Option<(usize, usize)>,
    /// `ExtraTableFile`: the character table on top of the Japanese one (none in Japanese games).
    pub text_table: Option<String>,
    /// Gen 1 `MapNameTableOffset`; Gen 2 map names go through `MapHeaders` to the landmarks.
    pub map_names: usize,
    pub map_headers: usize,
    pub landmarks: usize,
    pub landmark_count: usize,
    /// Trainer class names, one after another, each ended by the text terminator.
    pub trainer_class_names: usize,
    pub pokemon_names: usize,
    pub pokemon_name_length: usize,
    pub game_corner_name_length: usize,
    /// `CanChangeStarterText`: where each starter's lab question starts (Gen 1) or names it (Gen 2).
    pub starter_texts: Vec<usize>,
    /// Gen 1 `PatchPokedex`: UPR-FVX's starter Pokédex routines (`StarterPokedexOnOffset`,
    /// `StarterPokedexOffOffset`, `StarterPokedexBranchOffset`) and the owned flags' RAM address.
    pub starter_dex: Option<StarterDex>,
}

#[derive(Clone, Copy)]
pub struct StarterDex {
    pub on: usize,
    pub off: usize,
    pub free_space: usize,
    pub owned_flags: u16,
}

fn list(value: &str) -> Vec<usize> {
    value.trim_matches(['[', ']']).split(',').filter_map(|v| parse_number(v.trim())).map(|v| v as usize).collect()
}

fn parse_rom_info(section: &str, content: &str, generation: u8) -> Option<GbcRomInfo> {
    let hex = |key: &str| parse_field(content, key).and_then(parse_number).map(|v| v as usize);
    let supports_statics = parse_field(content, "StaticPokemonSupport") != Some("0");
    let species_lists = |prefix: &str| -> Vec<(String, Vec<usize>)> {
        content
            .lines()
            .filter(|line| supports_statics && line.starts_with(prefix))
            .filter_map(|line| {
                let offsets = list(line.split_once("Species=[")?.1.split_once(']')?.0);
                let name = line.split_once("//").map_or("", |(_, name)| name.trim());
                (!offsets.is_empty()).then(|| (name.to_string(), offsets))
            })
            .collect()
    };
    let starter = |n: u8| parse_field(content, &format!("StarterOffsets{n}")).map(list).unwrap_or_default();
    Some(GbcRomInfo {
        name: friendly_name(section, "USA, Europe"),
        generation,
        signature: parse_field(content, "Game")?.to_string(),
        version: parse_field(content, "Version")?.parse().ok()?,
        non_japanese: parse_field(content, "NonJapanese")?.parse().ok()?,
        checksum_in_header: hex("CRCInHeader").map(|v| v as u16),
        is_yellow: parse_field(content, "Type") == Some("Yellow"),
        internal_pokemon_count: hex("InternalPokemonCount").unwrap_or(0),
        pokedex_order: hex("PokedexOrder").unwrap_or(0),
        stats: hex("PokemonStatsOffset")?,
        mew_stats: hex("MewStatsOffset").filter(|&o| o != 0),
        wild: hex(if generation == 1 { "WildPokemonTableOffset" } else { "WildPokemonOffset" })?,
        old_rod: hex("OldRodOffset").unwrap_or(0),
        good_rod: hex("GoodRodOffset").unwrap_or(0),
        super_rod: hex("SuperRodTableOffset").unwrap_or(0),
        fishing: hex("FishingWildsOffset").unwrap_or(0),
        headbutt: hex("HeadbuttWildsOffset").unwrap_or(0),
        headbutt_areas: hex("HeadbuttTableSize").unwrap_or(0),
        bug_contest: hex("BCCWildsOffset").unwrap_or(0),
        starters: [starter(1), starter(2), starter(3)],
        pikachu_happiness_check: hex("PikachuHappinessCheckOffset").filter(|&o| o != 0),
        trainer_table: hex("TrainerDataTableOffset")?,
        trainers_per_class: parse_field(content, "TrainerDataClassCounts").map(list).unwrap_or_default(),
        fleeing_data: hex("FleeingDataOffset"),
        // `AllowUnown=1` marks hacks that already allow it
        unown_checks: parse_field(content, "UnownAvailabilityPatchOffsets")
            .filter(|_| hex("AllowUnown") != Some(1))
            .and_then(|v| list(v).try_into().ok()),
        pc_potion: hex("PCPotionOffset").filter(|&o| o != 0),
        statics: species_lists("StaticPokemon{}="),
        game_corner: species_lists("StaticPokemonGameCorner{}=").into_iter().map(|(_, o)| o).filter(|offsets| offsets.len() > 1).collect(),
        odd_eggs: hex("StaticPokemonOddEggOffset").zip(hex("StaticPokemonOddEggDataSize")),
        text_table: parse_field(content, "ExtraTableFile").filter(|&t| t != "none").map(str::to_string),
        map_names: hex("MapNameTableOffset").unwrap_or(0),
        map_headers: hex("MapHeaders").unwrap_or(0),
        landmarks: hex("LandmarkTableOffset").unwrap_or(0),
        landmark_count: hex("LandmarkCount").unwrap_or(0),
        // Gen 1 lists the battle names last (UPR reads those)
        trainer_class_names: match generation {
            1 => parse_field(content, "TrainerClassNamesOffsets").map(list).and_then(|l| l.last().copied()).unwrap_or(0),
            _ => hex("TrainerClassNamesOffset").unwrap_or(0),
        },
        pokemon_names: hex("PokemonNamesOffset").unwrap_or(0),
        pokemon_name_length: hex("PokemonNamesLength").unwrap_or(0),
        game_corner_name_length: hex("GameCornerPokemonNameLength").unwrap_or(0),
        starter_texts: match hex("CanChangeStarterText") {
            Some(1) => parse_field(content, "StarterTextOffsets").map(list).unwrap_or_default(),
            _ => Vec::new(),
        },
        starter_dex: match hex("PatchPokedex") {
            Some(1) => Some(StarterDex {
                on: hex("StarterPokedexOnOffset")?,
                off: hex("StarterPokedexOffOffset")?,
                free_space: hex("StarterPokedexBranchOffset")?,
                owned_flags: hex("PokedexRamOffset")? as u16,
            }),
            _ => None,
        },
    })
}

fn known_roms() -> &'static Vec<GbcRomInfo> {
    static ROMS: OnceLock<Vec<GbcRomInfo>> = OnceLock::new();
    ROMS.get_or_init(|| {
        // the Gen 2 ini has Japanese text in a legacy encoding; keys and offsets are ASCII
        let gen1 = String::from_utf8_lossy(include_bytes!("../../../romentries/gen1_offsets.ini"));
        let gen2 = String::from_utf8_lossy(include_bytes!("../../../romentries/gen2_offsets.ini"));
        let mut roms = Vec::new();
        for (raw, generation) in [(gen1.as_ref(), 1), (gen2.as_ref(), 2)] {
            // UPR-FVX keeps Korean Gold/Silver as placeholders "missing a lot, and isn't usable
            // yet": they inherit Gold (U)'s offsets, which would write into the wrong places
            let sections = split_section(raw, |name| !name.ends_with("(K)"));
            roms.extend(sections.iter().filter_map(|(name, content)| parse_rom_info(name, &resolve_copy_from(&sections, content, &[("StaticPokemon{}", "CopyStaticPokemon"), ("StaticPokemonGameCorner{}", "CopyStaticPokemon")]), generation)));
        }
        roms
    })
}

/// The global checksum the GB header stores big-endian at 0x14E.
fn header_checksum(rom: &[u8]) -> u16 {
    u16::from_be_bytes([rom[0x14E], rom[0x14F]])
}

pub fn lookup_rom(rom: &[u8]) -> Option<&'static GbcRomInfo> {
    if rom.len() < 0x150 {
        return None;
    }
    let matches = |info: &&GbcRomInfo| {
        let at = if info.generation == 1 { 0x134 } else { 0x13F };
        rom.get(at..at + info.signature.len()) == Some(info.signature.as_bytes())
            && rom[0x14C] == info.version
            && rom[0x14A] == info.non_japanese
    };
    let checksum = header_checksum(rom);
    // a section with the matching header checksum wins over one that gives none (UPR's order)
    known_roms()
        .iter()
        .filter(matches)
        .find(|info| info.checksum_in_header == Some(checksum))
        .or_else(|| known_roms().iter().filter(matches).find(|info| info.checksum_in_header.is_none()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_gbc_section_parses_with_what_the_randomizers_need() {
        let roms = known_roms();
        assert_eq!(roms.len(), 20 + 22, "every section but Korean Gold and Silver");
        for info in roms {
            assert!(!info.starters[0].is_empty(), "{}: starters", info.name);
            // the Japanese Gen 2 sections have (or inherit) StaticPokemonSupport=0
            let no_statics = info.generation == 2 && info.name.contains("(Japan)");
            assert_eq!(info.statics.is_empty(), no_statics, "{}: statics", info.name);
            // every Western Gen 1 section inherits the patch from Red (U), Yellow included; randomize
            // skips it for Yellow, as UPR does
            let western = info.generation == 1 && !info.name.contains("(Japan)");
            assert_eq!(info.starter_dex.is_some(), western, "{}: starter Pokédex patch", info.name);
            if info.generation == 1 && info.starter_texts.len() == 3 {
                assert!(info.name.contains("(USA") || info.is_yellow, "{}: only English Red/Blue text is listed", info.name);
            }
            // sections with their own statics list no prizes (UPR copies none without CopyStaticPokemon)
            if !info.game_corner.is_empty() || (info.generation == 2 && info.name.contains("(USA")) {
                assert_eq!(info.game_corner.len(), 6, "{}: Game Corner prizes", info.name);
                assert!(info.pokemon_names != 0 && info.game_corner_name_length > info.pokemon_name_length, "{}", info.name);
            }
            assert!(info.statics.iter().all(|(name, _)| !name.is_empty()), "{}: static names", info.name);
            let japanese_text = info.name.contains("(Japan)") && !info.name.contains("Translation");
            assert_eq!(info.text_table.is_none(), japanese_text, "{}: text table", info.name);
            assert!(info.trainer_class_names != 0 && info.pokemon_names != 0 && info.pokemon_name_length > 0, "{}", info.name);
            if info.generation == 1 {
                assert!(info.map_names != 0, "{}: map names", info.name);
                assert_eq!(info.trainers_per_class.len(), 47, "{}: 47 trainer classes", info.name);
                assert!(info.internal_pokemon_count >= 151 && info.pokedex_order != 0, "{}", info.name);
            } else {
                assert!(info.fishing != 0 && info.headbutt_areas > 0 && info.bug_contest != 0, "{}", info.name);
                // only the SpeedChoice hack already lets Unown appear (`AllowUnown=1`)
                assert_eq!(info.unown_checks.is_none(), info.name.contains("SpeedChoice"), "{}: Unown checks", info.name);
                assert!(info.map_headers != 0 && info.landmarks != 0 && info.landmark_count > 0, "{}: map names", info.name);
            }
        }
    }

    #[test]
    fn same_titles_are_told_apart_by_the_header_checksum() {
        let mut header = vec![0u8; 0x150];
        header[0x134..0x134 + 11].copy_from_slice(b"POKEMON RED");
        header[0x14A] = 1;
        assert_eq!(lookup_rom(&header).unwrap().name, "Pokemon - Red Version (USA, Europe)", "no checksum entry: Red (U)");
        header[0x14E..0x150].copy_from_slice(&0x7AFCu16.to_be_bytes());
        assert_eq!(lookup_rom(&header).unwrap().name, "Pokemon - Red Version (France)");

        let mut crystal = vec![0u8; 0x150];
        crystal[0x13F..0x143].copy_from_slice(b"BYTE");
        crystal[0x14A] = 1;
        crystal[0x14C] = 1;
        assert_eq!(lookup_rom(&crystal).unwrap().name, "Pokemon - Crystal Version (USA, Europe) (1.1)");
    }
}
