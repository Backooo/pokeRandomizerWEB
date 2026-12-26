//! The Pokédex habitat pages: one NARC member per species, per season a byte per region map area
//! with a bit per encounter kind (grass, dark grass, shaking grass, surfing, rippling water,
//! fishing, fishing spots). Rebuilt from the randomized wild data (UPR-FVX
//! `updatePokedexAreaData`). Cosmetic: anything unexpected leaves the vanilla pages.

use crate::bytes::read_u16;
use crate::nds::NdsRom;
use crate::rom_registry::gen5::{Gen5Kind, Gen5RomInfo};

use super::POKEMON_COUNT;

const SEASONS: usize = 4;
const SEASON_SIZE: usize = 232;
/// Rate bytes come first, the slots from 8: 4 bytes each, species in the low 10 bits.
const SLOTS_START: usize = 8;
const SLOTS_PER_KIND: [usize; 7] = [12, 12, 12, 5, 5, 5, 5];
const SPECIES_BITS: u16 = 0x3FF;
/// Region map areas per season (`bw1/bw2EncounterAreaCount`).
const BW_AREAS: usize = 61;
const B2W2_AREAS: usize = 85;
/// Page byte 0 says the page is the same in every season; then per season a block: a byte set
/// when the species is found nowhere, and one byte per area.
const SAME_EVERY_SEASON: usize = 0;

/// Region map area per wild set file (UPR-FVX `bw1/bw2WildFileToAreaMap`).
#[rustfmt::skip]
const BW_FILE_AREAS: [i8; 112] = [
     2,  6,  8, 18, 18, 19, 19, 20, 20, 21, 21, 21, 21, 21, 21, 21, 21, 21, 21, 21,
    21, 21, 21, 21, 21, 21, 21, 21, 21, 21, 21, 21, 21, 21, 21, 21, 21, 21, 21, 21,
    22, 23, 23, 23, 24, 24, 24, 24, 25, 25, 25, 25, 26, 26, 26, 26, 26, 26, 26, 26,
    26, 26, 26, 26, 26, 26, 26, 26, 27, 27, 27, 27, 29, 36, 57, 59, 60, 38, 39, 40,
    30, 30, 41, 42, 43, 31, 31, 31, 44, 33, 33, 33, 33, 45, 34, 46, 32, 32, 32, 47,
    47, 48, 49, 50, 51, 35, 52, 53, 37, 55, 12, 54,
];
#[rustfmt::skip]
const B2W2_FILE_AREAS: [i8; 135] = [
     2,  4,  8, 59, 61, 63, 19, 19, 20, 20, 21, 21, 22, 22, 22, 22, 22, 22, 22, 22,
    24, 24, 24, 25, 25, 25, 25, 26, 26, 26, 26, 76, 27, 27, 27, 27, 27, 70, 70, 70,
    70, 70, 29, 35, 71, 71, 72, 72, 73, 73, 73, 73, 73, 73, 73, 73, 73, 73, 73, 73,
    73, 74, 74, 74, 74, 74, 74, 74, 74, 74, 74, 76, 76, 76, 76, 76, 76, 76, 76, 76,
    76, 77, 77, 77, 79, 79, 79, 79, 79, 79, 79, 79, 79, 78, 78, -1, 55, 57, 58, 37,
    38, 39, 30, 30, 40, 40, 41, 42, 31, 31, 31, 43, 32, 32, 32, 32, 44, 33, 45, 46,
    47, 48, 49, 34, 50, 51, 36, 53, 66, 67, 69, 75, 12, 52, 68,
];

/// B2W2 files of the other version that share an area (UPR-FVX `Gen5Constants`): Route 4,
/// Victory Road's exclusive rooms and Reversal Mountain.
const ROUTE_4: (usize, [usize; 2]) = (40, [104, 105]);
const VICTORY_ROAD: (usize, [&[usize]; 2]) = (76, [&[71, 73], &[78, 79]]);
const REVERSAL_MOUNTAIN: (usize, [std::ops::RangeInclusive<usize>; 2]) = (73, [49..=54, 55..=60]);

/// The area a wild set file shows in, if any; B2W2 skip the other version's files.
fn area(info: &Gen5RomInfo, file: usize) -> Option<usize> {
    let map: &[i8] = if info.kind == Gen5Kind::BlackWhite { &BW_FILE_AREAS } else { &B2W2_FILE_AREAS };
    let area = usize::try_from(*map.get(file)?).ok()?;
    if info.kind == Gen5Kind::Black2White2 {
        // the third letter of the game code: E for Black 2, D for White 2
        let other = usize::from(info.game_code.as_bytes().get(2) == Some(&b'E'));
        let skipped = (area == ROUTE_4.0 && ROUTE_4.1[other] == file)
            || (area == VICTORY_ROAD.0 && VICTORY_ROAD.1[other].contains(&file))
            || (area == REVERSAL_MOUNTAIN.0 && REVERSAL_MOUNTAIN.1[other].contains(&file));
        if skipped {
            return None;
        }
    }
    Some(area)
}

/// Rebuilds the habitat pages from the wild data in `nds`.
pub fn update(nds: &mut NdsRom, info: &Gen5RomInfo) -> Option<()> {
    let areas = if info.kind == Gen5Kind::BlackWhite { BW_AREAS } else { B2W2_AREAS };
    let block = |season: usize| 1 + season * (areas + 1);
    let view = nds.view();
    let wild = view.narc_members(info.file("WildPokemon").ok()?).ok()?;
    let mut pages = vec![vec![0u8; block(SEASONS)]; POKEMON_COUNT as usize];
    for (file, member) in wild.into_iter().enumerate() {
        let data = &view.bytes[member];
        let Some(area) = area(info, file) else { continue };
        for season in 0..SEASONS {
            // a file with one season holds for all four
            let start = if data.len() > SEASON_SIZE { season * SEASON_SIZE } else { 0 };
            let Some(set) = data.get(start..start + SEASON_SIZE) else { continue };
            let mut offset = SLOTS_START;
            for (kind, &count) in SLOTS_PER_KIND.iter().enumerate() {
                if set[kind] != 0 {
                    for slot in 0..count {
                        let species = (read_u16(set, offset + slot * 4) & SPECIES_BITS) as usize;
                        if let Some(page) = species.checked_sub(1).and_then(|i| pages.get_mut(i)) {
                            page[block(season) + 1 + area] |= 1 << kind;
                        }
                    }
                }
                offset += count * 4;
            }
        }
    }
    for page in &mut pages {
        let found = |s: usize| block(s) + 1..block(s + 1);
        for s in 0..SEASONS {
            if page[found(s)].iter().all(|&b| b == 0) {
                page[block(s)] = 1;
            }
        }
        if (1..SEASONS).all(|s| page[found(s)] == page[found(0)]) {
            page[SAME_EVERY_SEASON] = 1;
        }
    }
    nds.edit_narc(info.file("PokedexAreaData").ok()?, |members| {
        for (i, page) in pages.into_iter().enumerate() {
            *members.get_mut(i)? = page;
        }
        Some(())
    })
}

#[cfg(test)]
mod real_rom_tests {
    use super::*;
    use crate::rom_registry::gen5::lookup_rom;

    #[test]
    #[ignore = "requires the local Black, White, Black 2 and White 2 (U) ROMs"]
    fn vanilla_wild_data_rebuilds_the_vanilla_pages() {
        for file in crate::test_roms::GEN5 {
            let mut nds = NdsRom::new(crate::read_test_rom(file)).unwrap();
            let info = lookup_rom(&nds.view().game_code(), nds.view().version()).unwrap();
            let path = info.file("PokedexAreaData").unwrap();
            let before: Vec<Vec<u8>> = nds.view().narc_members(path).unwrap().into_iter().map(|r| nds.bytes[r].to_vec()).collect();
            update(&mut nds, info).unwrap();
            let after: Vec<Vec<u8>> = nds.view().narc_members(path).unwrap().into_iter().map(|r| nds.bytes[r].to_vec()).collect();
            assert_eq!(before.len(), after.len());
            assert!(before == after, "{file}: the vanilla pages come out byte for byte");
            // a randomized ROM's pages follow its wild data and differ from the vanilla ones
            let mut randomized = NdsRom::new(crate::randomize_rom(crate::read_test_rom(file), 1, crate::Options::new()).unwrap()).unwrap();
            let pages = |nds: &NdsRom| nds.view().narc_members(path).unwrap().into_iter().map(|r| nds.bytes[r].to_vec()).collect::<Vec<_>>();
            let shipped = pages(&randomized);
            update(&mut randomized, info).unwrap();
            assert!(shipped == pages(&randomized) && shipped != before, "{file}: randomized pages");
        }
    }
}
