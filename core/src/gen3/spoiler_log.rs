//! A plain-text overview of a randomized ROM: starters, wild Pokémon per map, static encounters
//! and trainer teams, so a Nuzlocke run can be planned (or checked) without playing it.

use std::fmt::Write;

use crate::gen3::constants::START_ADDRESS;
use crate::bytes::read_u16;
use crate::gen3::starters::starter_offsets;
use crate::gen3::text::decode;
use crate::gen3::trainer_battles::{read_trainer_header, read_trainer_pokemon_slots};
use crate::gen3::wild_encounters::{WildPokemon, read_all_headers, read_info, read_wild_pokemon_slots};
use crate::rom_registry::RomInfo;

/// FRLG's map section IDs start after Hoenn's; its name table starts at this ID.
const FRLG_FIRST_MAP_SECTION: u8 = 0x58;
const MAP_SECTION_ID: usize = 0x14; // offset in a map header
const LAND_RATES: [u8; 12] = [20, 20, 10, 10, 10, 10, 5, 5, 4, 4, 1, 1];
const WATER_RATES: [u8; 5] = [60, 30, 5, 4, 1]; // surfing and Rock Smash
const FISHING_RODS: [(&str, usize, &[u8]); 3] =
    [("Old Rod", 0, &[70, 30]), ("Good Rod", 2, &[60, 20, 20]), ("Super Rod", 5, &[40, 40, 15, 4, 1])];

struct Names<'a> {
    rom: &'a [u8],
    info: &'a RomInfo,
    species_table: Option<usize>,
}

impl Names<'_> {
    fn species(&self, id: u16) -> String {
        let len = self.info.pokemon_name_length;
        match self.species_table {
            Some(table) => decode(self.rom, table + id as usize * len, len, self.info.is_japanese),
            None => format!("#{}", id),
        }
    }

    fn text(&self, offset: usize, max_len: usize) -> String {
        decode(self.rom, offset, max_len, self.info.is_japanese)
    }

    fn map(&self, group: u8, num: u8) -> String {
        let name = (|| {
            let group_table = pointer(self.rom, self.info.map_headers_offset as usize + group as usize * 4)?;
            let header = pointer(self.rom, group_table + num as usize * 4)?;
            let section = *self.rom.get(header + MAP_SECTION_ID)?;
            let labels = self.info.map_labels_offset as usize;
            let name = if self.info.is_frlg {
                pointer(self.rom, labels + section.checked_sub(FRLG_FIRST_MAP_SECTION)? as usize * 4)?
            } else {
                pointer(self.rom, labels + section as usize * 8 + 4)?
            };
            Some(self.text(name, 32))
        })();
        name.unwrap_or_else(|| format!("Map {}.{}", group, num))
    }
}

/// A GBA pointer read at `offset`, as a file offset, if it points into the ROM.
pub(crate) fn pointer(rom: &[u8], offset: usize) -> Option<usize> {
    let raw = u32::from_le_bytes(rom.get(offset..offset + 4)?.try_into().ok()?);
    let target = raw.checked_sub(START_ADDRESS)? as usize;
    (target < rom.len()).then_some(target)
}

/// The species name table: entry 0 is "?????" (all '?' but the terminator) in every language.
pub(crate) fn find_species_names(rom: &[u8], name_len: usize) -> Option<usize> {
    let mut placeholder = vec![0xAC; name_len - 1];
    placeholder.push(0xFF);
    rom.windows(name_len * 2)
        .position(|w| w[..name_len] == placeholder[..] && w[name_len] != 0xAC && w[name_len..].contains(&0xFF))
}

/// One line per species in an encounter table: summed chance and level range.
fn summarize(slots: &[WildPokemon], rates: &[u8], names: &Names) -> String {
    let mut rows: Vec<(u16, u32, u8, u8)> = Vec::new(); // species, chance, min level, max level
    for (slot, &rate) in slots.iter().zip(rates) {
        match rows.iter_mut().find(|row| row.0 == slot.species) {
            Some(row) => {
                row.1 += rate as u32;
                row.2 = row.2.min(slot.min_level);
                row.3 = row.3.max(slot.max_level);
            }
            None => rows.push((slot.species, rate as u32, slot.min_level, slot.max_level)),
        }
    }
    rows.sort_by_key(|row| std::cmp::Reverse(row.1)); // stable: equal chances keep their slot order
    let levels = |min: u8, max: u8| if min == max { format!("Lv{}", min) } else { format!("Lv{}-{}", min, max) };
    rows.iter()
        .map(|&(species, chance, min, max)| format!("{} {}% {}", names.species(species), chance, levels(min, max)))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn spoiler_log(rom: &[u8], info: &RomInfo, title: &str) -> String {
    let names = Names { rom, info, species_table: find_species_names(rom, info.pokemon_name_length) };
    let mut log = String::new();
    // writing into a String can't fail
    let _ = writeln!(log, "{}\n", title);

    let starters = starter_offsets(info.starter_pokemon_offset as usize, info.is_frlg);
    let starter_names: Vec<String> = starters.iter().map(|&o| names.species(read_u16(rom, o))).collect();
    let _ = writeln!(log, "STARTERS\n  {}\n", starter_names.join(", "));

    let _ = writeln!(log, "WILD POKÉMON");
    let mut seen_maps: Vec<String> = Vec::new();
    for header in read_all_headers(rom, info.wild_pokemon_table_offset as usize) {
        let mut name = names.map(header.map_group, header.map_num);
        let floors = seen_maps.iter().filter(|seen| **seen == name).count();
        seen_maps.push(name.clone());
        if floors > 0 {
            name = format!("{} ({})", name, floors + 1); // caves list several maps under one name
        }
        let _ = writeln!(log, "{}", name);
        let [land, water, rock_smash, fishing] = header.encounter_types().map(|(info_offset, count)| {
            info_offset.map(|o| read_wild_pokemon_slots(rom, read_info(rom, o as usize).wild_pokemon_offset as usize, count))
        });
        for (label, slots, rates) in
            [("Grass", &land, &LAND_RATES[..]), ("Surfing", &water, &WATER_RATES[..]), ("Rock Smash", &rock_smash, &WATER_RATES[..])]
        {
            if let Some(slots) = slots {
                let _ = writeln!(log, "  {}: {}", label, summarize(slots, rates, &names));
            }
        }
        if let Some(slots) = &fishing {
            for (rod, first, rates) in FISHING_RODS {
                let _ = writeln!(log, "  {}: {}", rod, summarize(&slots[first..first + rates.len()], rates, &names));
            }
        }
    }

    let _ = writeln!(log, "\nSTATIC ENCOUNTERS");
    for encounter in &info.static_encounters {
        if let Some(&offset) = encounter.species_offsets.first() {
            let _ = writeln!(log, "  {}: {}", encounter.name, names.species(read_u16(rom, offset)));
        }
    }

    let _ = writeln!(log, "\nTRAINERS");
    let entry_size = info.trainer_entry_size as usize;
    let class_len = info.trainer_class_name_length;
    for i in 0..info.trainer_count as usize {
        let offset = info.trainer_data_offset as usize + i * entry_size;
        let header = read_trainer_header(rom, offset, entry_size);
        if header.num_pokemon == 0 {
            continue;
        }
        let class = names.text(info.trainer_class_names_offset as usize + rom[offset + 1] as usize * class_len, class_len);
        let name = names.text(offset + 4, info.trainer_name_length);
        let step = if header.poke_data_type & 1 != 0 { 16 } else { 8 };
        let team: Vec<String> = read_trainer_pokemon_slots(rom, header.pokemon_offset, header.num_pokemon as usize, step)
            .iter()
            .map(|mon| format!("{} Lv{}", names.species(mon.species), mon.level))
            .collect();
        let _ = writeln!(log, "  {} {}: {}", class, name, team.join(", "));
    }
    if let Some(steven) = info.mossdeep_steven_offset {
        let steven = steven as usize;
        let team: Vec<String> = (0..3)
            .map(|i| format!("{} Lv{}", names.species(read_u16(rom, steven + i * 20)), rom[steven + i * 20 + 3]))
            .collect();
        let _ = writeln!(log, "  STEVEN (Mossdeep multi battle, your partner): {}", team.join(", "));
    }
    log
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_species_names_after_the_placeholder_entry() {
        let mut rom = vec![0xACu8; 3]; // a stray "???" that must not count
        rom.extend_from_slice(&[0xAC, 0xAC, 0xAC, 0xFF]); // entry 0 with name length 4
        rom.extend_from_slice(&[0xBC, 0xBB, 0xFF, 0x00]); // entry 1: "BA"
        assert_eq!(find_species_names(&rom, 4), Some(3));
    }

    #[test]
    #[ignore = "requires local Emerald (U) and Sapphire (U) ROM files that are not checked into the repo"]
    fn real_logs_name_maps_species_and_trainers() {
        for file in [crate::EMERALD_U, "Pokemon - Sapphire Version (USA).gba"] {
            let rom = crate::read_test_rom(file);
            let info = crate::rom_registry::lookup_rom(crc32fast::hash(&rom)).unwrap();
            let log = spoiler_log(&rom, info, "vanilla");

            assert!(log.contains("ROUTE 101\n  Grass: "), "{}: Route 101 missing", file);
            assert!(log.contains("ZIGZAGOON"), "{}: no vanilla species names", file);
            assert!(log.contains("STARTERS\n  TREECKO, TORCHIC, MUDKIP"), "{}: starters", file);
            assert!(log.contains("YOUNGSTER CALVIN: "), "{}: trainer names", file);
            assert!(!log.contains("Map "), "{}: every map must have a name", file);
        }
    }
}
