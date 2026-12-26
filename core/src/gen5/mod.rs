//! Gen 5 (Black, White, Black 2, White 2): species are National Dex numbers, data lives in NARC
//! archives, starters in the `Scripts` NARC. Layouts from UPR-FVX (`Gen5RomHandler`).

pub mod pokedex_areas;
pub mod roamers;
pub mod spoiler_log;

use rand::{SeedableRng, rngs::StdRng};

use crate::Options;
use crate::bytes::{find_unique, read_u16, write_u16};
use crate::nds::pokemon::{DsTrainer, randomize_statics};
use crate::nds::spoiler_log::{Area, Place};
use crate::nds::{NdsRom, NdsView, lz, narc};
use crate::nds::text::{read_gen5_messages, write_gen5_messages};
use crate::nds::type_words::swap_starter_types;
use crate::species_pool::SpeciesPool;
use crate::rom_registry::gen5::{Gen5Kind, Gen5RomInfo};
use crate::tables::{GRASS_RATES, Kind, SURFING_RATES, Slot, Table, Width, randomize_tables};

pub const POKEMON_COUNT: u16 = 649;
const SEASON_SIZE: usize = 232;
/// Per season: grass, double grass, shaking grass, surfing, rippling water, fishing, fishing spots.
const SLOT_SETS: [(Kind, usize, &str, &[u8]); 7] = [
    (Kind::Grass, 12, "Grass/Cave", &GRASS_RATES),
    (Kind::Grass, 12, "Doubles Grass", &GRASS_RATES),
    (Kind::Special, 12, "Shaking Spots", &GRASS_RATES),
    (Kind::Surfing, 5, "Surfing", &SURFING_RATES),
    (Kind::Special, 5, "Surfing Spots", &SURFING_RATES),
    (Kind::Fishing, 5, "Fishing", &[]),
    (Kind::Special, 5, "Fishing Spots", &[]),
];
const SEASONS: [&str; 4] = ["spring", "summer", "autumn", "winter"];
const HIDDEN_HOLLOW_VERSION_SIZE: usize = 78; // 3 rarity groups of 26 bytes, 4 species each
const HIDDEN_HOLLOW_GROUP_SIZE: usize = 26;
/// Per group: 4 × u16 species, then 4 bytes each of max level, min level, female percentage, forme.
const HIDDEN_HOLLOW_MAX_LEVELS: usize = 8;
const HIDDEN_HOLLOW_MIN_LEVELS: usize = 12;
const HIDDEN_HOLLOW_FEMALE_PERCENT: usize = 16;
const HIDDEN_HOLLOW_FORMES: usize = 20;
/// The Unova species a Hidden Hollow may hold besides Gen 1-4, as in UPR
/// (`Gen5Constants.bw2HiddenHollowUnovaPokemon`).
const HIDDEN_HOLLOW_UNOVA: [u16; 53] = [
    505, 507, 510, 511, 513, 515, 519, 523, 525, 527, 529, 531, 533, 535, 538, 539, 542, 545, 546, 548, 550, 553, 556, 558,
    559, 561, 564, 569, 572, 575, 578, 580, 583, 587, 588, 594, 596, 601, 605, 607, 610, 613, 616, 618, 619, 621, 622, 624,
    626, 628, 630, 631, 632,
];
const FIRST_UNOVA_SPECIES: u16 = 494;
/// Personal data: gender ratio (0 always male, 0xFE always female, 0xFF genderless).
const GENDER_RATIO: usize = 18;
const ALWAYS_MALE: u8 = 0;
const ALWAYS_FEMALE: u8 = 0xFE;
const GENDERLESS: u8 = 0xFF;

pub fn species_pool(rom: &[u8], info: &Gen5RomInfo, options: &Options) -> Result<SpeciesPool, String> {
    crate::nds::pokemon::species_pool(rom, info.file("PokemonStats")?, POKEMON_COUNT, options)
}

pub fn encounter_tables(view: NdsView, info: &Gen5RomInfo) -> Result<Vec<Table>, String> {
    Ok(encounter_areas(view, info)?.into_iter().map(|a| a.table).collect())
}

pub fn encounter_areas(view: NdsView, info: &Gen5RomInfo) -> Result<Vec<Area>, String> {
    let rom = view.bytes;
    let slot = |offset| Slot { offset, width: Width::U16Forme };
    let mut areas = Vec::new();
    for (index, member) in view.narc_members(info.file("WildPokemon")?)?.into_iter().enumerate() {
        // one season, or spring, summer, autumn and winter one after another
        let seasons = if member.len() >= 4 * SEASON_SIZE { 4 } else if member.len() >= SEASON_SIZE { 1 } else { 0 };
        for (season, season_name) in SEASONS.iter().enumerate().take(seasons) {
            let base = member.start + season * SEASON_SIZE;
            let mut offset = base + 8;
            for (set, (kind, count, label, rates)) in SLOT_SETS.into_iter().enumerate() {
                if rom[base + set] != 0 {
                    // 4 bytes per slot: u16 species (and forme), min level, max level
                    let slots: Vec<Slot> = (0..count).map(|i| slot(offset + i * 4)).collect();
                    let levels = slots.iter().map(|s| (s.offset + 2, s.offset + 3)).collect();
                    let label = if seasons == 4 { format!("{label} ({season_name})") } else { label.to_string() };
                    areas.push(Area { table: Table { banned: Vec::new(), kind, slots }, place: Place::WildSet(index), label, levels, rates });
                }
                offset += count * 4;
            }
        }
    }
    let banned: Vec<u16> = (FIRST_UNOVA_SPECIES..=POKEMON_COUNT).filter(|s| !HIDDEN_HOLLOW_UNOVA.contains(s)).collect();
    for (label, start, used) in hidden_hollow_groups(view, info)? {
        let slots: Vec<Slot> = used.iter().map(|&i| Slot { offset: start + i * 2, width: Width::U16 }).collect();
        let levels = used.iter().map(|&i| (start + HIDDEN_HOLLOW_MIN_LEVELS + i, start + HIDDEN_HOLLOW_MAX_LEVELS + i)).collect();
        let table = Table { banned: banned.clone(), kind: Kind::Special, slots };
        areas.push(Area { table, place: Place::Elsewhere, label, levels, rates: &[] });
    }
    Ok(areas)
}

/// This version's B2W2 Hidden Hollow groups: label, start, and the indices of the used species.
fn hidden_hollow_groups(view: NdsView, info: &Gen5RomInfo) -> Result<Vec<(String, usize, Vec<usize>)>, String> {
    let (Ok(path), Some(version)) = (info.file("HiddenHollows"), info.hidden_hollow_index) else { return Ok(Vec::new()) };
    let mut groups = Vec::new();
    for (hollow, member) in view.narc_members(path)?.into_iter().enumerate() {
        for group in 0..3 {
            let start = member.start + version * HIDDEN_HOLLOW_VERSION_SIZE + group * HIDDEN_HOLLOW_GROUP_SIZE;
            if start + HIDDEN_HOLLOW_GROUP_SIZE > member.end {
                continue;
            }
            let used: Vec<usize> = (0..4).filter(|&i| read_u16(view.bytes, start + i * 2) != 0).collect();
            if !used.is_empty() {
                groups.push((format!("Hidden Hollow {} (group {})", hollow + 1, group + 1), start, used));
            }
        }
    }
    Ok(groups)
}

/// A Hidden Hollow entry sets the female percentage itself; after new species, UPR's values:
/// 100 for always-female species, 0 for always-male and genderless ones, else 30. The forme
/// goes back to 0.
fn fix_hidden_hollow_genders(nds: &mut NdsRom, info: &Gen5RomInfo) -> Result<(), String> {
    let view = nds.view();
    let stats = view.narc_members(info.file("PokemonStats")?)?;
    let mut writes = Vec::new();
    for (_, start, used) in hidden_hollow_groups(view, info)? {
        for i in used {
            let species = read_u16(view.bytes, start + i * 2) as usize;
            let ratio = stats.get(species).filter(|m| m.len() > GENDER_RATIO).map(|m| view.bytes[m.start + GENDER_RATIO]);
            let female_percent = match ratio.ok_or(format!("No personal data for species {species}"))? {
                ALWAYS_FEMALE => 100,
                ALWAYS_MALE | GENDERLESS => 0,
                _ => 30,
            };
            writes.push((start + HIDDEN_HOLLOW_FEMALE_PERCENT + i, female_percent));
            writes.push((start + HIDDEN_HOLLOW_FORMES + i, 0));
        }
    }
    for (offset, value) in writes {
        nds.bytes[offset] = value;
    }
    Ok(())
}

pub fn randomize(rom: Vec<u8>, seed: u64, options: &Options, info: &Gen5RomInfo, pool: &SpeciesPool) -> Result<Vec<u8>, String> {
    let mut nds = NdsRom::new(rom)?;
    let mut rng = StdRng::seed_from_u64(seed);
    if options.randomize_wild_pokemon {
        let tables = encounter_tables(nds.view(), info)?;
        randomize_tables(&mut nds.bytes, &tables, pool, &mut rng, options.unique_wild_pokemon);
        fix_hidden_hollow_genders(&mut nds, info)?;
        pokedex_areas::update(&mut nds, info);
    }
    if options.randomize_starter {
        randomize_starters(&mut nds, info, pool, &mut rng)?;
    }
    if options.randomize_static_encounters {
        randomize_statics(&mut nds, info.file("Scripts")?, &info.statics, pool, &mut rng)?;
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

/// Every script place that names a starter gets the new species; the cry table follows.
fn randomize_starters(nds: &mut NdsRom, info: &Gen5RomInfo, pool: &SpeciesPool, rng: &mut StdRng) -> Result<(), String> {
    let scripts = nds.view().narc_members(info.file("Scripts")?)?;
    let at = |(member, offset): (u16, usize)| {
        let range = scripts.get(member as usize)?;
        (range.start + offset + 2 <= range.end).then_some(range.start + offset)
    };
    let (mut old, mut chosen) = ([0u16; 3], [0u16; 3]);
    for (n, places) in info.starters.iter().enumerate() {
        let first = places.first().and_then(|&p| at(p)).ok_or("A starter's script offset is outside its file.")?;
        old[n] = read_u16(&nds.bytes, first);
        chosen[n] = pool.pick(old[n], rng);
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
    // the starter scene's text names them through placeholders the game fills in itself
    replace_starter_graphics(nds, info, chosen);
    swap_starter_scene_types(nds, info, old, chosen);
    Ok(())
}

/// The starter scene's "The Grass-type Pokémon" lines, starter `i` in string `last - i`
/// (UPR-FVX `bw1StarterTextOffset`, `bw2StarterTextOffset`).
const BW_STARTER_TYPE_TEXT: usize = 18;
const B2W2_STARTER_TYPE_TEXT: usize = 37;

fn swap_starter_scene_types(nds: &mut NdsRom, info: &Gen5RomInfo, old: [u16; 3], new: [u16; 3]) -> Option<()> {
    let (story, index) = (info.file("TextStory").ok()?, info.starter_scene_text?);
    let mut scene = read_gen5_messages(nds.view(), story, index)?;
    let last = if info.kind == Gen5Kind::BlackWhite { BW_STARTER_TYPE_TEXT } else { B2W2_STARTER_TYPE_TEXT };
    let places = [[last], [last - 1], [last - 2]];
    let places = places.each_ref().map(|p| &p[..]);
    let (stats, types) = (info.file("PokemonStats").ok()?, info.file("TextStrings").ok()?);
    swap_starter_types(nds.view(), stats, types, true, old, new, &mut scene.strings, places).then_some(())?;
    write_gen5_messages(nds, story, index, &scene)
}

/// Sprites per species in the Pokémon graphics NARC: the front sprite comes first, the palette 18th.
const GRAPHICS_PER_SPECIES: usize = 20;
const PALETTE: usize = 18;

/// UPR-FVX `replaceStarterFiles`: the selection screen keeps its own copy of each starter's
/// palette (member `2 * i`) and uncompressed front sprite (member `12 + i`). Cosmetic, so it
/// changes nothing unless every piece is there.
fn replace_starter_graphics(nds: &mut NdsRom, info: &Gen5RomInfo, starters: [u16; 3]) -> Option<()> {
    let view = nds.view();
    let id = view.file_by_path(info.file("StarterGraphics").ok()?).ok()?;
    let narc = view.file(id);
    let mut members: Vec<Vec<u8>> = narc::members(narc).ok()?.into_iter().map(|range| narc[range].to_vec()).collect();
    let graphics = view.file(view.file_by_path(info.file("PokemonGraphics").ok()?).ok()?);
    let sprites = narc::members(graphics).ok()?;
    for (i, &species) in starters.iter().enumerate() {
        let first = species as usize * GRAPHICS_PER_SPECIES;
        let palette = graphics[sprites.get(first + PALETTE)?.clone()].to_vec();
        let picture = lz::decompress(&graphics[sprites.get(first)?.clone()]).ok()?;
        *members.get_mut(2 * i)? = palette;
        *members.get_mut(12 + i)? = picture;
    }
    let rebuilt = narc::rebuild(narc, &members).ok()?;
    nds.replace_file(id, &rebuilt);
    Some(())
}

/// `trpoke` entries: difficulty, ability/gender, `u16` level, `u16` species, `u16` forme, then an
/// item and 4 moves if the `trdata` flags say so. B2W2's Driftveil tournament (PWT) teams sit in
/// their own NARC with the species at offset 0 of each member.
/// `TrainerPokemon` entries: difficulty, ability/gender, `u16` level, `u16` species, `u16` forme,
/// then an item and 4 moves if the `TrainerData` flags say so.
fn trainers(view: NdsView, info: &Gen5RomInfo) -> Result<Vec<DsTrainer>, String> {
    crate::nds::pokemon::trainers(view, info.file("TrainerData")?, info.file("TrainerPokemon")?, 8, 8)
}

fn randomize_trainers(nds: &mut NdsRom, info: &Gen5RomInfo, pool: &SpeciesPool, rng: &mut StdRng) -> Result<(), String> {
    let view = nds.view();
    // (species offset, forme offset)
    let mut fields: Vec<(usize, Option<usize>)> =
        trainers(view, info)?.into_iter().flat_map(|t| t.team).map(|entry| (entry + 4, Some(entry + 6))).collect();
    if info.kind == Gen5Kind::Black2White2
        && let Ok(path) = info.file("DriftveilPokemon")
    {
        for member in view.narc_members(path)?.into_iter().skip(1) {
            if member.len() >= 2 {
                fields.push((member.start, None));
            }
        }
    }
    for (species_at, forme_at) in fields {
        let species = pool.pick(read_u16(&nds.bytes, species_at) & 0x7FF, rng);
        write_u16(&mut nds.bytes, species_at, species);
        if let Some(forme) = forme_at {
            write_u16(&mut nds.bytes, forme, 0); // the old forme belonged to the old species
        }
    }
    Ok(())
}

#[cfg(test)]
mod real_rom_tests {
    use super::*;
    use crate::rom_registry::gen5::lookup_rom;

    #[test]
    #[ignore = "requires the local Black, White, Black 2 and White 2 (U) ROMs"]
    fn the_selection_screen_fits_the_real_roms() {
        for file in crate::test_roms::GEN5 {
            let mut nds = NdsRom::new(crate::read_test_rom(file)).unwrap();
            let view = NdsView { bytes: &nds.bytes };
            let info = lookup_rom(&view.game_code(), view.version()).unwrap();
            assert!(replace_starter_graphics(&mut nds, info, [25, 1, 4]).is_some(), "{file}: selection screen");
        }
    }

    #[test]
    #[ignore = "requires the local Black, White, Black 2 and White 2 (U) ROMs"]
    fn the_starter_scene_names_the_new_starters_types() {
        use crate::nds::text::{gen5_decrypt, gen5_encrypt, gen5_strings};
        for file in crate::test_roms::GEN5 {
            let mut nds = NdsRom::new(crate::read_test_rom(file)).unwrap();
            let info = lookup_rom(&nds.view().game_code(), nds.view().version()).unwrap();
            let story = info.file("TextStory").unwrap();
            let member = nds.view().narc_members(story).unwrap()[info.starter_scene_text.unwrap()].clone();
            let original = nds.bytes[member].to_vec();
            let messages = gen5_decrypt(&original).unwrap();
            let rewritten = gen5_encrypt(&original, &messages).unwrap();
            assert_eq!(gen5_strings(&rewritten), gen5_strings(&original), "{file}: unchanged strings read back the same");
            let old = info.starters.clone().map(|places| read_u16(&nds.bytes, nds.view().narc_members(info.file("Scripts").unwrap()).unwrap()[places[0].0 as usize].start + places[0].1));
            swap_starter_scene_types(&mut nds, info, old, [25, 1, 4]).unwrap();
            let range = nds.view().narc_members(story).unwrap()[info.starter_scene_text.unwrap()].clone();
            let scene = gen5_strings(&nds.bytes[range]);
            let last = if info.kind == Gen5Kind::BlackWhite { BW_STARTER_TYPE_TEXT } else { B2W2_STARTER_TYPE_TEXT };
            let types: Vec<&str> = (0..3).map(|i| scene[last - i].as_str()).collect();
            assert_eq!(types, ["The Electric-type Pokémon", "The Grass-type Pokémon", "The Fire-type Pokémon"], "{file}");
        }
    }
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
                assert_eq!(read_u16(&rom.bytes, members[member as usize].start + offset), 25);
            }
        }
        let overlay = rom.view().overlay(223).unwrap();
        let cry = info.starter_cry_prefix.len();
        assert_eq!([read_u16(&overlay, cry), read_u16(&overlay, cry + 2), read_u16(&overlay, cry + 4)], [25; 3]);
    }

    #[test]
    fn the_selection_screen_gets_the_new_starters_palettes_and_sprites() {
        let info = lookup_rom("IRBO", 0).unwrap();
        let mut graphics = vec![vec![0u8; 4]; 26 * GRAPHICS_PER_SPECIES];
        graphics[25 * GRAPHICS_PER_SPECIES] = vec![0x10, 3, 0, 0, 0, 7, 8, 9]; // LZ10, three literals
        graphics[25 * GRAPHICS_PER_SPECIES + PALETTE] = vec![0xAA; 40];
        let mut builder = Builder::new();
        builder.files.push((info.file("StarterGraphics").unwrap().into(), narc::build(&vec![vec![1u8; 4]; 15])));
        builder.files.push((info.file("PokemonGraphics").unwrap().into(), narc::build(&graphics)));
        let mut rom = NdsRom::new(builder.build()).unwrap();

        replace_starter_graphics(&mut rom, info, [25, 25, 25]).unwrap();
        let view = rom.view();
        let narc_bytes = view.file(view.file_by_path(info.file("StarterGraphics").unwrap()).unwrap());
        let members = narc::members(narc_bytes).unwrap();
        for i in 0..3 {
            assert_eq!(&narc_bytes[members[2 * i].clone()], &[0xAA; 40][..]);
            assert_eq!(&narc_bytes[members[12 + i].clone()], &[7, 8, 9]);
        }
        assert_eq!(&narc_bytes[members[1].clone()], &[1; 4], "other members stay");
    }
    #[test]
    #[ignore = "requires the local Black 2 and White 2 (U) ROMs"]
    fn hidden_hollows_get_allowed_species_and_matching_genders() {
        for file in &crate::test_roms::GEN5[2..] {
            let rom = crate::read_test_rom(file);
            let info = lookup_rom(std::str::from_utf8(&rom[0x0C..0x10]).unwrap(), rom[0x1E]).unwrap();
            let groups = |rom: &[u8]| {
                let nds = NdsRom::new(rom.to_vec()).unwrap();
                let view = nds.view();
                let stats = view.narc_members(info.file("PokemonStats").unwrap()).unwrap();
                let mut slots = Vec::new();
                for (_, start, used) in hidden_hollow_groups(view, info).unwrap() {
                    for i in used {
                        let species = read_u16(rom, start + i * 2);
                        let ratio = rom[stats[species as usize].start + GENDER_RATIO];
                        let byte = |at: usize| rom[start + at + i];
                        slots.push((species, ratio, byte(HIDDEN_HOLLOW_FEMALE_PERCENT), byte(HIDDEN_HOLLOW_FORMES), byte(HIDDEN_HOLLOW_MIN_LEVELS), byte(HIDDEN_HOLLOW_MAX_LEVELS)));
                    }
                }
                slots
            };
            let vanilla = groups(&rom);
            assert!(vanilla.len() > 100, "{file}: {} hollow slots", vanilla.len());
            for &(species, ratio, female, _, min, max) in &vanilla {
                assert!(min <= max && max <= 100, "{file}: species {species} Lv{min}-{max}");
                assert!(female <= 100 && (ratio != ALWAYS_FEMALE || female == 100), "{file}: species {species} {female}% female");
            }
            for seed in 0..3 {
                let randomized = crate::randomize_rom(rom.clone(), seed, crate::Options::new()).unwrap();
                let after = groups(&randomized);
                assert_eq!(after.len(), vanilla.len(), "{file}");
                for (&(species, ratio, female, forme, min, max), old) in after.iter().zip(&vanilla) {
                    assert!(species < FIRST_UNOVA_SPECIES || HIDDEN_HOLLOW_UNOVA.contains(&species), "{file}: {species}");
                    let expected = match ratio { ALWAYS_FEMALE => 100, ALWAYS_MALE | GENDERLESS => 0, _ => 30 };
                    assert_eq!((female, forme, min, max), (expected, 0, old.4, old.5), "{file}: species {species}");
                }
            }
        }
    }
}

