//! Gen 5 (Black, White, Black 2, White 2): species are National Dex numbers, data lives in NARC
//! archives, starters in the `Scripts` NARC. Layouts from UPR-FVX (`Gen5RomHandler`).

use rand::{SeedableRng, rngs::StdRng};

use crate::Options;
use crate::gen3::species_pool::SpeciesPool;
use crate::nds::{NdsRom, NdsView};
use crate::rom_registry::gen5::{Gen5Kind, Gen5RomInfo};
use crate::tables::{Kind, Slot, Table, Width, randomize_tables};

pub const POKEMON_COUNT: u16 = 649;
/// Legendaries and mythicals by National Dex number, which Gen 5 uses as species IDs.
pub const LEGENDARIES: [u16; 48] = [
    144, 145, 146, 150, 151, 243, 244, 245, 249, 250, 251, 377, 378, 379, 380, 381, 382, 383, 384, 385, 386,
    480, 481, 482, 483, 484, 485, 486, 487, 488, 489, 490, 491, 492, 493, 494, 638, 639, 640, 641, 642, 643,
    644, 645, 646, 647, 648, 649,
];
const SEASON_SIZE: usize = 232;
/// Per season: grass, double grass, shaking grass, surfing, rippling water, fishing, fishing spots.
const SLOT_SETS: [(Kind, usize); 7] = [
    (Kind::Grass, 12),
    (Kind::Grass, 12),
    (Kind::Special, 12),
    (Kind::Surfing, 5),
    (Kind::Special, 5),
    (Kind::Fishing, 5),
    (Kind::Special, 5),
];
const HIDDEN_HOLLOW_VERSION_SIZE: usize = 78; // 3 rarity groups of 26 bytes, 4 species each

fn u16_at(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn write_u16(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn find_unique(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return None;
    }
    let mut found = haystack.windows(needle.len()).enumerate().filter(|(_, w)| *w == needle).map(|(i, _)| i);
    match (found.next(), found.next()) {
        (Some(position), None) => Some(position),
        _ => None,
    }
}

fn file<'a>(info: &'a Gen5RomInfo, key: &str) -> Result<&'a str, String> {
    info.file(key).ok_or_else(|| format!("The ini has no {} file for {}.", key, info.name))
}

pub fn species_pool(rom: &[u8], info: &Gen5RomInfo, options: &Options) -> Result<SpeciesPool, String> {
    let species = (1..=POKEMON_COUNT).filter(|s| !(options.ban_legendaries && LEGENDARIES.contains(s))).collect();
    let totals = if options.similar_strength {
        let view = NdsView { bytes: rom };
        let members = view.narc_members(file(info, "PokemonStats")?)?;
        let totals = (0..=POKEMON_COUNT as usize)
            .map(|i| members.get(i).and_then(|m| rom.get(m.start..m.start + 6)).map(|s| s.iter().map(|&b| b as u16).sum()))
            .collect::<Option<Vec<u16>>>()
            .ok_or("The base stats table is shorter than 649 Pokémon.")?;
        Some(totals)
    } else {
        None
    };
    let legendaries = options.legendaries_stay_legendary.then(|| LEGENDARIES.to_vec());
    Ok(SpeciesPool::new(species, totals, legendaries))
}

pub fn encounter_tables(view: NdsView, info: &Gen5RomInfo) -> Result<Vec<Table>, String> {
    let rom = view.bytes;
    let slot = |offset| Slot { offset, width: Width::U16Forme };
    let mut tables = Vec::new();
    for member in view.narc_members(file(info, "WildPokemon")?)? {
        // one season, or spring, summer, autumn and winter one after another
        let seasons = if member.len() >= 4 * SEASON_SIZE { 4 } else if member.len() >= SEASON_SIZE { 1 } else { 0 };
        for season in 0..seasons {
            let base = member.start + season * SEASON_SIZE;
            let mut offset = base + 8;
            for (set, (kind, count)) in SLOT_SETS.into_iter().enumerate() {
                if rom[base + set] != 0 {
                    // 4 bytes per slot: u16 species (and forme), min level, max level
                    tables.push(Table { banned: None, kind, slots: (0..count).map(|i| slot(offset + i * 4)).collect() });
                }
                offset += count * 4;
            }
        }
    }
    if let (Some(path), Some(version)) = (info.file("HiddenHollows"), info.hidden_hollow_index) {
        for member in view.narc_members(path)? {
            for group in 0..3 {
                let start = member.start + version * HIDDEN_HOLLOW_VERSION_SIZE + group * 26;
                let slots: Vec<Slot> = (0..4)
                    .map(|i| start + i * 2)
                    .filter(|&o| o + 2 <= member.end && u16_at(rom, o) != 0)
                    .map(|offset| Slot { offset, width: Width::U16 })
                    .collect();
                if !slots.is_empty() {
                    tables.push(Table { banned: None, kind: Kind::Special, slots });
                }
            }
        }
    }
    Ok(tables)
}

pub fn randomize(rom: Vec<u8>, seed: u64, options: &Options, info: &Gen5RomInfo, pool: &SpeciesPool) -> Result<Vec<u8>, String> {
    let mut nds = NdsRom::new(rom)?;
    let mut rng = StdRng::seed_from_u64(seed);
    if options.randomize_wild_pokemon {
        let tables = encounter_tables(nds.view(), info)?;
        randomize_tables(&mut nds.bytes, &tables, pool, &mut rng, options.unique_wild_pokemon);
    }
    if options.randomize_starter {
        randomize_starters(&mut nds, info, pool, &mut rng)?;
    }
    if options.randomize_static_encounters {
        randomize_statics(&mut nds, info, pool, &mut rng)?;
    }
    if options.randomize_trainer_battles {
        randomize_trainers(&mut nds, info, pool, &mut rng)?;
    }
    Ok(nds.bytes)
}

/// Every script place that names a starter gets the new species; the cry table follows.
fn randomize_starters(nds: &mut NdsRom, info: &Gen5RomInfo, pool: &SpeciesPool, rng: &mut StdRng) -> Result<(), String> {
    let scripts = nds.view().narc_members(file(info, "Scripts")?)?;
    let at = |(member, offset): (u16, usize)| {
        let range = scripts.get(member as usize)?;
        (range.start + offset + 2 <= range.end).then_some(range.start + offset)
    };
    let mut chosen = [0u16; 3];
    for (n, places) in info.starters.iter().enumerate() {
        let first = places.first().and_then(|&p| at(p)).ok_or("A starter's script offset is outside its file.")?;
        chosen[n] = pool.pick(u16_at(&nds.bytes, first), rng);
        for &place in places {
            if let Some(position) = at(place) {
                write_u16(&mut nds.bytes, position, chosen[n]);
            }
        }
    }
    if let Some(overlay) = info.starter_cry_overlay {
        let mut data = nds.view().overlay(overlay)?;
        if let Some(prefix) = find_unique(&data, &info.starter_cry_prefix) {
            let cries = prefix + info.starter_cry_prefix.len();
            if cries + 6 <= data.len() {
                for (i, &species) in chosen.iter().enumerate() {
                    write_u16(&mut data, cries + i * 2, species);
                }
                nds.write_overlay(overlay, &data)?;
            }
        }
    }
    Ok(())
}

fn randomize_statics(nds: &mut NdsRom, info: &Gen5RomInfo, pool: &SpeciesPool, rng: &mut StdRng) -> Result<(), String> {
    let scripts = nds.view().narc_members(file(info, "Scripts")?)?;
    let at = |(member, offset): (u16, usize), len: usize| {
        let range = scripts.get(member as usize)?;
        (range.start + offset + len <= range.end).then_some(range.start + offset)
    };
    for encounter in &info.statics {
        let Some(first) = at(encounter.species[0], 2) else { continue };
        let species = pool.pick(u16_at(&nds.bytes, first), rng);
        for &entry in &encounter.species {
            if let Some(position) = at(entry, 2) {
                write_u16(&mut nds.bytes, position, species);
            }
        }
        for &entry in &encounter.forme {
            if let Some(position) = at(entry, 1) {
                nds.bytes[position] = 0;
            }
        }
    }
    Ok(())
}

/// `trpoke` entries: difficulty, ability/gender, `u16` level, `u16` species, `u16` forme, then an
/// item and 4 moves if the `trdata` flags say so. B2W2's Driftveil tournament (PWT) teams sit in
/// their own NARC with the species at offset 0 of each member.
fn randomize_trainers(nds: &mut NdsRom, info: &Gen5RomInfo, pool: &SpeciesPool, rng: &mut StdRng) -> Result<(), String> {
    let view = nds.view();
    let trainers = view.narc_members(file(info, "TrainerData")?)?;
    let teams = view.narc_members(file(info, "TrainerPokemon")?)?;
    let mut fields = Vec::new(); // (species offset, forme offset)
    for (trainer, team) in trainers.iter().zip(&teams).skip(1) {
        if trainer.len() < 4 {
            continue;
        }
        let flags = nds.bytes[trainer.start];
        let count = nds.bytes[trainer.start + 3] as usize;
        let size = 8 + if flags & 2 != 0 { 2 } else { 0 } + if flags & 1 != 0 { 8 } else { 0 };
        for i in 0..count {
            let entry = team.start + i * size;
            if entry + 8 > team.end {
                break;
            }
            fields.push((entry + 4, Some(entry + 6)));
        }
    }
    if info.kind == Gen5Kind::Black2White2 {
        if let Some(path) = info.file("DriftveilPokemon") {
            for member in view.narc_members(path)?.into_iter().skip(1) {
                if member.len() >= 2 {
                    fields.push((member.start, None));
                }
            }
        }
    }
    for (species_at, forme_at) in fields {
        let species = pool.pick(u16_at(&nds.bytes, species_at) & 0x7FF, rng);
        write_u16(&mut nds.bytes, species_at, species);
        if let Some(forme) = forme_at {
            write_u16(&mut nds.bytes, forme, 0); // the old forme belonged to the old species
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nds::{narc, test_rom::Builder};
    use crate::rom_registry::gen5::lookup_rom;

    #[test]
    fn four_season_files_give_four_sets_of_tables_and_skip_unused_types() {
        let info = lookup_rom("IRBO", 0).unwrap(); // Black (U)
        let mut season = vec![0u8; SEASON_SIZE];
        season[0] = 20; // grass only
        season[8..10].copy_from_slice(&(495u16 | 3 << 11).to_le_bytes()); // Snivy with forme bits
        let mut builder = Builder::new();
        builder.files.push((info.file("WildPokemon").unwrap().into(), narc::build(&[season.repeat(4), season.clone()])));
        let rom = NdsRom::new(builder.build()).unwrap();

        let tables = encounter_tables(rom.view(), info).unwrap();
        assert_eq!(tables.len(), 5, "4 seasons of the first file, 1 of the second");
        assert!(tables.iter().all(|t| t.kind == Kind::Grass && t.slots.len() == 12));
        assert_eq!(crate::tables::read_species(&rom.bytes, tables[0].slots[0]), 495, "forme bits are masked off");
    }

    #[test]
    fn starters_replace_every_script_place_with_one_species() {
        let info = lookup_rom("IRBO", 0).unwrap();
        let mut builder = Builder::new();
        let mut scripts = vec![vec![0u8; 4]; 783];
        scripts[782] = vec![0u8; 0x700];
        scripts[304] = vec![0u8; 0x200];
        builder.files.push((info.file("Scripts").unwrap().into(), narc::build(&scripts)));
        builder.overlays = (0..=223).map(|_| (vec![0u8; 8], false)).collect();
        let mut cries = info.starter_cry_prefix.clone();
        cries.extend_from_slice(&[0; 6]);
        builder.overlays[223] = (cries, false);
        let mut rom = NdsRom::new(builder.build()).unwrap();

        randomize_starters(&mut rom, info, &SpeciesPool::uniform(vec![25]), &mut StdRng::seed_from_u64(1)).unwrap();
        let members = rom.view().narc_members(info.file("Scripts").unwrap()).unwrap();
        for places in &info.starters {
            for &(member, offset) in places {
                assert_eq!(u16_at(&rom.bytes, members[member as usize].start + offset), 25);
            }
        }
        let overlay = rom.view().overlay(223).unwrap();
        let cry = info.starter_cry_prefix.len();
        assert_eq!([u16_at(&overlay, cry), u16_at(&overlay, cry + 2), u16_at(&overlay, cry + 4)], [25; 3]);
    }
}
