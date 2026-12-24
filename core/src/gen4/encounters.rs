//! Where Gen 4's wild species sit. Layouts from UPR-FVX (`Gen4RomHandler`, credited there to
//! magical's pokemon-encounters scripts).

use crate::nds::NdsView;
use crate::rom_registry::gen4::{Gen4Kind, Gen4RomInfo};
use crate::tables::{Kind, Slot, Table, Width};

use super::POKEMON_COUNT;

const DPPT_FILE_SIZE: usize = 424;
const DPPT_SEA_START: usize = 204;
const DPPT_SEA_SET_SIZE: usize = 44; // u32 rate, then 5 × (u32 levels, u32 species)
const HGSS_FILE_SIZE: usize = 196;
/// HGSS slots after the grass: surfing, Rock Smash, old, good and super rod.
const HGSS_SEA_SETS: [(Kind, usize); 5] =
    [(Kind::Surfing, 5), (Kind::RockSmash, 2), (Kind::Fishing, 5), (Kind::Fishing, 5), (Kind::Fishing, 5)];

fn u16_at(rom: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([rom[offset], rom[offset + 1]])
}

fn u32_at(rom: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(rom[offset..offset + 4].try_into().unwrap())
}

fn file(info: &Gen4RomInfo, key: &str) -> Result<String, String> {
    info.file(key).map(str::to_string).ok_or_else(|| format!("The ini has no {} file for {}.", key, info.name))
}

pub fn tables(view: NdsView, info: &Gen4RomInfo) -> Result<Vec<Table>, String> {
    if info.kind == Gen4Kind::HeartGoldSoulSilver { hgss(view, info) } else { dppt(view, info) }
}

fn dppt(view: NdsView, info: &Gen4RomInfo) -> Result<Vec<Table>, String> {
    let rom = view.bytes;
    let slot = |offset| Slot { offset, width: Width::U32 };
    let valid = |offset| (1..=POKEMON_COUNT as u32).contains(&u32_at(rom, offset));
    let mut tables = Vec::new();
    for member in view.narc_members(&file(info, "WildPokemon")?)? {
        if member.len() < DPPT_FILE_SIZE {
            continue;
        }
        let base = member.start;
        if u32_at(rom, base) != 0 {
            // 12 × (u32 level, u32 species) after the grass rate
            tables.push(Table { banned: None, kind: Kind::Grass, slots: (0..12).map(|i| slot(base + 8 + i * 8)).collect() });
            // swarm, day/night, radar and GBA-slot replacements; unused ones are 0
            let special: Vec<Slot> = (0..20)
                .map(|i| base + 100 + i * 4 + if i >= 10 { 24 } else { 0 })
                .filter(|&offset| valid(offset))
                .map(slot)
                .collect();
            if !special.is_empty() {
                tables.push(Table { banned: None, kind: Kind::Special, slots: special });
            }
        }
        // surfing, an unused set, then old, good and super rod
        for set in [0, 2, 3, 4] {
            let start = base + DPPT_SEA_START + set * DPPT_SEA_SET_SIZE;
            if u32_at(rom, start) != 0 {
                let kind = if set == 0 { Kind::Surfing } else { Kind::Fishing };
                tables.push(Table { banned: None, kind, slots: (0..5).map(|j| slot(start + 8 + j * 8)).collect() });
            }
        }
    }
    if let Some(path) = info.file("ExtraEncounters") {
        let members = view.narc_members(path)?;
        // Feebas (member 0), honey trees, Trophy Garden (8) and the Great Marsh (9, 10): u32 species lists
        let lists = [(0, 1)].into_iter().chain(info.honey_trees.iter().map(|&tree| (tree, 6))).chain([(8, 16), (9, 32), (10, 32)]);
        for (index, count) in lists {
            let Some(member) = members.get(index) else { continue };
            let slots: Vec<Slot> = (0..count)
                .map(|i| member.start + i * 4)
                .filter(|&offset| offset + 4 <= member.end && valid(offset))
                .map(slot)
                .collect();
            if !slots.is_empty() {
                tables.push(Table { banned: None, kind: Kind::Special, slots });
            }
        }
    }
    Ok(tables)
}

fn hgss(view: NdsView, info: &Gen4RomInfo) -> Result<Vec<Table>, String> {
    let rom = view.bytes;
    let slot = |offset| Slot { offset, width: Width::U16 };
    // optional slots hold 0 when unused
    let used = |offsets: Vec<usize>| -> Vec<Slot> { offsets.into_iter().filter(|&o| u16_at(rom, o) != 0).map(slot).collect() };
    let mut tables = Vec::new();
    let special = |tables: &mut Vec<Table>, slots: Vec<Slot>| {
        if !slots.is_empty() {
            tables.push(Table { banned: None, kind: Kind::Special, slots });
        }
    };
    for member in view.narc_members(&file(info, "WildPokemon")?)? {
        if member.len() < HGSS_FILE_SIZE {
            continue;
        }
        let base = member.start;
        let rates = &rom[base..base + 6];
        if rates[0] != 0 {
            // morning, day and night species share the levels at 8..20
            for time in 0..3 {
                tables.push(Table { banned: None, kind: Kind::Grass, slots: (0..12).map(|i| slot(base + 20 + time * 24 + i * 2)).collect() });
            }
        }
        special(&mut tables, used((0..4).map(|i| base + 92 + i * 2).collect())); // Hoenn/Sinnoh radio
        let mut offset = base + 100;
        for (i, (kind, count)) in HGSS_SEA_SETS.into_iter().enumerate() {
            if rates[i + 1] != 0 {
                // 4 bytes per slot: min level, max level, u16 species
                tables.push(Table { banned: None, kind, slots: (0..count).map(|j| slot(offset + j * 4 + 2)).collect() });
            }
            offset += count * 4;
        }
        // swarms, night-fishing replacement, fishing swarm
        special(&mut tables, used(vec![offset, offset + 2]));
        special(&mut tables, used(vec![offset + 4, offset + 6]));
    }
    for (index, member) in view.narc_members(&file(info, "HeadbuttPokemon")?)?.into_iter().enumerate() {
        // a 4-byte file has no trees; member 24 is an unused copy of Route 16
        if member.len() <= 4 || index == 24 {
            continue;
        }
        let offsets = (0..18).map(|i| member.start + 4 + i * 4).filter(|&o| o + 4 <= member.end).collect();
        special(&mut tables, used(offsets));
    }
    let contest = view.file_range(view.file_by_path(&file(info, "BCCWilds")?)?);
    for block in [0, 80, 160, 240] {
        // Bug-Catching Contest: before the National Dex, then Tuesday, Thursday, Saturday
        let offsets = (0..10).map(|i| contest.start + block + i * 8).filter(|&o| o + 8 <= contest.end).collect();
        special(&mut tables, used(offsets));
    }
    Ok(tables)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nds::{narc, test_rom::Builder, NdsRom};
    use crate::rom_registry::gen4::lookup_rom;

    fn dppt_file(grass_rate: u32, swarm: u32, surf_rate: u32) -> Vec<u8> {
        let mut file = vec![0u8; DPPT_FILE_SIZE];
        file[0..4].copy_from_slice(&grass_rate.to_le_bytes());
        for i in 0..12 {
            file[8 + i * 8..12 + i * 8].copy_from_slice(&(100 + i as u32).to_le_bytes());
        }
        file[100..104].copy_from_slice(&swarm.to_le_bytes());
        file[204 + 0..208].copy_from_slice(&surf_rate.to_le_bytes());
        file
    }

    #[test]
    fn dppt_lists_grass_used_specials_and_only_active_water_sets() {
        let info = lookup_rom("ADAE", 5).unwrap(); // Diamond (U)
        let mut builder = Builder::new();
        let encounters = narc::build(&[dppt_file(10, 0, 0), dppt_file(10, 25, 5), vec![0; 10]]);
        builder.files.push((info.file("WildPokemon").unwrap().to_string(), encounters));
        builder.files.push((info.file("ExtraEncounters").unwrap().to_string(), narc::build(&[])));
        let rom = NdsRom::new(builder.build()).unwrap();

        let tables = tables(rom.view(), info).unwrap();
        let kinds: Vec<Kind> = tables.iter().map(|t| t.kind).collect();
        assert_eq!(kinds, [Kind::Grass, Kind::Grass, Kind::Special, Kind::Surfing], "the short third file is skipped");
        assert_eq!(crate::tables::read_species(&rom.bytes, tables[0].slots[11]), 111);
        assert_eq!(tables[2].slots.len(), 1, "only the swarm slot that holds a species");
    }
}
