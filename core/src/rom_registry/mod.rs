pub mod gbc;
mod gen3;
pub mod gen4;
pub mod gen5;

pub use gen3::{RomInfo, lookup_rom};

use crate::ini::{parse_file_offsets, parse_number};

/// The DS inis' lists and the flag that lets a section copy them (`resolve_copy_from`).
pub const DS_LISTS: &[(&str, &str)] = &[
    ("StaticPokemon{}", "CopyStaticPokemon"),
    ("StaticPokemonGameCorner{}", "CopyStaticPokemon"),
    ("StaticPokemonFakeBall{}", "CopyStaticPokemon"),
    ("RoamingPokemon{}", "CopyRoamingPokemon"),
];

/// A DS scripted encounter: the species sits as a `u16` at every `(Scripts member, offset)`, and
/// each forme byte is reset when the species changes.
pub struct DsStatic {
    /// The ini line's comment ("Dialga").
    pub name: String,
    pub species: Vec<(u16, usize)>,
    pub forme: Vec<(u16, usize)>,
}

/// Members of the DS text NARC that the spoiler log reads.
pub struct DsText {
    pub pokemon_names: usize,
    pub trainer_names: usize,
    pub trainer_classes: usize,
    pub map_names: usize,
    /// Gen 4: the starter selection screen and the Pokédex categories (DPPt names them there).
    pub starter_screen: Option<usize>,
    pub pokedex_categories: Option<usize>,
    /// Gen 5: the story text where the starters are chosen.
    pub starter_location: Option<usize>,
}

fn ds_text(content: &str) -> Option<DsText> {
    Some(DsText {
        pokemon_names: ini_number(content, "PokemonNamesTextOffset")?,
        trainer_names: ini_number(content, "TrainerNamesTextOffset")?,
        trainer_classes: ini_number(content, "TrainerClassesTextOffset")?,
        map_names: ini_number(content, "MapNamesTextOffset")?,
        starter_screen: ini_number(content, "StarterScreenTextOffset"),
        pokedex_categories: ini_number(content, "PokedexSpeciesTextOffset"),
        starter_location: ini_number(content, "StarterLocationTextOffset"),
    })
}

/// A roaming Pokémon: its species is a `u16` at every code offset (ARM9 in Gen 4, the roamer
/// overlay in Gen 5) and every `(Scripts member, offset)`; Gen 4 scripts also give its gender.
pub struct DsRoamer {
    pub code: Vec<usize>,
    pub scripts: Vec<(u16, usize)>,
    pub genders: Vec<(u16, usize)>,
}

fn ds_roamers(content: &str) -> Vec<DsRoamer> {
    content
        .lines()
        .filter(|line| line.starts_with("RoamingPokemon{}="))
        .map(|line| DsRoamer {
            code: line
                .split_once("Species=[")
                .and_then(|(_, rest)| rest.split_once(']'))
                .map(|(list, _)| list.split(',').filter_map(|v| parse_number(v.trim())).map(|n| n as usize).collect())
                .unwrap_or_default(),
            scripts: parse_file_offsets(line, "Script"),
            genders: parse_file_offsets(line, "Gender"),
        })
        .filter(|roamer| !roamer.code.is_empty())
        .collect()
}

/// A number field without its `// comment`.
fn ini_number(content: &str, key: &str) -> Option<usize> {
    crate::ini::parse_field(content, key).and_then(|v| parse_number(v.split("//").next()?.trim())).map(|n| n as usize)
}

fn hex_bytes(hex: &str) -> Vec<u8> {
    (0..hex.len() / 2).filter_map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()).collect()
}

/// The DS inis' `File<Name>=<path, crc>` lines as (name, path in the ROM's file system).
fn ds_files(content: &str) -> Vec<(String, String)> {
    content
        .lines()
        .filter_map(|line| {
            let (key, value) = line.strip_prefix("File<")?.split_once(">=<")?;
            Some((key.to_string(), value.split_once(',')?.0.trim().to_string()))
        })
        .collect()
}

/// The scripted encounters of every line that starts with one of `prefixes`.
fn ds_statics(content: &str, prefixes: &[&str]) -> Vec<DsStatic> {
    content
        .lines()
        .filter(|line| prefixes.iter().any(|prefix| line.starts_with(prefix)))
        .map(|line| DsStatic {
            name: line.split_once("//").map_or("", |(_, name)| name.trim()).to_string(),
            species: parse_file_offsets(line, "Species"),
            forme: parse_file_offsets(line, "Forme"),
        })
        .filter(|s| !s.species.is_empty())
        .collect()
}

/// An ini section as a file name like the Gen 3 ones: "Platinum (U Rev 1)" → "Pokemon - Platinum
/// Version (USA) (Rev 1)", "Black 2 (J)" → "Pokemon - Black Version 2 (Japan)". `usa` names the
/// `U` region, which covers Europe too for the Game Boy games.
fn friendly_name(section: &str, usa: &str) -> String {
    let Some((game, rest)) = section.split_once(" (") else {
        return format!("Pokemon - {section}");
    };
    // rest: "U)", "U Rev 1)", "J 1.1)", "J)(T-Eng)"
    let (region, detail) = rest.split_once([' ', ')']).unwrap_or((rest, ""));
    let region = match region {
        "U" => usa,
        "E" => "Europe",
        "J" => "Japan",
        "G" => "Germany",
        "F" => "France",
        "S" => "Spain",
        "I" => "Italy",
        "K" => "Korea",
        other => other,
    };
    let detail = if rest.contains("T-Eng") { "English Fan Translation" } else { detail.trim_end_matches(')') };
    let game = match game.rsplit_once(' ') {
        Some((color, number)) if number.parse::<u8>().is_ok() => format!("{color} Version {number}"),
        _ => format!("{game} Version"),
    };
    if detail.is_empty() { format!("Pokemon - {game} ({region})") } else { format!("Pokemon - {game} ({region}) ({detail})") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_names_become_file_names() {
        assert_eq!(friendly_name("Platinum (U Rev 1)", "USA"), "Pokemon - Platinum Version (USA) (Rev 1)");
        assert_eq!(friendly_name("Black 2 (J)", "USA"), "Pokemon - Black Version 2 (Japan)");
        assert_eq!(friendly_name("Crystal (U 1.1)", "USA, Europe"), "Pokemon - Crystal Version (USA, Europe) (1.1)");
        assert_eq!(friendly_name("Green (J)(T-Eng)", "USA"), "Pokemon - Green Version (Japan) (English Fan Translation)");
        assert_eq!(friendly_name("Crystal SpeedChoice v8", "USA"), "Pokemon - Crystal SpeedChoice v8");
    }
}
