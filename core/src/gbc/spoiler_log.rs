//! The spoiler log for Gen 1 and 2: starters, wild Pokémon per map, static encounters, Game
//! Corner prizes and trainer teams, with names read from the ROM (UPR-FVX's lookups).

use std::fmt::Write;

use super::text::Charset;
use super::{Area, TEXT_END, read_pointer, trainers, wild_areas};
use crate::rom_registry::gbc::GbcRomInfo;

/// Gen 1's first maps (towns and routes) have a name entry each; later entries name map ranges.
const GEN1_OUTSIDE_MAPS: usize = 0x25;
const GEN2_MAP_HEADER_SIZE: usize = 9;
const GEN2_LANDMARK: usize = 5; // in a map header
const MAX_NAME: usize = 32;

/// Gen 1: group 0 and the map ID; Gen 2: map group and number.
type MapId = (u8, u8);

struct Names<'a> {
    rom: &'a [u8],
    info: &'a GbcRomInfo,
    chars: Charset,
}

impl Names<'_> {
    fn text(&self, offset: usize) -> String {
        self.chars.decode(self.rom, offset, MAX_NAME)
    }

    /// Gen 1 names are in internal index order, Gen 2 names in Pokédex order: both start at 1.
    fn species(&self, id: u8) -> String {
        let len = self.info.pokemon_name_length;
        let name = (id > 0).then(|| self.chars.decode(self.rom, self.info.pokemon_names + (id as usize - 1) * len, len));
        name.filter(|n| !n.is_empty()).unwrap_or_else(|| format!("#{id}"))
    }

    fn species_at(&self, offset: usize) -> String {
        self.rom.get(offset).map_or_else(|| "?".to_string(), |&id| self.species(id))
    }

    fn map(&self, (group, number): MapId) -> String {
        let name = if self.info.generation == 1 { self.gen1_map(number as usize) } else { self.gen2_map(group, number) };
        name.filter(|n| !n.is_empty()).unwrap_or_else(|| format!("Map {group}.{number}"))
    }

    /// Outside maps: (position, name pointer) each; then (end of range, position, name pointer)
    /// per range of inside maps, ended by 0xFF.
    fn gen1_map(&self, map: usize) -> Option<String> {
        let table = self.info.map_names;
        let name = if map < GEN1_OUTSIDE_MAPS {
            read_pointer(self.rom, table + map * 3 + 1).ok()?
        } else {
            let mut entry = table + GEN1_OUTSIDE_MAPS * 3;
            loop {
                match *self.rom.get(entry)? {
                    0xFF => return None,
                    end if map < end as usize => break read_pointer(self.rom, entry + 2).ok()?,
                    _ => entry += 4,
                }
            }
        };
        Some(self.text(name))
    }

    /// Map groups and numbers start at 1; the map header names a landmark, which has the name.
    fn gen2_map(&self, group: u8, number: u8) -> Option<String> {
        let maps = read_pointer(self.rom, self.info.map_headers + (group as usize).checked_sub(1)? * 2).ok()?;
        let header = maps + (number as usize).checked_sub(1)? * GEN2_MAP_HEADER_SIZE;
        let landmark = *self.rom.get(header + GEN2_LANDMARK)? as usize;
        if landmark >= self.info.landmark_count {
            return None;
        }
        Some(self.text(read_pointer(self.rom, self.info.landmarks + landmark * 4 + 2).ok()?))
    }

    fn trainer_class(&self, class: usize) -> String {
        let mut pos = self.info.trainer_class_names;
        for _ in 0..class {
            match self.rom.get(pos..).and_then(|rest| rest.iter().position(|&c| c == TEXT_END)) {
                Some(end) => pos += end + 1,
                None => return format!("Class {}", class + 1),
            }
        }
        self.text(pos)
    }
}

/// One entry per species: summed chance (where the slots have fixed rates) and level range.
fn summarize(rom: &[u8], area: &Area, names: &Names) -> String {
    let mut rows: Vec<(u8, u32, u8, u8)> = Vec::new(); // species, chance, min level, max level
    for (i, slot) in area.table.slots.iter().enumerate() {
        let (Some(&species), Some(&level)) = (rom.get(slot.offset), slot.offset.checked_add_signed(area.level).and_then(|o| rom.get(o)))
        else {
            continue;
        };
        let rate = area.rates.get(i).copied().unwrap_or(0) as u32;
        match rows.iter_mut().find(|row| row.0 == species) {
            Some(row) => {
                row.1 += rate;
                row.2 = row.2.min(level);
                row.3 = row.3.max(level);
            }
            None => rows.push((species, rate, level, level)),
        }
    }
    rows.sort_by_key(|row| std::cmp::Reverse(row.1)); // stable: equal chances keep their slot order
    rows.iter()
        .map(|&(species, chance, min, max)| {
            let chance = if area.rates.is_empty() { String::new() } else { format!(" {chance}%") };
            let levels = if min == max { format!("Lv{min}") } else { format!("Lv{min}-{max}") };
            format!("{}{} {}", names.species(species), chance, levels)
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn spoiler_log(rom: &[u8], info: &GbcRomInfo, title: &str) -> String {
    let names = Names { rom, info, chars: Charset::new(info.text_table.as_deref()) };
    let mut log = String::new();
    // writing into a String can't fail
    let _ = writeln!(log, "{}\n", title);

    let starters = if info.is_yellow { &info.starters[..1] } else { &info.starters[..] };
    let starter_names: Vec<String> = starters.iter().filter_map(|offsets| Some(names.species_at(*offsets.first()?))).collect();
    let _ = writeln!(log, "STARTERS\n  {}\n", starter_names.join(", "));

    let _ = writeln!(log, "WILD POKÉMON");
    match wild_areas(rom, info) {
        Ok(areas) => {
            // areas of the same maps under one heading (Gen 2 lists surfing apart from grass)
            let mut groups: Vec<(&[MapId], Vec<String>)> = Vec::new();
            for area in &areas {
                let line = format!("  {}: {}", area.label, summarize(rom, area, &names));
                match groups.iter_mut().find(|(maps, _)| *maps == &area.maps[..]) {
                    Some((_, lines)) => lines.push(line),
                    None => groups.push((&area.maps, vec![line])),
                }
            }
            let mut headings: Vec<String> = Vec::new();
            for (maps, lines) in groups {
                let mut heading = if maps.is_empty() {
                    "Fishing, trees and contests".to_string()
                } else {
                    maps.iter().map(|&m| names.map(m)).collect::<Vec<_>>().join(", ")
                };
                let floors = headings.iter().filter(|seen| **seen == heading).count();
                headings.push(heading.clone());
                if floors > 0 {
                    heading = format!("{} ({})", heading, floors + 1); // caves list several maps under one name
                }
                let _ = writeln!(log, "{}\n{}", heading, lines.join("\n"));
            }
        }
        Err(e) => {
            let _ = writeln!(log, "  (not readable: {e})");
        }
    }

    let _ = writeln!(log, "\nSTATIC ENCOUNTERS");
    for (name, offsets) in &info.statics {
        let _ = writeln!(log, "  {}: {}", name, names.species_at(offsets[0]));
    }
    if !info.game_corner.is_empty() {
        let prizes: Vec<String> = info.game_corner.iter().map(|offsets| names.species_at(offsets[0])).collect();
        let _ = writeln!(log, "\nGAME CORNER PRIZES\n  {}", prizes.join(", "));
    }

    let _ = writeln!(log, "\nTRAINERS");
    match trainers(rom, info) {
        Ok(trainers) => {
            for trainer in trainers {
                let mut name = names.trainer_class(trainer.class);
                if let Some(own) = trainer.name {
                    name = format!("{} {}", name, names.text(own));
                }
                let team: Vec<String> =
                    trainer.team.iter().map(|&(level, species)| format!("{} Lv{}", names.species_at(species), rom[level])).collect();
                let _ = writeln!(log, "  {}: {}", name, team.join(", "));
            }
        }
        Err(e) => {
            let _ = writeln!(log, "  (not readable: {e})");
        }
    }
    log
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rom_registry::gbc::lookup_rom;

    fn info(title_at: usize, title: &[u8]) -> &'static GbcRomInfo {
        let mut header = vec![0u8; 0x150];
        header[title_at..title_at + title.len()].copy_from_slice(title);
        header[0x14A] = 1;
        lookup_rom(&header).unwrap()
    }

    /// "ROUTE 1" in the English tables.
    const ROUTE_1: [u8; 8] = [0x91, 0x8E, 0x94, 0x93, 0x84, 0x7F, 0xF7, TEXT_END];

    #[test]
    fn gen1_maps_are_named_one_by_one_then_by_range() {
        let info = info(0x134, b"POKEMON RED");
        let mut rom = vec![0u8; 0x80000];
        let table = info.map_names;
        let bank = table / 0x4000 * 0x4000;
        let name = table + 0x400;
        rom[name..name + 8].copy_from_slice(&ROUTE_1);
        let pointer = ((name - bank) % 0x4000 + 0x4000) as u16;
        rom[table + 12 * 3 + 1..table + 12 * 3 + 3].copy_from_slice(&pointer.to_le_bytes()); // map 12
        let ranges = table + GEN1_OUTSIDE_MAPS * 3;
        rom[ranges..ranges + 4].copy_from_slice(&[0x30, 0, pointer as u8, (pointer >> 8) as u8]);
        rom[ranges + 4] = 0xFF;
        let names = Names { rom: &rom, info, chars: Charset::new(info.text_table.as_deref()) };
        assert_eq!(names.map((0, 12)), "ROUTE 1");
        assert_eq!(names.map((0, 0x2F)), "ROUTE 1", "an inside map in the first range");
        assert_eq!(names.map((0, 0x30)), "Map 0.48", "past the last range");
    }

    #[test]
    fn a_log_of_unreadable_data_still_lists_every_part() {
        // a Crystal ROM full of zeros: nothing has a name, nothing may panic
        let info = info(0x13F, b"BYTE");
        let rom = vec![0u8; 0x200000];
        let log = spoiler_log(&rom, info, "zeros");
        for part in ["STARTERS", "WILD POKÉMON", "STATIC ENCOUNTERS", "GAME CORNER PRIZES", "TRAINERS"] {
            assert!(log.contains(part), "{part} missing:\n{log}");
        }
        assert!(log.contains("Lapras: #0"), "static names come from the ini");
    }
}
