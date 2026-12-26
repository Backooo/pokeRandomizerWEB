//! Gen 4 (Diamond, Pearl, Platinum, HeartGold, SoulSilver): species are National Dex numbers,
//! data lives in NARC archives, starters in an overlay (DPPt) or the ARM9 (HGSS).

pub mod encounters;
pub mod pokedex_areas;
pub mod roamers;
pub mod spoiler_log;
mod starter_scripts;

use rand::{SeedableRng, rngs::StdRng};

use crate::Options;
use crate::bytes::{find_unique, read_u16, write_u16};
use crate::nds::pokemon::{DsTrainer, randomize_statics};
use crate::nds::{NdsRom, NdsView};
use crate::rom_registry::DsStatic;
use crate::rom_registry::gen4::{Gen4Kind, Gen4RomInfo};
use crate::species_pool::SpeciesPool;
use crate::tables::randomize_tables;

pub const POKEMON_COUNT: u16 = 493;
/// In the ARM9 of HGSS, the starter table ends 13 bytes before this code (UPR-FVX `hgssStarterCodeSuffix`).
const HGSS_STARTER_SUFFIX: [u8; 8] = [0x03, 0x03, 0x1A, 0x12, 0x01, 0x23, 0x00, 0x00];
/// The HGSS starter overlay plays the starters' cries from 3 × u32 species after this (`starterCriesPrefix`).
const HGSS_CRIES_PREFIX: [u8; 32] = [
    0x00, 0x04, 0x00, 0x0C, 0x10, 0xBD, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0xE0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xE0, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00,
];

/// Platinum's field overlay picks a wild battle's intro graphic by ground type through a jump
/// table right after this code (UPR-FVX `distortionWorldGroundCheckPrefix`).
const INTRO_JUMP_TABLE_PREFIX: [u8; 14] = [0x23, 0xD8, 0x49, 0x18, 0x79, 0x44, 0xC9, 0x88, 0x09, 0x04, 0x09, 0x14, 0x8F, 0x44];
/// The Distortion World's ground type, and the low byte of the grass case's table entry.
const DISTORTION_WORLD_GROUND: usize = 23;
/// DP's first battle stays vanilla: opening the Pokédex with no regional species seen crashes
/// the game, and before the Pokédex only this battle and the (random) starter are certain.
const DP_LAKE_STARLY: &str = "Starly";
const GRASS_INTRO_CASE: u8 = 0x30;

pub fn species_pool(rom: &[u8], info: &Gen4RomInfo, options: &Options) -> Result<SpeciesPool, String> {
    crate::nds::pokemon::species_pool(rom, info.file("PokemonStats")?, POKEMON_COUNT, options)
}

/// Same order as Gen 3: wild, starters, statics, trainers, roamers, all from one RNG.
pub fn randomize(rom: Vec<u8>, seed: u64, options: &Options, info: &Gen4RomInfo, pool: &SpeciesPool) -> Result<Vec<u8>, String> {
    let mut nds = NdsRom::new(rom)?;
    let mut rng = StdRng::seed_from_u64(seed);
    if options.randomize_wild_pokemon {
        let tables = encounters::tables(nds.view(), info)?;
        randomize_tables(&mut nds.bytes, &tables, pool, &mut rng, options.unique_wild_pokemon);
        pokedex_areas::update(&mut nds, info);
    }
    if options.randomize_starter {
        let (old, new) = match info.starter_offset {
            Some(offset) => randomize_overlay_starters(&mut nds, info, offset, pool, &mut rng)?,
            None => randomize_hgss_starters(&mut nds, info.starter_overlay, pool, &mut rng)?,
        };
        starter_scripts::patch_rival_scripts(&mut nds, info, new)?;
        starter_scripts::rename_starters_in_text(&mut nds, info, old, new);
    }
    if options.randomize_static_encounters {
        let keep_vanilla = |s: &&DsStatic| info.kind == Gen4Kind::DiamondPearl && s.name == DP_LAKE_STARLY;
        randomize_statics(&mut nds, info.file("Scripts")?, info.statics.iter().filter(|s| !keep_vanilla(s)), pool, &mut rng)?;
        if info.kind == Gen4Kind::Platinum {
            patch_distortion_world_intro(&mut nds, info)?;
        }
    }
    if options.randomize_trainer_battles {
        randomize_trainers(&mut nds, info, pool, &mut rng)?;
    }
    // drawn last, so the other categories keep their results for a seed
    if options.randomize_static_encounters {
        roamers::randomize_roamers(&mut nds, info, pool, &mut rng)?;
    }
    Ok(nds.bytes)
}

/// The Distortion World's ground type never sets the battle intro graphic: Giratina's own intro
/// hides that, any other species there crashes the game. Like UPR's
/// `patchDistortionWorldGroundCheck`, its case takes the grass branch.
fn patch_distortion_world_intro(nds: &mut NdsRom, info: &Gen4RomInfo) -> Result<(), String> {
    let overlay = info.field_overlay.ok_or("The ini names no field overlay for Platinum.")?;
    let mut data = nds.view().overlay(overlay)?;
    let table = find_unique(&data, &INTRO_JUMP_TABLE_PREFIX).ok_or("The battle intro table isn't in the field overlay.")?
        + INTRO_JUMP_TABLE_PREFIX.len();
    *data.get_mut(table + 2 * DISTORTION_WORLD_GROUND).ok_or("The battle intro table ends early.")? = GRASS_INTRO_CASE;
    nds.write_overlay(overlay, &data)
}

/// DPPt: three species, 4 bytes apart, in the starter overlay, which also draws them.
/// Both starter randomizers return the old and the new starters.
fn randomize_overlay_starters(nds: &mut NdsRom, info: &Gen4RomInfo, offset: usize, pool: &SpeciesPool, rng: &mut StdRng) -> Result<([u16; 3], [u16; 3]), String> {
    let overlay = info.starter_overlay;
    let mut data = nds.view().overlay(overlay)?;
    if data.len() < offset + 10 {
        return Err(format!("Overlay {} is too short for the starters.", overlay));
    }
    let (mut old, mut starters) = ([0u16; 3], [0u16; 3]);
    for i in 0..3 {
        let position = offset + i * 4;
        old[i] = read_u16(&data, position);
        starters[i] = pool.pick(old[i], rng);
        write_u16(&mut data, position, starters[i]);
    }
    starter_scripts::patch_starter_graphics(&mut data, info, starters);
    nds.write_overlay(overlay, &data)?;
    Ok((old, starters))
}

/// HGSS: three species, 4 bytes apart, in the ARM9; the overlay only plays their cries.
fn randomize_hgss_starters(nds: &mut NdsRom, cries_overlay: u32, pool: &SpeciesPool, rng: &mut StdRng) -> Result<([u16; 3], [u16; 3]), String> {
    let (mut arm9, raw_prefix) = nds.view().arm9()?;
    let table = find_unique(&arm9, &HGSS_STARTER_SUFFIX)
        .and_then(|found| found.checked_sub(13))
        .ok_or("Couldn't find the HeartGold/SoulSilver starters in the ARM9.")?;
    let (mut old, mut starters) = ([0u16; 3], [0u16; 3]);
    for i in 0..3 {
        old[i] = read_u16(&arm9, table + i * 4);
        starters[i] = pool.pick(old[i], rng);
        write_u16(&mut arm9, table + i * 4, starters[i]);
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
    Ok((old, starters))
}

/// `trpoke` holds each trainer's team back to back: difficulty, ability/gender, `u16` level,
/// species (low 9 bits) with the forme above, then an item and 4 moves if the `trdata` flags say
/// so, plus 2 more bytes outside Diamond/Pearl.
fn trainers(view: NdsView, info: &Gen4RomInfo) -> Result<Vec<DsTrainer>, String> {
    let base = if info.kind == Gen4Kind::DiamondPearl { 6 } else { 8 };
    crate::nds::pokemon::trainers(view, info.file("TrainerData")?, info.file("TrainerPokemon")?, base, 6)
}

fn randomize_trainers(nds: &mut NdsRom, info: &Gen4RomInfo, pool: &SpeciesPool, rng: &mut StdRng) -> Result<(), String> {
    let species_fields: Vec<usize> = trainers(nds.view(), info)?.into_iter().flat_map(|t| t.team).map(|entry| entry + 4).collect();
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
    #[ignore]
    fn diamonds_lake_starly_stays_and_the_other_statics_change() {
        let vanilla = NdsRom::new(crate::read_test_rom(crate::test_roms::GEN4[0])).unwrap();
        let info = lookup_rom(&vanilla.view().game_code(), vanilla.view().version()).unwrap();
        assert_eq!(info.kind, Gen4Kind::DiamondPearl);
        let randomized = NdsRom::new(crate::randomize_rom(vanilla.bytes.clone(), 1, crate::Options::new()).unwrap()).unwrap();
        let species = |rom: &NdsRom, encounter: &DsStatic| {
            let scripts = rom.view().narc_members(info.file("Scripts").unwrap()).unwrap();
            encounter.species.iter().map(|&entry| read_u16(&rom.bytes, crate::nds::pokemon::script_position(&scripts, entry, 2).unwrap())).collect::<Vec<_>>()
        };
        let (lake, others) = info.statics.split_first().unwrap();
        assert_eq!(lake.name, DP_LAKE_STARLY);
        assert_eq!(species(&randomized, lake), [396, 396], "Starly");
        assert!(others.iter().all(|s| species(&randomized, s) != species(&vanilla, s)), "the other statics are drawn");
    }

    #[test]
    fn trainers_get_new_species_and_lose_the_old_forme() {
        let (mut rom, info) = platinum_rom();
        let pool = SpeciesPool::uniform(vec![400]);
        randomize_trainers(&mut rom, info, &pool, &mut StdRng::seed_from_u64(1)).unwrap();
        let teams = rom.view().narc_members(info.file("TrainerPokemon").unwrap()).unwrap();
        assert_eq!(read_u16(&rom.bytes, teams[1].start + 4), 400, "forme bits cleared with the new species");
        assert_eq!(read_u16(&rom.bytes, teams[2].start + 4), 400);
        assert_eq!(read_u16(&rom.bytes, teams[2].start + 8 + 4), 400, "Platinum entries are 8 bytes long");
    }

    #[test]
    fn platinum_starters_land_in_the_overlay_which_is_then_stored_plain() {
        let (mut rom, info) = platinum_rom();
        let pool = SpeciesPool::uniform(vec![1]);
        randomize_overlay_starters(&mut rom, info, info.starter_offset.unwrap(), &pool, &mut StdRng::seed_from_u64(1)).unwrap();
        let overlay = rom.view().overlay(info.starter_overlay).unwrap();
        for i in 0..3 {
            assert_eq!(read_u16(&overlay, 0x1BC0 + i * 4), 1);
        }
        assert!(crate::nds::is_nds(&rom.bytes));
    }

    #[test]
    #[ignore = "requires the local Platinum (U) ROM"]
    fn the_distortion_world_intro_takes_the_grass_case_in_the_real_rom() {
        let mut nds = NdsRom::new(crate::read_test_rom(crate::test_roms::GEN4[2])).unwrap();
        let info = crate::rom_registry::gen4::lookup_rom("CPUE", 0).unwrap();
        let overlay = info.field_overlay.unwrap();
        let before = nds.view().overlay(overlay).unwrap();
        let table = find_unique(&before, &INTRO_JUMP_TABLE_PREFIX).unwrap() + INTRO_JUMP_TABLE_PREFIX.len();
        let entry = |data: &[u8], ground: usize| read_u16(data, table + 2 * ground);
        // grass (ground 0) takes 0x30; the Distortion World shares 0x3A with the cases before it
        assert_eq!((entry(&before, 0), entry(&before, DISTORTION_WORLD_GROUND)), (0x30, 0x3A));
        patch_distortion_world_intro(&mut nds, info).unwrap();
        let after = nds.view().overlay(overlay).unwrap();
        assert_eq!(entry(&after, DISTORTION_WORLD_GROUND), 0x30);
        assert_eq!(entry(&after, DISTORTION_WORLD_GROUND - 1), 0x3A, "only the Distortion World's case changes");
    }
}
