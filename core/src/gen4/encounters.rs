//! Where Gen 4's wild species sit. Layouts from UPR-FVX (`Gen4RomHandler`, credited there to
//! magical's pokemon-encounters scripts).

use crate::bytes::{read_u16, read_u32};
use crate::nds::NdsView;
use crate::nds::spoiler_log::{Area, Place};
use crate::rom_registry::gen4::{Gen4Kind, Gen4RomInfo};
use crate::tables::{GRASS_RATES, Kind, SURFING_RATES, Slot, Table, Width};

use super::POKEMON_COUNT;

const DPPT_FILE_SIZE: usize = 424;
const DPPT_SEA_START: usize = 204;
const DPPT_SEA_SET_SIZE: usize = 44; // u32 rate, then 5 × (u32 levels, u32 species)
const HGSS_FILE_SIZE: usize = 196;
/// HGSS slots after the grass: surfing, Rock Smash, old, good and super rod.
const HGSS_SEA_SETS: [(Kind, usize, &str); 5] = [
    (Kind::Surfing, 5, "Surfing"),
    (Kind::RockSmash, 2, "Rock Smash"),
    (Kind::Fishing, 5, "Old Rod"),
    (Kind::Fishing, 5, "Good Rod"),
    (Kind::Fishing, 5, "Super Rod"),
];
/// No wild slot gets Unown, as in UPR: HGSS skips an Unown slot until a Ruins of Alph puzzle is
/// solved (pokeheartgold `encounter_check.c`), so the slot would give nothing.
const UNOWN: u16 = 201;
const TIMES_OF_DAY: [&str; 3] = ["morning", "day", "night"];
const CONTESTS: [&str; 4] = ["before the National Dex", "Tuesdays", "Thursdays", "Saturdays"];

pub fn areas(view: NdsView, info: &Gen4RomInfo) -> Result<Vec<Area>, String> {
    if info.kind == Gen4Kind::HeartGoldSoulSilver { hgss(view, info) } else { dppt(view, info) }
}

pub fn tables(view: NdsView, info: &Gen4RomInfo) -> Result<Vec<Table>, String> {
    Ok(areas(view, info)?.into_iter().map(|a| a.table).collect())
}

/// `levels`: where each slot's minimum and maximum level byte lie relative to its species.
fn area(kind: Kind, slots: Vec<Slot>, place: Place, label: &str, levels: Option<(isize, isize)>, rates: &'static [u8]) -> Area {
    let levels = levels.map_or_else(Vec::new, |(min, max)| {
        slots.iter().map(|s| (s.offset.saturating_add_signed(min), s.offset.saturating_add_signed(max))).collect()
    });
    Area { table: Table { banned: vec![UNOWN], kind, slots }, place, label: label.to_string(), levels, rates }
}

fn dppt(view: NdsView, info: &Gen4RomInfo) -> Result<Vec<Area>, String> {
    let rom = view.bytes;
    let slot = |offset| Slot { offset, width: Width::U32 };
    let valid = |offset| (1..=POKEMON_COUNT as u32).contains(&read_u32(rom, offset));
    let mut areas = Vec::new();
    for (index, member) in view.narc_members(info.file("WildPokemon")?)?.into_iter().enumerate() {
        if member.len() < DPPT_FILE_SIZE {
            continue;
        }
        let base = member.start;
        let place = Place::WildSet(index);
        if read_u32(rom, base) != 0 {
            // 12 × (u32 level, u32 species) after the grass rate
            let slots = (0..12).map(|i| slot(base + 8 + i * 8)).collect();
            areas.push(area(Kind::Grass, slots, place, "Grass/Cave", Some((-4, -4)), &GRASS_RATES));
            // swarm, day/night, radar and GBA-slot replacements; unused ones are 0
            let special: Vec<Slot> = (0..20)
                .map(|i| base + 100 + i * 4 + if i >= 10 { 24 } else { 0 })
                .filter(|&offset| valid(offset))
                .map(slot)
                .collect();
            if !special.is_empty() {
                areas.push(area(Kind::Special, special, place, "Swarm/Radar/GBA", None, &[]));
            }
        }
        // surfing, an unused set, then old, good and super rod; levels: max, then min
        for (set, label) in [(0, "Surfing"), (2, "Old Rod"), (3, "Good Rod"), (4, "Super Rod")] {
            let start = base + DPPT_SEA_START + set * DPPT_SEA_SET_SIZE;
            if read_u32(rom, start) != 0 {
                let (kind, rates): (_, &'static [u8]) = if set == 0 { (Kind::Surfing, &SURFING_RATES) } else { (Kind::Fishing, &[]) };
                let slots = (0..5).map(|j| slot(start + 8 + j * 8)).collect();
                areas.push(area(kind, slots, place, label, Some((-3, -4)), rates));
            }
        }
    }
    if let Ok(path) = info.file("ExtraEncounters") {
        let members = view.narc_members(path)?;
        // Feebas (member 0), honey trees, Trophy Garden (8) and the Great Marsh (9, 10): u32 species lists
        let honey = info.honey_trees.iter().enumerate().map(|(i, &tree)| (tree, 6, format!("Honey Tree Group {}", i + 1)));
        let lists = [(0, 1, "Mt. Coronet Feebas Tiles".to_string())]
            .into_iter()
            .chain(honey)
            .chain([(8, 16, "Trophy Garden Rotating Pokemon".to_string())])
            .chain([(9, 32, "Great Marsh Rotating Pokemon".to_string()), (10, 32, "Great Marsh Rotating Pokemon (National Dex)".to_string())]);
        for (index, count, label) in lists {
            let Some(member) = members.get(index) else { continue };
            let slots: Vec<Slot> = (0..count)
                .map(|i| member.start + i * 4)
                .filter(|&offset| offset + 4 <= member.end && valid(offset))
                .map(slot)
                .collect();
            if !slots.is_empty() {
                areas.push(area(Kind::Special, slots, Place::Elsewhere, &label, None, &[]));
            }
        }
    }
    Ok(areas)
}

fn hgss(view: NdsView, info: &Gen4RomInfo) -> Result<Vec<Area>, String> {
    let rom = view.bytes;
    let slot = |offset| Slot { offset, width: Width::U16 };
    // optional slots hold 0 when unused
    let used = |offsets: Vec<usize>| -> Vec<Slot> { offsets.into_iter().filter(|&o| read_u16(rom, o) != 0).map(slot).collect() };
    let mut areas = Vec::new();
    let special = |areas: &mut Vec<Area>, slots: Vec<Slot>, place, label: &str, levels| {
        if !slots.is_empty() {
            areas.push(area(Kind::Special, slots, place, label, levels, &[]));
        }
    };
    for (index, member) in view.narc_members(info.file("WildPokemon")?)?.into_iter().enumerate() {
        if member.len() < HGSS_FILE_SIZE {
            continue;
        }
        let base = member.start;
        let place = Place::WildSet(index);
        let rates = &rom[base..base + 6];
        if rates[0] != 0 {
            // morning, day and night species share the levels at 8..20
            for (time, name) in TIMES_OF_DAY.iter().enumerate() {
                let slots: Vec<Slot> = (0..12).map(|i| slot(base + 20 + time * 24 + i * 2)).collect();
                let mut grass = area(Kind::Grass, slots, place, &format!("Grass/Cave ({name})"), None, &GRASS_RATES);
                grass.levels = (0..12).map(|i| (base + 8 + i, base + 8 + i)).collect();
                areas.push(grass);
            }
        }
        special(&mut areas, used((0..4).map(|i| base + 92 + i * 2).collect()), place, "Hoenn/Sinnoh radio", None);
        let mut offset = base + 100;
        for (i, (kind, count, label)) in HGSS_SEA_SETS.into_iter().enumerate() {
            if rates[i + 1] != 0 {
                // 4 bytes per slot: min level, max level, u16 species
                let slots = (0..count).map(|j| slot(offset + j * 4 + 2)).collect();
                let set_rates: &'static [u8] = if kind == Kind::Surfing { &SURFING_RATES } else { &[] };
                areas.push(area(kind, slots, place, label, Some((-2, -1)), set_rates));
            }
            offset += count * 4;
        }
        // swarms, night-fishing replacement, fishing swarm
        special(&mut areas, used(vec![offset, offset + 2]), place, "Swarms", None);
        special(&mut areas, used(vec![offset + 4, offset + 6]), place, "Night fishing and fishing swarm", None);
    }
    for (index, member) in view.narc_members(info.file("HeadbuttPokemon")?)?.into_iter().enumerate() {
        // a 4-byte file has no trees; member 24 is an unused copy of Route 16
        if member.len() <= 4 || index == 24 {
            continue;
        }
        // (u16 species, min level, max level) per tree slot
        let offsets = (0..18).map(|i| member.start + 4 + i * 4).filter(|&o| o + 4 <= member.end).collect();
        special(&mut areas, used(offsets), Place::Map(index), "Headbutt", Some((2, 3)));
    }
    let contest = view.file_range(view.file_by_path(info.file("BCCWilds")?)?);
    for (block, name) in [0, 80, 160, 240].into_iter().zip(CONTESTS) {
        // Bug-Catching Contest: 8 bytes per slot, u16 species then min and max level
        let offsets = (0..10).map(|i| contest.start + block + i * 8).filter(|&o| o + 8 <= contest.end).collect();
        special(&mut areas, used(offsets), Place::Elsewhere, &format!("Bug Catching Contest ({name})"), Some((2, 3)));
    }
    Ok(areas)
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
        file[204..208].copy_from_slice(&surf_rate.to_le_bytes());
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

        // the log reads what it can; this ROM has no text, map table or trainers
        let log = crate::gen4::spoiler_log::spoiler_log(&rom.bytes, info, "test");
        assert!(log.contains("Encounter set 1\n  Grass/Cave: #100 20% Lv0, #101 20% Lv0"), "{log}");
        assert!(log.contains("TRAINERS\n  (not readable"), "{log}");
    }
}
