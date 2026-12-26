//! The Pokédex area pages: one NARC member per species (and time of day), listing the region
//! map indices where it can be found. They are precomputed, so after wild randomization they are
//! rebuilt from the new wild data (UPR-FVX `updatePokedexAreaDataDPPt`/`HGSS`, format by Ganix).
//! Cosmetic: anything unexpected leaves the vanilla pages.

use std::collections::BTreeSet;

use crate::bytes::{read_u16, read_u32};
use crate::nds::{NdsRom, NdsView};
use crate::rom_registry::gen4::{Gen4Kind, Gen4RomInfo};

use super::POKEMON_COUNT;

/// Members per time of day in each block (`pokedexAreaDataSize`).
const BLOCK_SIZE: usize = 495;
/// Morning, day, night.
const TIMES: usize = 3;
const ALL_TIMES: [usize; 3] = [0, 1, 2];

/// Region map index per wild set file, or -1 (UPR-FVX `Gen4Constants`, with its comments).
#[rustfmt::skip]
const DPPT_OVERWORLD: [i8; 183] = [
    1,  2,  3,  4,  5, -1, -1,  6, -1,  7, // 0-9 (cities, pkmn league, wind/ironworks)
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 10-19 (all mt coronet)
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 20-29 (mt coronet, great marsh, solaceon ruins)
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 30-39 (all solaceon ruins)
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 40-49 (solaceon ruins/v.road)
    -1, -1, -1, -1, -1, -1,  8, -1, -1, -1, // 50-59 (v.road, stark mountain outer then inner, sendoff spring)
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 60-69 (unknown, turnback cave)
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 70-79 (all turnback cave)
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 80-89 (all unknown)
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 90-99 (all unknown)
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 100-109 (unknown, snowpoint temple)
    -1, -1, -1, -1, -1, -1, -1, -1,  9, -1, // 110-119 (various dungeons, iron island outer/inner)
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 120-129 (rest of iron island inner, old chateau)
    -1, -1, -1, -1, -1, -1, -1, -1, 10, 11, // 130-139 (old chateau, inner lakes, lakefronts)
    12, 13, 14, 15, 16, 17, 18, 19, 20, 21, // 140-149 (first few routes)
    22, -1, -1, -1, -1, -1, 23, 24, 25, 26, // 150-159 (route 209 + lost tower, more routes)
    27, 28, 29, 30, 31, 32, 33, 34, 35, 36, // 160-169 (routes; 220 is skipped until later)
    37, 38, 39, 40, 41, 42, 43, 44, 45, 46, // 170-179 (last few land routes, towns, resort area, first sea route)
    47, 48, 49,                             // 180-182 (other sea routes)
];
#[rustfmt::skip]
const DPPT_DUNGEON: [i8; 183] = [
    -1, -1, -1, -1, -1,  1,  1, -1,  2, -1, // 0-9 (cities, pkmn league, wind/ironworks, mine/forest)
     3,  3,  3,  3,  3,  3,  3,  3,  3,  3, // 10-19 (all mt coronet)
     3,  3,  3,  4,  4,  4,  4,  4,  4,  5, // 20-29 (mt coronet, great marsh, solaceon ruins)
     5,  5,  5,  5,  5,  5,  5,  5,  5,  5, // 30-39 (all solaceon ruins)
     5,  5,  5,  5,  5,  5,  5,  6,  6,  6, // 40-49 (solaceon ruins/v.road)
     6,  6,  6,  7,  8,  8, -1,  9,  9, 10, // 50-59 (v.road, stark mountain outer then inner, sendoff spring)
    -1, -1, -1, 10, 10, 10, 10, 10, 10, 10, // 60-69 (unknown, turnback cave)
    10, 10, 10, 10, 10, 10, 10, 10, 10, 10, // 70-79 (all turnback cave)
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 80-89 (all unknown)
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 90-99 (all unknown)
    -1, -1, -1, -1, -1, -1, 11, 11, 11, 11, // 100-109 (unknown, snowpoint temple)
    11, 11, 12, 12, 13, 13, 13, 14, -1, 15, // 110-119 (various dungeons, iron island outer/inner)
    15, 15, 15, 15, 15, 16, 16, 16, 16, 16, // 120-129 (rest of iron island inner, old chateau)
    16, 16, 16, 16, 17, 17, 18, 19, -1, -1, // 130-139 (old chateau, inner lakes, lakefronts)
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 140-149 (first few routes)
    -1, 20, 20, 20, 20, 20, -1, -1, -1, -1, // 150-159 (route 209 + lost tower, more routes)
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 160-169 (routes; 220 is skipped until later)
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 170-179 (last few land routes, towns, resort area, first sea route)
    -1, -1, -1,                             // 180-182 (other sea routes)
];
#[rustfmt::skip]
const HGSS_OVERWORLD: [i8; 142] = [
     1,  2,  3,  4,  5,  6, -1, -1,  7, -1, // 0-9 (first few cities/routes, sprout tower + alph)
    -1, -1, -1, -1, -1, -1, -1,  8, -1, -1, // 10-19 (more alph, union cave, r33, slowpoke)
    -1,  9, 10, -1, -1, 11, 12, 13, -1, -1, // 20-29 (ilex, routes, natpark, routes, burned)
    -1, -1, -1, -1, -1, -1, -1, -1, 14, 15, // 30-39 (bell tower, routes)
    16, 17, 18, -1, -1, -1, -1, -1, -1, -1, // 40-49 (olivine, routes, whirl islands, missing slots)
    -1, 19, 20, -1, -1, -1, -1, 21, 22, 23, // 50-59 (missing, cianwood, routes, mortar)
    -1, -1, -1, -1, -1, 24, -1, 25, 26, -1, // 60-69 (ice path, missing, blackthorn, dragons, routes, dark)
    -1, 27, -1, -1, -1, -1, -1, -1, -1, -1, // 70-79 (dark, route 47, moon, seafoam, silver cave)
    -1, -1, -1, -1, -1, 28, -1, -1, -1, -1, // 80-89 (more silver cave, cliff stuff, random bell tower)
    -1, -1, 29, 30, 31, 32, 33, 34, 35, 36, // 90-99 (missing, saf zone, kanto routes/cities)
    37, 38, 39, 40, 41, 42, -1, -1, -1, -1, // 100-109 (more cities, some routes, more moon, RT)
    -1, 43, 44, 45, 46, 47, 48, 49, 50, 51, // 110-119 (vroad, routes 1-9)
    52, 53, 54, 55, 56, 57, 58, 59, 60, 61, // 120-129 (routes 10-21)
    62, 63, -1, -1, -1, -1, 64, -1, -1, -1, // 130-139 (last 2 routes, tohjo, DC, VR, route 2 north, VF, CC)
    -1, -1,                                 // 140-141 (cerulean cave)
];
#[rustfmt::skip]
const HGSS_DUNGEON: [i8; 142] = [
    -1, -1, -1, -1, -1, -1,  1,  1, -1,  2, // 0-9 (first few cities/routes, sprout tower + alph)
     2,  2,  2,  2,  3,  3,  3, -1,  4,  4, // 10-19 (more alph, union cave, r33, slowpoke)
     5, -1, -1,  6, -1, -1, -1, -1,  7,  7, // 20-29 (ilex, routes, natpark, routes, burned)
     8,  8,  8,  8,  8,  8,  8,  8, -1, -1, // 30-39 (bell tower, routes)
    -1, -1, -1,  9,  9, -1,  9, -1,  9, -1, // 40-49 (olivine, routes, whirl islands, missing slots)
    -1, -1, -1, 10, 10, 10, 10, -1, -1, -1, // 50-59 (missing, cianwood, routes, mortar)
    11, 11, 11, 11, -1, -1, 12, -1, -1, 13, // 60-69 (ice path, missing, blackthorn, dragons, routes, dark)
    13, -1, 14, 14, 15, 15, 15, 15, 15, 16, // 70-79 (dark, route 47, moon, seafoam, silver cave)
    16, 16, 17, 18,  8, -1, 16, 16, 16, 16, // 80-89 (more silver cave, cliff stuff, random bell tower)
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 90-99 (missing, saf zone, kanto routes/cities)
    -1, -1, -1, -1, -1, -1, 14, 14, 20, 20, // 100-109 (more cities, some routes, more moon, RT)
    21, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 110-119 (vroad, routes 1-9)
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 120-129 (routes 10-21)
    -1, -1, 22, 23, 21, 21, -1, 24, -1, 25, // 130-139 (last 2 routes, tohjo, DC, VR, route 2 north, VF, CC)
    25, 25,                                 // 140-141 (cerulean cave)
];
/// Per headbutt area, in NARC order without the empty ones.
#[rustfmt::skip]
const HGSS_HEADBUTT_OVERWORLD: [i8; 59] = [
    43, 44, 45, 46, 47, 48, 49, 50, 53, 29, // Routes 1-12, skipping 9 and 10
    54, 55, 56, 59, 61, 63, 40, 41, 42,  2, // Routes 13-15, Route 18, Route 22, Routes 25-29
     4,  5,  7,  8,  9, 10, 11, 12, 14, 15, // Routes 30-39
    20, 21, 23, 25, 26, 32, 33, 65, 34, 35, // Routes 42-46, first five Kanto cities
    36, 37,  1,  3,  6, 66, 13, 22, 28, 60, // Remaining Kanto cities, Johto cities, Lake of Rage, Mt Silver, Route 21
    -1, -1, -1, 27, 39, 67, 64, 57, -1,     // National Park, Ilex/Viridian Forest, Routes 47-48, Safari Zone Gate, Routes 2 (north) and 16, Mt Silver Cave
];
#[rustfmt::skip]
const HGSS_HEADBUTT_DUNGEON: [i8; 59] = [
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
     6,  5, 24, -1, -1, -1, -1, -1, 16,
];
const DPPT_MT_CORONET: u32 = 3;
const DPPT_GREAT_MARSH: u32 = 4;
const DPPT_TROPHY_GARDEN: u32 = 14;
const DPPT_FLOAROMA_MEADOW: u32 = 21;
const DPPT_HONEY_TREE_ROUTES: [u32; 20] = [6, 7, 17, 18, 19, 20, 21, 22, 23, 24, 26, 27, 28, 29, 30, 31, 34, 36, 37, 50];
/// DPPt special lists: before and after the National Dex.
const PRE: usize = 0;
const POST: usize = 1;
/// HGSS rods at night: this slot takes the night-fishing species (good rod, super rod).
const HGSS_NIGHT_SLOT: [usize; 2] = [3, 1];

type Places = BTreeSet<u32>;

/// The pages for one region kind (overworld or dungeon): per species and time of day, plus the
/// special lists (one in HGSS, before and after the National Dex in DPPt).
struct Pages {
    timed: Vec<[Places; TIMES]>,
    special: Vec<Vec<Places>>,
}

impl Pages {
    fn new(special_lists: usize) -> Pages {
        let species = POKEMON_COUNT as usize + 1;
        Pages { timed: vec![Default::default(); species], special: vec![vec![Places::new(); species]; special_lists] }
    }

    fn add(&mut self, species: u32, times: &[usize], map: u32) {
        if let Some(entry) = self.timed.get_mut(species as usize).filter(|_| species != 0) {
            for &time in times {
                entry[time].insert(map);
            }
        }
    }

    fn add_special(&mut self, list: usize, species: u32, map: u32) {
        if let Some(entry) = self.special.get_mut(list).and_then(|l| l.get_mut(species as usize)).filter(|_| species != 0) {
            entry.insert(map);
        }
    }
}

/// The overworld or dungeon pages a wild set belongs to, and its map index there.
fn region<'a>(file: usize, overworld: &[i8], dungeon: &[i8], pages: &'a mut [Pages; 2]) -> Option<(&'a mut Pages, u32)> {
    let [ow, dun] = pages;
    match (overworld.get(file).copied()?, dungeon.get(file).copied()?) {
        (map, _) if map >= 0 => Some((ow, map as u32)),
        (_, map) if map >= 0 => Some((dun, map as u32)),
        _ => None,
    }
}

/// Rebuilds the area pages from the wild data in `nds`.
pub fn update(nds: &mut NdsRom, info: &Gen4RomInfo) -> Option<()> {
    let indices = info.dex_areas.as_ref()?;
    let view = nds.view();
    let pages = if info.kind == Gen4Kind::HeartGoldSoulSilver { hgss(view, info)? } else { dppt(view, info)? };
    let file = |places: &Places| {
        let mut data: Vec<u8> = places.iter().flat_map(|map| map.to_le_bytes()).collect();
        data.extend_from_slice(&[0; 4]);
        data
    };
    let [overworld, dungeon] = &pages;
    nds.edit_narc(info.file("PokedexAreaData").ok()?, |members| {
        for (region, start, specials) in [(overworld, indices.overworld, &indices.overworld_special), (dungeon, indices.dungeon, &indices.dungeon_special)] {
            for species in 1..=POKEMON_COUNT as usize {
                for time in 0..TIMES {
                    *members.get_mut(start + species + time * BLOCK_SIZE)? = file(&region.timed[species][time]);
                }
                for (list, &special_start) in specials.iter().enumerate() {
                    *members.get_mut(special_start + species)? = file(region.special.get(list)?.get(species)?);
                }
            }
        }
        Some(())
    })
}

fn dppt(view: NdsView, info: &Gen4RomInfo) -> Option<[Pages; 2]> {
    let rom = view.bytes;
    let mut pages = [Pages::new(2), Pages::new(2)];
    let wild = view.narc_members(info.file("WildPokemon").ok()?).ok()?;
    if wild.len() > DPPT_OVERWORLD.len() {
        return None;
    }
    for (file, member) in wild.into_iter().enumerate() {
        let Some((region, map)) = region(file, &DPPT_OVERWORLD, &DPPT_DUNGEON, &mut pages) else { continue };
        let base = member.start;
        if member.len() < 424 {
            continue;
        }
        if read_u32(rom, base) != 0 {
            // slots 2 and 3 are morning only; day and night have their own species for them
            for slot in 0..12 {
                let times: &[usize] = if slot == 2 || slot == 3 { &[0] } else { &ALL_TIMES };
                region.add(read_u32(rom, base + 8 + slot * 8), times, map);
            }
            for i in 0..4 {
                region.add(read_u32(rom, base + 108 + 4 * i), &[if i > 1 { 2 } else { 1 }], map);
            }
            // of swarm, radar and GBA slots only the Poké Radar shows, after the National Dex
            for i in 6..10 {
                region.add_special(POST, read_u32(rom, base + 100 + i * 4), map);
            }
        }
        // surfing, then the rods (set 1 is unused)
        for set in [0, 2, 3, 4] {
            let start = base + 204 + set * 44;
            if read_u32(rom, start) != 0 {
                for j in 0..5 {
                    region.add(read_u32(rom, start + 8 + j * 8), &ALL_TIMES, map);
                }
            }
        }
    }
    let extra = view.narc_members(info.file("ExtraEncounters").ok()?).ok()?;
    let species = |member: usize, count: usize| -> Vec<u32> {
        extra.get(member).map_or_else(Vec::new, |m| (0..count).map(|i| m.start + i * 4).filter(|&o| o + 4 <= m.end).map(|o| read_u32(rom, o)).collect())
    };
    let [overworld, dungeon] = &mut pages;
    for s in species(0, 1) {
        dungeon.add_special(PRE, s, DPPT_MT_CORONET);
        dungeon.add_special(POST, s, DPPT_MT_CORONET);
    }
    // the first two honey tree groups; the third is Munchlax's
    for &tree in info.honey_trees.iter().take(2) {
        for s in species(tree, 6) {
            for list in [PRE, POST] {
                dungeon.add_special(list, s, DPPT_FLOAROMA_MEADOW);
                for &route in &DPPT_HONEY_TREE_ROUTES {
                    overworld.add_special(list, s, route);
                }
            }
        }
    }
    for s in species(8, 16) {
        dungeon.add_special(POST, s, DPPT_TROPHY_GARDEN);
    }
    for (member, list) in [(9, POST), (10, PRE)] {
        for s in species(member, 32) {
            dungeon.add_special(list, s, DPPT_GREAT_MARSH);
        }
    }
    Some(pages)
}

fn hgss(view: NdsView, info: &Gen4RomInfo) -> Option<[Pages; 2]> {
    let rom = view.bytes;
    let mut pages = [Pages::new(1), Pages::new(1)];
    let wild = view.narc_members(info.file("WildPokemon").ok()?).ok()?;
    if wild.len() > HGSS_OVERWORLD.len() {
        return None;
    }
    let species = |offset: usize| read_u16(rom, offset) as u32;
    for (file, member) in wild.into_iter().enumerate() {
        let Some((region, map)) = region(file, &HGSS_OVERWORLD, &HGSS_DUNGEON, &mut pages) else { continue };
        if member.len() < 196 {
            continue;
        }
        let base = member.start;
        let rates = &rom[base..base + 6];
        if rates[0] != 0 {
            for time in 0..TIMES {
                for slot in 0..12 {
                    region.add(species(base + 20 + time * 24 + slot * 2), &[time], map);
                }
            }
        }
        // Hoenn and Sinnoh radio
        for i in 0..4 {
            region.add_special(0, species(base + 92 + i * 2), map);
        }
        // surfing, Rock Smash, old rod: 4 bytes per slot, species at +2
        let mut offset = base + 100;
        for (set, count) in [(1, 5), (2, 2), (3, 5)] {
            if rates[set] != 0 {
                for j in 0..count {
                    region.add(species(offset + j * 4 + 2), &ALL_TIMES, map);
                }
            }
            offset += count * 4;
        }
        let night = species(base + 192);
        for (rod, night_slot) in HGSS_NIGHT_SLOT.into_iter().enumerate() {
            if rates[4 + rod] != 0 {
                let start = offset + rod * 20;
                for j in 0..5 {
                    let s = species(start + j * 4 + 2);
                    region.add(s, &[0, 1], map);
                    region.add(if j == night_slot && night != 0 { night } else { s }, &[2], map);
                }
            }
        }
    }
    // headbutt trees, in NARC order without empty files and the unused member 24
    let headbutt = view.narc_members(info.file("HeadbuttPokemon").ok()?).ok()?;
    let areas = headbutt.into_iter().enumerate().filter_map(|(index, member)| {
        let trees: Vec<u32> = (0..18).map(|i| member.start + 4 + i * 4).filter(|&o| o + 4 <= member.end).map(species).filter(|&s| s != 0).collect();
        (member.len() > 4 && index != 24 && !trees.is_empty()).then_some(trees)
    });
    let [overworld, dungeon] = &mut pages;
    for (i, trees) in areas.enumerate() {
        let (Some(&ow), Some(&dun)) = (HGSS_HEADBUTT_OVERWORLD.get(i), HGSS_HEADBUTT_DUNGEON.get(i)) else { break };
        for s in trees {
            if ow >= 0 {
                overworld.add_special(0, s, ow as u32);
            } else if dun >= 0 {
                dungeon.add_special(0, s, dun as u32);
            }
        }
    }
    Some(pages)
}

#[cfg(test)]
mod real_rom_tests {
    use super::*;
    use crate::rom_registry::gen4::lookup_rom;

    #[test]
    #[ignore = "requires the local Diamond, Pearl, Platinum, HeartGold and SoulSilver (U) ROMs"]
    fn vanilla_wild_data_rebuilds_the_vanilla_pages() {
        for file in crate::test_roms::GEN4 {
            let mut nds = NdsRom::new(crate::read_test_rom(file)).unwrap();
            let info = lookup_rom(&nds.view().game_code(), nds.view().version()).unwrap();
            let path = info.file("PokedexAreaData").unwrap();
            let before: Vec<Vec<u8>> = nds.view().narc_members(path).unwrap().into_iter().map(|r| nds.bytes[r].to_vec()).collect();
            update(&mut nds, info).unwrap();
            let after: Vec<Vec<u8>> = nds.view().narc_members(path).unwrap().into_iter().map(|r| nds.bytes[r].to_vec()).collect();
            assert_eq!(before.len(), after.len());
            // the game doesn't sort its lists; UPR (and this) do
            let places = |d: &[u8]| d.chunks(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect::<BTreeSet<_>>();
            let differ = (0..before.len()).filter(|&i| places(&before[i]) != places(&after[i])).count();
            // HGSS: Unown's radio slot in the Ruins of Alph gets a dungeon page, and three
            // headbutt species lose map 68, which UPR's headbutt table doesn't name
            let expected = if info.kind == Gen4Kind::HeartGoldSoulSilver { 4 } else { 0 };
            assert_eq!(differ, expected, "{file}");
            let mut randomized = NdsRom::new(crate::randomize_rom(crate::read_test_rom(file), 1, crate::Options::new()).unwrap()).unwrap();
            let pages = |nds: &NdsRom| nds.view().narc_members(path).unwrap().into_iter().map(|r| nds.bytes[r].to_vec()).collect::<Vec<_>>();
            let shipped = pages(&randomized);
            update(&mut randomized, info).unwrap();
            assert!(shipped == pages(&randomized) && shipped != before, "{file}: randomized pages follow the wild data");
        }
    }
}
