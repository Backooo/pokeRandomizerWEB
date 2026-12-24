//! Gen 4 (Diamond, Pearl, Platinum, HeartGold, SoulSilver): species are National Dex numbers,
//! data lives in NARC archives, starters in an overlay (DPPt) or the ARM9 (HGSS).

pub mod encounters;

use rand::{SeedableRng, rngs::StdRng};

use crate::Options;
use crate::gen3::species_pool::SpeciesPool;
use crate::nds::{NdsRom, NdsView};
use crate::rom_registry::gen4::{Gen4Kind, Gen4RomInfo};
use crate::tables::randomize_tables;

pub const POKEMON_COUNT: u16 = 493;
/// Legendaries and mythicals by National Dex number, which Gen 4 uses as species IDs.
pub const LEGENDARIES: [u16; 35] = [
    144, 145, 146, 150, 151, 243, 244, 245, 249, 250, 251, 377, 378, 379, 380, 381, 382, 383, 384, 385, 386,
    480, 481, 482, 483, 484, 485, 486, 487, 488, 489, 490, 491, 492, 493,
];
/// In the ARM9 of HGSS, the starter table ends 13 bytes before this code (UPR-FVX `hgssStarterCodeSuffix`).
const HGSS_STARTER_SUFFIX: [u8; 8] = [0x03, 0x03, 0x1A, 0x12, 0x01, 0x23, 0x00, 0x00];
/// The HGSS starter overlay plays the starters' cries from 3 × u32 species after this (`starterCriesPrefix`).
const HGSS_CRIES_PREFIX: [u8; 32] = [
    0x00, 0x04, 0x00, 0x0C, 0x10, 0xBD, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0xE0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xE0, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00,
];

fn u16_at(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn write_u16(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn find_unique(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    let mut found = haystack.windows(needle.len()).enumerate().filter(|(_, w)| *w == needle).map(|(i, _)| i);
    match (found.next(), found.next()) {
        (Some(position), None) => Some(position),
        _ => None,
    }
}

fn file<'a>(info: &'a Gen4RomInfo, key: &str) -> Result<&'a str, String> {
    info.file(key).ok_or_else(|| format!("The ini has no {} file for {}.", key, info.name))
}

pub fn species_pool(rom: &[u8], info: &Gen4RomInfo, options: &Options) -> Result<SpeciesPool, String> {
    let species = (1..=POKEMON_COUNT).filter(|s| !(options.ban_legendaries && LEGENDARIES.contains(s))).collect();
    let totals = if options.similar_strength {
        let view = NdsView { bytes: rom };
        let members = view.narc_members(file(info, "PokemonStats")?)?;
        // one member per species: HP, Attack, Defense, Speed, Sp. Atk, Sp. Def come first
        let totals = (0..=POKEMON_COUNT as usize)
            .map(|i| members.get(i).and_then(|m| rom.get(m.start..m.start + 6)).map(|s| s.iter().map(|&b| b as u16).sum()))
            .collect::<Option<Vec<u16>>>()
            .ok_or("The base stats table is shorter than 493 Pokémon.")?;
        Some(totals)
    } else {
        None
    };
    let legendaries = options.legendaries_stay_legendary.then(|| LEGENDARIES.to_vec());
    Ok(SpeciesPool::new(species, totals, legendaries))
}

/// Same order as Gen 3: wild, starters, statics, trainers, all from one RNG.
pub fn randomize(rom: Vec<u8>, seed: u64, options: &Options, info: &Gen4RomInfo, pool: &SpeciesPool) -> Result<Vec<u8>, String> {
    let mut nds = NdsRom::new(rom)?;
    let mut rng = StdRng::seed_from_u64(seed);
    if options.randomize_wild_pokemon {
        let tables = encounters::tables(nds.view(), info)?;
        randomize_tables(&mut nds.bytes, &tables, pool, &mut rng, options.unique_wild_pokemon);
    }
    if options.randomize_starter {
        match info.starter_offset {
            Some(offset) => randomize_overlay_starters(&mut nds, info.starter_overlay, offset, pool, &mut rng)?,
            None => randomize_hgss_starters(&mut nds, info.starter_overlay, pool, &mut rng)?,
        }
    }
    if options.randomize_static_encounters {
        randomize_statics(&mut nds, info, pool, &mut rng)?;
    }
    if options.randomize_trainer_battles {
        randomize_trainers(&mut nds, info, pool, &mut rng)?;
    }
    Ok(nds.bytes)
}

/// DPPt: three species, 4 bytes apart, in the starter overlay.
fn randomize_overlay_starters(nds: &mut NdsRom, overlay: u32, offset: usize, pool: &SpeciesPool, rng: &mut StdRng) -> Result<(), String> {
    let mut data = nds.view().overlay(overlay)?;
    if data.len() < offset + 10 {
        return Err(format!("Overlay {} is too short for the starters.", overlay));
    }
    for i in 0..3 {
        let position = offset + i * 4;
        let species = pool.pick(u16_at(&data, position), rng);
        write_u16(&mut data, position, species);
    }
    nds.write_overlay(overlay, &data)
}

/// HGSS: three species, 4 bytes apart, in the ARM9; the overlay only plays their cries.
fn randomize_hgss_starters(nds: &mut NdsRom, cries_overlay: u32, pool: &SpeciesPool, rng: &mut StdRng) -> Result<(), String> {
    let (mut arm9, raw_prefix) = nds.view().arm9()?;
    let table = find_unique(&arm9, &HGSS_STARTER_SUFFIX)
        .and_then(|found| found.checked_sub(13))
        .ok_or("Couldn't find the HeartGold/SoulSilver starters in the ARM9.")?;
    let mut starters = [0u16; 3];
    for (i, starter) in starters.iter_mut().enumerate() {
        *starter = pool.pick(u16_at(&arm9, table + i * 4), rng);
        write_u16(&mut arm9, table + i * 4, *starter);
    }
    nds.write_arm9(&arm9, raw_prefix)?;
    let mut overlay = nds.view().overlay(cries_overlay)?;
    if let Some(prefix) = find_unique(&overlay, &HGSS_CRIES_PREFIX) {
        let cries = prefix + HGSS_CRIES_PREFIX.len();
        if cries + 12 <= overlay.len() {
            for (i, &starter) in starters.iter().enumerate() {
                overlay[cries + i * 4..cries + i * 4 + 4].copy_from_slice(&(starter as u32).to_le_bytes());
            }
            nds.write_overlay(cries_overlay, &overlay)?;
        }
    }
    Ok(())
}

/// Each static encounter writes one new species to all its script offsets and resets its forme.
fn randomize_statics(nds: &mut NdsRom, info: &Gen4RomInfo, pool: &SpeciesPool, rng: &mut StdRng) -> Result<(), String> {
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

/// `trpoke` holds each trainer's team back to back: difficulty, ability/gender, `u16` level,
/// species (low 9 bits) with the forme above, then an item and 4 moves if the `trdata` flags say
/// so, plus 2 more bytes outside Diamond/Pearl.
fn randomize_trainers(nds: &mut NdsRom, info: &Gen4RomInfo, pool: &SpeciesPool, rng: &mut StdRng) -> Result<(), String> {
    let view = nds.view();
    let trainers = view.narc_members(file(info, "TrainerData")?)?;
    let teams = view.narc_members(file(info, "TrainerPokemon")?)?;
    let tail = if info.kind == Gen4Kind::DiamondPearl { 0 } else { 2 };
    let mut species_fields = Vec::new();
    for (trainer, team) in trainers.iter().zip(&teams).skip(1) {
        if trainer.len() < 4 {
            continue;
        }
        let flags = nds.bytes[trainer.start];
        let count = nds.bytes[trainer.start + 3] as usize;
        let size = 6 + if flags & 2 != 0 { 2 } else { 0 } + if flags & 1 != 0 { 8 } else { 0 } + tail;
        for i in 0..count {
            let entry = team.start + i * size;
            if entry + 6 > team.end {
                break;
            }
            species_fields.push(entry + 4);
        }
    }
    for position in species_fields {
        let original = nds.bytes[position] as u16 | ((nds.bytes[position + 1] & 1) as u16) << 8;
        // writing the whole u16 also clears the forme bits, which belonged to the old species
        let species = pool.pick(original, rng);
        write_u16(&mut nds.bytes, position, species);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nds::{narc, test_rom::Builder};
    use crate::rom_registry::gen4::lookup_rom;

    fn platinum_rom() -> (NdsRom, &'static Gen4RomInfo) {
        let info = lookup_rom("CPUE", 0).unwrap(); // Platinum (U)
        let mut builder = Builder::new();
        builder.game_code = *b"CPUE";
        // trainer 1 has items (flag 2): entries of 6 + 2 + 2 bytes; trainer 2 has two plain entries
        let trdata = narc::build(&[vec![0; 20], [vec![2, 0, 0, 1], vec![0; 16]].concat(), [vec![0, 0, 0, 2], vec![0; 16]].concat()]);
        let mut team1 = vec![0u8; 10];
        team1[4..6].copy_from_slice(&(0x100u16 | 0b1100_0000_0000).to_le_bytes()); // species 256 with forme bits
        let mut team2 = vec![0u8; 16];
        team2[4] = 25;
        team2[8 + 4] = 26;
        let trpoke = narc::build(&[vec![0; 8], team1, team2]);
        builder.files.push((info.file("TrainerData").unwrap().into(), trdata));
        builder.files.push((info.file("TrainerPokemon").unwrap().into(), trpoke));
        // starter overlay 78 at 0x1BC0: compress it so the plain write-back is exercised
        builder.overlays = (0..=info.starter_overlay).map(|_| (vec![0u8; 16], false)).collect();
        let mut starter_overlay = vec![0u8; 0x2000];
        for (i, s) in [387u16, 390, 393].iter().enumerate() {
            starter_overlay[0x1BC0 + i * 4..0x1BC2 + i * 4].copy_from_slice(&s.to_le_bytes());
        }
        builder.overlays[info.starter_overlay as usize] = (starter_overlay, true);
        (NdsRom::new(builder.build()).unwrap(), info)
    }

    #[test]
    fn trainers_get_new_species_and_lose_the_old_forme() {
        let (mut rom, info) = platinum_rom();
        let pool = SpeciesPool::uniform(vec![400]);
        randomize_trainers(&mut rom, info, &pool, &mut StdRng::seed_from_u64(1)).unwrap();
        let teams = rom.view().narc_members(info.file("TrainerPokemon").unwrap()).unwrap();
        assert_eq!(u16_at(&rom.bytes, teams[1].start + 4), 400, "forme bits cleared with the new species");
        assert_eq!(u16_at(&rom.bytes, teams[2].start + 4), 400);
        assert_eq!(u16_at(&rom.bytes, teams[2].start + 8 + 4), 400, "Platinum entries are 8 bytes long");
    }

    #[test]
    fn platinum_starters_land_in_the_overlay_which_is_then_stored_plain() {
        let (mut rom, info) = platinum_rom();
        let pool = SpeciesPool::uniform(vec![1]);
        randomize_overlay_starters(&mut rom, info.starter_overlay, info.starter_offset.unwrap(), &pool, &mut StdRng::seed_from_u64(1)).unwrap();
        let overlay = rom.view().overlay(info.starter_overlay).unwrap();
        for i in 0..3 {
            assert_eq!(u16_at(&overlay, 0x1BC0 + i * 4), 1);
        }
        assert!(crate::nds::is_nds(&rom.bytes));
    }
}
