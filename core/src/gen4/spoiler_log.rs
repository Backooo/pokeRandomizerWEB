//! Gathers the Gen 4 spoiler log: names from the encrypted text NARC, map names through the map
//! headers in the ARM9 (UPR-FVX `loadWildMapNames`), species back from where the randomizers
//! wrote them.

use std::collections::HashMap;

use super::{HGSS_STARTER_SUFFIX, encounters, trainers};
use crate::bytes::{find_unique, read_u16};
use crate::nds::NdsView;
use crate::nds::pokemon::script_position;
use crate::nds::spoiler_log::Log;
use crate::nds::text::gen4_strings;
use crate::rom_registry::gen4::{Gen4Kind, Gen4RomInfo};

const MAP_HEADER_SIZE: usize = 24;
const MAP_TABLE_ENTRY_SIZE: usize = 16; // in `MapTableFile`, which gives the map count
const MAP_NAME: usize = 18;
const DPPT_WILD_SET: usize = 14;
const SPECIES_MASK: u16 = 0x1FF;

pub fn spoiler_log(rom: &[u8], info: &Gen4RomInfo, title: &str) -> String {
    let view = NdsView { bytes: rom };
    let text = info.file("Text").and_then(|path| view.narc_members(path)).unwrap_or_default();
    let strings = |index: Option<usize>| -> Vec<String> {
        index.and_then(|i| text.get(i)).map(|range| gen4_strings(&rom[range.clone()])).unwrap_or_default()
    };
    let names = info.text.as_ref();
    let classes = strings(names.map(|t| t.trainer_classes));
    let trainer_names = strings(names.map(|t| t.trainer_names));
    let (wild_sets, maps) = map_names(view, info, &strings(names.map(|t| t.map_names)));

    let scripts = info.file("Scripts").and_then(|path| view.narc_members(path)).unwrap_or_default();
    let statics = info
        .statics
        .iter()
        .filter_map(|s| Some((s.name.clone(), read_u16(rom, script_position(&scripts, s.species[0], 2)?))))
        .collect();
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
        maps,
        areas: encounters::areas(view, info),
        starters: starters(view, info).unwrap_or_default(),
        statics,
        trainers,
    }
    .write(rom)
}

/// DPPt: in the starter overlay; HGSS: in the ARM9, as the randomizer finds them.
fn starters(view: NdsView, info: &Gen4RomInfo) -> Option<Vec<u16>> {
    let (data, table) = match info.starter_offset {
        Some(offset) => (view.overlay(info.starter_overlay).ok()?, offset),
        None => {
            let arm9 = view.arm9().ok()?.0;
            let table = find_unique(&arm9, &HGSS_STARTER_SUFFIX)?.checked_sub(13)?;
            (arm9, table)
        }
    };
    (table + 10 <= data.len()).then(|| (0..3).map(|i| read_u16(&data, table + i * 4)).collect())
}

/// Map names by wild encounter set (DPPt: `u16` at 14, HGSS: byte 0; all bits set means none)
/// and by map number.
fn map_names(view: NdsView, info: &Gen4RomInfo, names: &[String]) -> (HashMap<usize, String>, Vec<String>) {
    let mut wild_sets = HashMap::new();
    let mut maps = Vec::new();
    let count = info.file("MapTableFile").and_then(|path| view.file_by_path(path)).map(|id| view.file(id).len() / MAP_TABLE_ENTRY_SIZE);
    let (Some(table), Ok(count), Ok((arm9, _))) = (info.map_table, count, view.arm9()) else { return (wild_sets, maps) };
    for map in 0..count {
        let header = table + map * MAP_HEADER_SIZE;
        if header + MAP_HEADER_SIZE > arm9.len() {
            break;
        }
        let name_index = if info.map_name_index_size == 2 { read_u16(&arm9, header + MAP_NAME) as usize } else { arm9[header + MAP_NAME] as usize };
        let name = names.get(name_index).cloned().unwrap_or_default();
        let set = if info.kind == Gen4Kind::HeartGoldSoulSilver {
            Some(arm9[header] as usize).filter(|&s| s != 0xFF)
        } else {
            Some(read_u16(&arm9, header + DPPT_WILD_SET) as usize).filter(|&s| s != 0xFFFF)
        };
        if let Some(set) = set {
            wild_sets.insert(set, name.clone()); // the last map wins, as in UPR
        }
        maps.push(name);
    }
    (wild_sets, maps)
}
