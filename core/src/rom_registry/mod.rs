pub mod gbc;
mod gen3;
pub mod gen4;
pub mod gen5;

pub use gen3::{RomInfo, lookup_rom};

use crate::ini::parse_file_offsets;

/// A DS scripted encounter: the species sits as a `u16` at every `(Scripts member, offset)`, and
/// each forme byte is reset when the species changes.
/// The DS inis' lists and the flag that lets a section copy them (`resolve_copy_from`).
pub const DS_LISTS: &[(&str, &str)] = &[
    ("StaticPokemon{}", "CopyStaticPokemon"),
    ("StaticPokemonGameCorner{}", "CopyStaticPokemon"),
    ("StaticPokemonFakeBall{}", "CopyStaticPokemon"),
    ("RoamingPokemon{}", "CopyRoamingPokemon"),
];

pub struct DsStatic {
    pub species: Vec<(u16, usize)>,
    pub forme: Vec<(u16, usize)>,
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
        .map(|line| DsStatic { species: parse_file_offsets(line, "Species"), forme: parse_file_offsets(line, "Forme") })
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
