//! Gathers the Gen 5 spoiler log: names from the encrypted text NARC, map names through the map
//! headers (UPR-FVX `loadWildMapNames`), species back from where the randomizers wrote them.

use std::collections::HashMap;

use super::{encounter_areas, trainers};
use crate::bytes::read_u16;
use crate::nds::NdsView;
use crate::nds::pokemon::script_position;
use crate::nds::spoiler_log::Log;
use crate::nds::text::gen5_strings;
use crate::rom_registry::gen5::{Gen5Kind, Gen5RomInfo};

const MAP_HEADER_SIZE: usize = 48;
const WILD_SET: usize = 20; // BW: u16, B2W2: u8; all bits set means none
const MAP_NAME: usize = 26;
const SPECIES_MASK: u16 = 0x7FF;

pub fn spoiler_log(rom: &[u8], info: &Gen5RomInfo, title: &str) -> String {
    let view = NdsView { bytes: rom };
    let text = info.file("TextStrings").and_then(|path| view.narc_members(path)).unwrap_or_default();
    let strings = |index: Option<usize>| -> Vec<String> {
        index.and_then(|i| text.get(i)).map(|range| gen5_strings(&rom[range.clone()])).unwrap_or_default()
    };
    let names = info.text.as_ref();
    let classes = strings(names.map(|t| t.trainer_classes));
    let trainer_names = strings(names.map(|t| t.trainer_names));
    let wild_sets = wild_set_names(view, info, &strings(names.map(|t| t.map_names)));

    let scripts = info.file("Scripts").and_then(|path| view.narc_members(path)).unwrap_or_default();
    let first_place = |places: &[(u16, usize)]| Some(read_u16(rom, script_position(&scripts, *places.first()?, 2)?));
    let starters = info.starters.iter().filter_map(|places| first_place(places)).collect();
    let statics = info.statics.iter().filter_map(|s| Some((s.name.clone(), first_place(&s.species)?))).collect();
    let trainers = trainers(view, info).map(|list| {
        list.into_iter()
            .map(|t| {
                let class = classes.get(t.class as usize).cloned().unwrap_or_default();
                let name = format!("{} {}", class, trainer_names.get(t.index).map_or("", String::as_str));
                let team = t.team.iter().map(|&entry| (read_u16(rom, entry + 4) & SPECIES_MASK, read_u16(rom, entry + 2))).collect();
                (name.trim().to_string(), team)
            })
            .collect()
    });
    Log {
        title,
        species: strings(names.map(|t| t.pokemon_names)),
        wild_sets,
        maps: Vec::new(),
        areas: encounter_areas(view, info),
        starters,
        statics,
        trainers,
    }
    .write(rom)
}

/// The map headers are member 0 of `MapTableFile`, 48 bytes per map.
fn wild_set_names(view: NdsView, info: &Gen5RomInfo, names: &[String]) -> HashMap<usize, String> {
    let mut wild_sets = HashMap::new();
    let Ok(members) = info.file("MapTableFile").and_then(|path| view.narc_members(path)) else { return wild_sets };
    let Some(headers) = members.first().map(|range| &view.bytes[range.clone()]) else { return wild_sets };
    for header in headers.as_chunks::<MAP_HEADER_SIZE>().0 {
        let set = if info.kind == Gen5Kind::Black2White2 {
            Some(header[WILD_SET] as usize).filter(|&s| s != 0xFF)
        } else {
            Some(read_u16(header, WILD_SET) as usize).filter(|&s| s != 0xFFFF)
        };
        if let Some(set) = set {
            wild_sets.insert(set, names.get(header[MAP_NAME] as usize).cloned().unwrap_or_default()); // the last map wins, as in UPR
        }
    }
    wild_sets
}
