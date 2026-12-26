//! Gen 1 (Red, Blue, Green, Yellow) and Gen 2 (Gold, Silver, Crystal). Layouts from UPR-FVX
//! (`Gen1RomHandler`, `Gen2RomHandler`). Species stay in place, so variable-length data
//! (trainers) never moves.

pub mod save;
pub mod spoiler_log;
mod starter_text;
mod text;

use std::collections::HashMap;

use rand::{SeedableRng, rngs::StdRng};

use crate::Options;
use crate::species_pool::{LEGENDARIES, SpeciesPool};
use crate::rom_registry::gbc::GbcRomInfo;
use crate::tables::{Kind, Slot, Table, Width, randomize_tables};

const BANK_SIZE: usize = 0x4000;
/// Largest Game Boy Color cartridge UPR accepts.
pub const MAX_ROM_SIZE: usize = 0x20_0000;
const MAROWAK: u8 = 105;
const PIKACHU: u8 = 25;
const RARE_CANDY: u8 = 0x28; // Gen 1 item ID
const MAX_ITEM_STACK: u8 = 99;
const LD_A: u8 = 0x3E; // ld a, n
const LD_ADDRESS_A: u8 = 0xEA; // ld [nn], a
const JR: u8 = 0x18;
const JR_NZ: u8 = 0x20;
const JR_C: u8 = 0x38;
const NOP: u8 = 0x00;
const TEXT_END: u8 = 0x50; // "@"
const TEXT_SPACE: u8 = 0x7F;
/// Pokémon Tower's maps in Gen 1, where a wild Marowak would be the ghost.
const POKEMON_TOWER_MAPS: std::ops::RangeInclusive<usize> = 0x90..=0x94;

fn slot(offset: usize) -> Slot {
    Slot { offset, width: Width::U8 }
}

fn byte(rom: &[u8], offset: usize) -> Result<u8, String> {
    rom.get(offset).copied().ok_or_else(|| format!("Offset {:#X} is past the end of the ROM.", offset))
}

/// A 2-byte pointer at `offset`, in the bank that holds `offset` (below 0x4000: bank 0).
fn read_pointer(rom: &[u8], offset: usize) -> Result<usize, String> {
    let pointer = u16::from_le_bytes([byte(rom, offset)?, byte(rom, offset + 1)?]) as usize;
    Ok(if pointer < BANK_SIZE { pointer } else { pointer % BANK_SIZE + offset / BANK_SIZE * BANK_SIZE })
}

/// The Pokédex number of a Gen 1 internal species index (0 for the MissingNo. gaps).
fn gen1_dex(rom: &[u8], info: &GbcRomInfo, internal: u16) -> u8 {
    rom.get(info.pokedex_order + internal as usize - 1).copied().unwrap_or(0)
}

fn gen1_internal(rom: &[u8], info: &GbcRomInfo, dex: u8) -> Option<u16> {
    (1..=info.internal_pokemon_count as u16).find(|&i| gen1_dex(rom, info, i) == dex)
}

/// Gen 1 pools hold internal indices, Gen 2 pools Pokédex numbers.
pub fn species_pool(rom: &[u8], info: &GbcRomInfo, options: &Options) -> Result<SpeciesPool, String> {
    let (ids, dex): (Vec<u16>, Box<dyn Fn(u16) -> u8>) = if info.generation == 1 {
        ((1..=info.internal_pokemon_count as u16).collect(), Box::new(|i| gen1_dex(rom, info, i)))
    } else {
        ((1..=251).collect(), Box::new(|i| i as u8))
    };
    let legendary = |id: u16| LEGENDARIES.contains(&(dex(id) as u16));
    let max_dex = if info.generation == 1 { 151 } else { 251 };
    let species: Vec<u16> = ids
        .iter()
        .copied()
        .filter(|&id| (1..=max_dex).contains(&dex(id)) && !(options.ban_legendaries && legendary(id)))
        .collect();
    let totals = if options.similar_strength {
        let mut totals = vec![0u16; *ids.last().unwrap_or(&0) as usize + 1];
        for &id in &ids {
            let d = dex(id) as usize;
            if !(1..=max_dex as usize).contains(&d) {
                continue;
            }
            // Gen 1: HP, Attack, Defense, Speed, Special; Gen 2 adds Sp. Def; byte 0 is the dex number
            let (entry, stat_count) = match (info.generation, info.mew_stats) {
                (1, Some(mew)) if d == 151 => (mew, 5),
                (1, _) => (info.stats + (d - 1) * 0x1C, 5),
                _ => (info.stats + (d - 1) * 0x20, 6),
            };
            let stats = rom.get(entry + 1..entry + 1 + stat_count).ok_or("The base stats table is outside the ROM.")?;
            totals[id as usize] = stats.iter().map(|&s| s as u16).sum();
        }
        Some(totals)
    } else {
        None
    };
    let legendary_ids = options
        .legendaries_stay_legendary
        .then(|| ids.iter().copied().filter(|&id| legendary(id)).collect());
    Ok(SpeciesPool::new(species, totals, legendary_ids))
}

/// The maps that use a table (Gen 1: group 0 and the map ID); none for fishing groups and trees.
type Area = crate::tables::Area<Vec<(u8, u8)>>;

const GEN1_GRASS_RATES: [u8; 10] = [20, 20, 15, 10, 10, 10, 5, 5, 4, 1];
const GEN2_GRASS_RATES: [u8; 7] = [30, 30, 20, 10, 5, 4, 1];
const GEN2_WATER_RATES: [u8; 3] = [60, 30, 10];
const TIMES_OF_DAY: [&str; 3] = ["morning", "day", "night"];
/// UPR-FVX `Gen2Constants`: the fishing groups and headbutt tree lists in ROM order.
const FISHING_GROUPS: [&str; 12] = [
    "Shore", "Ocean", "Lake", "Pond", "Dratini 1 (Ice Path, Dragon's Den)", "Qwilfish Swarm (Route 32)",
    "Remoraid Swarm (Route 44)", "Gyarados (Lake of Rage, Fuchsia City)", "Dratini 2 (Route 45)", "Whirl Islands",
    "Qwilfish (Routes 32, 12, 13)", "Remoraid (Route 44)",
];
const HEADBUTT_GS: [&str; 5] = [
    "Headbutt (Routes 34-39, Azalea Town, Ilex Forest, Routes 26-27) (common)",
    "Headbutt (Routes 34-39, Azalea Town, Ilex Forest, Routes 26-27) (rare)",
    "Headbutt (Routes 29-33, 42-46) (common)", "Headbutt (Routes 29-33, 42-46) (rare)", "Rock Smash",
];
const HEADBUTT_CRYSTAL: [&str; 13] = [
    "Headbutt (Routes 44, 45, 46) (common)", "Headbutt (Routes 44, 45, 46) (rare)",
    "Headbutt (Azalea Town, Route 42) (common)", "Headbutt (Azalea Town, Route 42) (rare)",
    "Headbutt (Routes 29-31, 34-39) (common)", "Headbutt (Routes 29-31, 34-39) (rare)",
    "Headbutt (Routes 32, 26, 27) (common)", "Headbutt (Routes 32, 26, 27) (rare)",
    "Headbutt (Route 43) (common)", "Headbutt (Route 43) (rare)",
    "Headbutt (Ilex Forest) (common)", "Headbutt (Ilex Forest) (rare)", "Rock Smash",
];

/// `level`: where each slot's level bytes (minimum, maximum) lie relative to its species byte.
fn area(kind: Kind, slots: Vec<Slot>, banned: Option<u16>, map: Option<(u8, u8)>, label: &str, level: (isize, isize), rates: &'static [u8]) -> Area {
    let at = |slot: &Slot, delta| slot.offset.saturating_add_signed(delta);
    let levels = slots.iter().map(|slot| (at(slot, level.0), at(slot, level.1))).collect();
    Area { table: Table { kind, slots, banned: banned.into_iter().collect() }, place: map.into_iter().collect(), label: label.to_string(), levels, rates }
}

fn wild_areas(rom: &[u8], info: &GbcRomInfo) -> Result<Vec<Area>, String> {
    if info.generation == 1 { gen1_areas(rom, info) } else { gen2_areas(rom, info) }
}

fn gen1_areas(rom: &[u8], info: &GbcRomInfo) -> Result<Vec<Area>, String> {
    let marowak = gen1_internal(rom, info, MAROWAK);
    let mut areas = Vec::new();
    let mut seen: HashMap<usize, std::ops::Range<usize>> = HashMap::new();
    // one pointer per map, ended by 0xFFFF; maps may share a table
    let (mut entry, mut map) = (info.wild, 0);
    while (byte(rom, entry)?, byte(rom, entry + 1)?) != (0xFF, 0xFF) {
        let table = read_pointer(rom, entry)?;
        let mut offset = table;
        let map_id = Some((0, map as u8));
        match seen.get(&table) {
            Some(shared) => areas[shared.clone()].iter_mut().for_each(|a: &mut Area| a.place.push((0, map as u8))),
            None => {
                let first = areas.len();
                let banned = if POKEMON_TOWER_MAPS.contains(&map) { marowak } else { None };
                // grass, then water: a rate byte, then 10 × (level, species) if the rate isn't 0
                for (kind, label) in [(Kind::Grass, "Grass"), (Kind::Surfing, "Surfing")] {
                    let rate = byte(rom, offset)?;
                    offset += 1;
                    if rate > 0 {
                        let slots = (0..10).map(|i| slot(offset + i * 2 + 1)).collect();
                        areas.push(area(kind, slots, banned, map_id, label, (-1, -1), &GEN1_GRASS_RATES));
                        offset += 20;
                    }
                }
                seen.insert(table, first..areas.len());
            }
        }
        entry += 2;
        map += 1;
    }
    // fishing never gets the ghost's species either (UPR's rule)
    let fishing = |slots: Vec<Slot>, map, label, level: isize| area(Kind::Fishing, slots, marowak, map, label, (level, level), &[]);
    areas.push(fishing(vec![slot(info.old_rod + 1)], None, "Old Rod", 1));
    areas.push(fishing(vec![slot(info.good_rod + 1), slot(info.good_rod + 3)], None, "Good Rod", -1));
    let mut pos = info.super_rod;
    let mut seen_areas: HashMap<usize, usize> = HashMap::new();
    while byte(rom, pos)? != 0xFF {
        let map = Some((0, byte(rom, pos)?));
        pos += 1;
        if info.is_yellow {
            // 4 × (species, level) right here
            areas.push(fishing((0..4).map(|i| slot(pos + i * 2)).collect(), map, "Super Rod", 1));
            pos += 8;
        } else {
            let data = read_pointer(rom, pos)?;
            pos += 2;
            match seen_areas.get(&data) {
                Some(&shared) => areas[shared].place.extend(map),
                None => {
                    seen_areas.insert(data, areas.len());
                    let count = byte(rom, data)? as usize;
                    areas.push(fishing((0..count).map(|i| slot(data + 1 + i * 2 + 1)).collect(), map, "Super Rod", -1));
                }
            }
        }
    }
    Ok(areas)
}

fn gen2_areas(rom: &[u8], info: &GbcRomInfo) -> Result<Vec<Area>, String> {
    let mut areas = Vec::new();
    // Johto, Kanto and special maps: grass list then water list each, every list ended by 0xFF
    let mut pos = info.wild;
    for _ in 0..3 {
        while byte(rom, pos)? != 0xFF {
            // map group, map number, 3 rates, then morning/day/night 7 × (level, species)
            let map = Some((byte(rom, pos)?, byte(rom, pos + 1)?));
            for (time, name) in TIMES_OF_DAY.iter().enumerate() {
                let slots = (0..7).map(|i| slot(pos + 5 + time * 14 + i * 2 + 1)).collect();
                areas.push(area(Kind::Grass, slots, None, map, &format!("Grass ({name})"), (-1, -1), &GEN2_GRASS_RATES));
            }
            pos += 47;
        }
        pos += 1;
        while byte(rom, pos)? != 0xFF {
            let map = Some((byte(rom, pos)?, byte(rom, pos + 1)?));
            let slots = (0..3).map(|i| slot(pos + 3 + i * 2 + 1)).collect();
            areas.push(area(Kind::Surfing, slots, None, map, "Surfing", (-1, -1), &GEN2_WATER_RATES));
            pos += 9;
        }
        pos += 1;
    }
    // 12 fishing groups × 11 × (?, species, level); species 0 marks a time-of-day slot;
    // then 11 time-of-day groups × 4 × (species, level)
    let time_of_day = info.fishing + 12 * 11 * 3;
    byte(rom, time_of_day + 11 * 8 - 1)?;
    for (group, name) in FISHING_GROUPS.iter().enumerate() {
        let species = (0..11).map(|i| info.fishing + (group * 11 + i) * 3 + 1).filter(|&o| rom[o] != 0);
        areas.push(area(Kind::Fishing, species.map(slot).collect(), None, None, &format!("Fishing {name}"), (1, 1), &[]));
    }
    for group in 0..11 {
        let slots = (0..4).map(|i| slot(time_of_day + group * 8 + i * 2)).collect();
        areas.push(area(Kind::Fishing, slots, None, None, &format!("Time-specific fishing {}", group + 1), (1, 1), &[]));
    }
    let mut pos = info.headbutt;
    let names: &[&str] = if info.signature == "BYTE" { &HEADBUTT_CRYSTAL } else { &HEADBUTT_GS };
    for n in 0..info.headbutt_areas {
        let mut slots = Vec::new();
        while byte(rom, pos)? != 0xFF {
            slots.push(slot(pos + 1)); // (?, species, level)
            pos += 3;
        }
        pos += 1;
        let label = names.get(n).map_or_else(|| format!("Headbutt {}", n + 1), |name| name.to_string());
        areas.push(area(Kind::Special, slots, None, None, &label, (1, 1), &[]));
    }
    let mut pos = info.bug_contest;
    let mut slots = Vec::new();
    while byte(rom, pos)? != 0xFF {
        slots.push(slot(pos + 1)); // (?, species, min level, max level)
        pos += 4;
    }
    areas.push(area(Kind::Special, slots, None, None, "Bug Catching Contest", (1, 2), &[]));
    areas.retain(|a| !a.table.slots.is_empty());
    Ok(areas)
}

struct Trainer {
    pub class: usize,
    /// Gen 2 only: where the trainer's name starts.
    pub name: Option<usize>,
    /// (level offset, species offset) per Pokémon.
    pub team: Vec<(usize, usize)>,
}

/// Every trainer, in table order.
fn trainers(rom: &[u8], info: &GbcRomInfo) -> Result<Vec<Trainer>, String> {
    let mut trainers = Vec::new();
    for (class, &count) in info.trainers_per_class.iter().enumerate() {
        if count == 0 {
            continue;
        }
        let mut pos = read_pointer(rom, info.trainer_table + class * 2)?;
        for _ in 0..count {
            let mut trainer = Trainer { class, name: None, team: Vec::new() };
            if info.generation == 1 {
                // a level for the whole team then species, or 0xFF then (level, species); ends with 0
                let level = pos;
                let fixed_level = byte(rom, pos)? != 0xFF;
                pos += 1;
                while byte(rom, pos)? != 0 {
                    trainer.team.push(if fixed_level { (level, pos) } else { (pos, pos + 1) });
                    pos += if fixed_level { 1 } else { 2 };
                }
                pos += 1;
            } else {
                // name ended by 0x50, kind (2: items, 1: moves), (level, species, …) entries, 0xFF
                trainer.name = Some(pos);
                while byte(rom, pos)? != TEXT_END {
                    pos += 1;
                }
                let kind = byte(rom, pos + 1)?;
                pos += 2;
                while byte(rom, pos)? != 0xFF {
                    trainer.team.push((pos, pos + 1));
                    pos += 2 + if kind & 2 != 0 { 1 } else { 0 } + if kind & 1 != 0 { 4 } else { 0 };
                }
                pos += 1;
            }
            trainers.push(trainer);
        }
    }
    Ok(trainers)
}

/// Gen 1 fills the new-game PC with `ld a, POTION; ld [wCurItem], a; ld a, 1; ld [wItemQuantity], a`
/// (pokered `oak_speech.asm`); `item` points at POTION. Both values become a full Rare Candy stack.
fn give_rare_candies(rom: &mut [u8], item: usize) -> Result<(), String> {
    let code = rom.get(item - 1..item + 6).ok_or("The new-game PC code is outside the ROM.")?;
    if code[0] != LD_A || code[2] != LD_ADDRESS_A || code[5] != LD_A {
        return Err("The new-game PC code isn't where the ini says, so no Rare Candies.".into());
    }
    rom[item] = RARE_CANDY;
    rom[item + 5] = MAX_ITEM_STACK;
    Ok(())
}

/// Gen 2 lets wild Unown appear only once a Ruins of Alph puzzle unlocked letters, and a wild
/// battle rerolls the DVs until the letter is unlocked: with none unlocked, a randomized wild or
/// static Unown freezes the game (pokecrystal `ChooseWildEncounter`, `LoadEnemyMon`). Like UPR's
/// `patchUnownAvailability`, the check jumps unconditionally and the reroll becomes two `nop`s.
fn allow_unown(rom: &mut [u8], [check, reroll]: [usize; 2]) -> Result<(), String> {
    let original = rom.get(check) == Some(&JR_NZ) && rom.get(reroll) == Some(&JR_C);
    let patched = rom.get(check) == Some(&JR) && rom.get(reroll..reroll + 2) == Some(&[NOP, NOP][..]);
    if !(original || patched) {
        return Err("The Unown checks aren't where the ini says.".into());
    }
    rom[check] = JR;
    rom[reroll..reroll + 2].fill(NOP);
    Ok(())
}

/// A species' name from the ROM's name table, without its terminator. Gen 1 indexes the table by
/// internal ID, Gen 2 by Pokédex number; both are the species byte.
fn pokemon_name(rom: &[u8], info: &GbcRomInfo, species: u8) -> Result<Vec<u8>, String> {
    let entry = info.pokemon_names + (species as usize).saturating_sub(1) * info.pokemon_name_length;
    let name = rom.get(entry..entry + info.pokemon_name_length).ok_or("A Pokémon name lies outside the ROM.")?;
    Ok(name.iter().copied().take_while(|&c| c != TEXT_END).collect())
}

/// The Gen 2 prize menus spell each prize as text, padded with spaces up to the price
/// ("ABRA        100@" in pokecrystal); the new species' name comes from the ROM's name table.
fn write_prize_name(rom: &mut [u8], info: &GbcRomInfo, species: u8, at: usize) -> Result<(), String> {
    let field = at..at + info.game_corner_name_length;
    let name = pokemon_name(rom, info, species)?;
    if rom.get(field.clone()).is_none_or(|text| text.contains(&TEXT_END)) || name.len() > field.len() {
        return Err("A Game Corner prize name isn't where the ini says.".into());
    }
    rom[field.clone()].fill(TEXT_SPACE);
    rom[field.start..field.start + name.len()].copy_from_slice(&name);
    Ok(())
}

pub const ODD_EGGS: usize = 14;
const MON_EXP: usize = 8;
const MON_LEVEL: usize = 31;
const ODD_EGG_LEVEL: u8 = 5;
const BASE_GROWTH_RATE: usize = 0x16;
/// Experience at level 5 per growth rate (pokecrystal `GrowthRates`: a/b·n³ + c·n² + d·n − e).
const LEVEL_5_EXP: [u32; 6] = [125, 313, 523, 135, 100, 156];

/// Crystal's 14 Odd Eggs (7 babies, each also shiny) each get a species, as in UPR. Hatching
/// recomputes the stats (pokecrystal `HatchEggs`) but not the experience, so that follows the new
/// species' growth rate: with too little, the first battle would lower the level. Moves stay,
/// like everywhere else here (UPR gives the new species its own).
fn randomize_odd_eggs(rom: &mut [u8], info: &GbcRomInfo, (first, size): (usize, usize), pool: &SpeciesPool, rng: &mut StdRng) -> Result<(), String> {
    for i in 0..ODD_EGGS {
        let egg = first + i * size;
        if rom.get(egg + MON_LEVEL) != Some(&ODD_EGG_LEVEL) {
            return Err("An Odd Egg isn't where the ini says.".into());
        }
        let species = pool.pick(rom[egg] as u16, rng) as u8;
        let growth_rate = byte(rom, info.stats + (species as usize - 1) * 0x20 + BASE_GROWTH_RATE)?;
        let exp = *LEVEL_5_EXP.get(growth_rate as usize).ok_or("A Pokémon has an unknown growth rate.")?;
        rom[egg] = species;
        rom[egg + MON_EXP..egg + MON_EXP + 3].copy_from_slice(&exp.to_be_bytes()[1..]);
    }
    Ok(())
}

pub fn randomize(mut rom: Vec<u8>, seed: u64, options: &Options, info: &GbcRomInfo, pool: &SpeciesPool) -> Result<Vec<u8>, String> {
    let mut rng = StdRng::seed_from_u64(seed);
    let pick_byte = |rom: &[u8], offset: usize, rng: &mut StdRng| -> Result<u8, String> { Ok(pool.pick(byte(rom, offset)? as u16, rng) as u8) };
    if options.randomize_wild_pokemon {
        let tables: Vec<Table> = wild_areas(&rom, info)?.into_iter().map(|a| a.table).collect();
        randomize_tables(&mut rom, &tables, pool, &mut rng, options.unique_wild_pokemon);
    }
    if options.randomize_starter {
        // Yellow's only real starter is Pikachu; the rival's Eevee is trainer data
        let starters = if info.is_yellow { &info.starters[..1] } else { &info.starters[..] };
        let mut chosen = Vec::new();
        for offsets in starters.iter().filter(|o| !o.is_empty()) {
            let species = pick_byte(&rom, offsets[0], &mut rng)?;
            chosen.push(species);
            for &offset in offsets {
                rom[offset] = species;
            }
            if let Some(check) = info.pikachu_happiness_check {
                // without a Pikachu the Bulbasaur gift can never happen; UPR nops the check
                if gen1_dex(&rom, info, species as u16) != PIKACHU {
                    rom[check..check + 2].fill(0x00);
                }
            }
        }
        // Yellow's lab never names its starters (UPR leaves it alone as well)
        if !info.is_yellow {
            starter_text::write_starter_texts(&mut rom, info, &chosen);
            if let Some(dex) = info.starter_dex {
                let numbers: Vec<u8> = chosen.iter().map(|&s| gen1_dex(&rom, info, s as u16)).collect();
                starter_text::patch_starter_dex(&mut rom, dex, &numbers);
            }
        }
    }
    if options.randomize_static_encounters {
        for (_, offsets) in &info.statics {
            let species = pick_byte(&rom, offsets[0], &mut rng)?;
            for &offset in offsets {
                rom[offset] = species;
            }
        }
        if let Some(fleeing) = info.fleeing_data {
            // Gen 2 lists species that always flee; a randomized static could be one of them
            for list in [0, 0xE, 0x17] {
                rom[fleeing + list] = 0xFF;
            }
        }
    }
    if options.randomize_trainer_battles {
        for trainer in trainers(&rom, info)? {
            for (_, field) in trainer.team {
                rom[field] = pick_byte(&rom, field, &mut rng)?;
            }
        }
    }
    // drawn after the trainers, so the other categories keep their results for a seed
    if options.randomize_static_encounters {
        for offsets in &info.game_corner {
            let (&name, species_offsets) = offsets.split_last().expect("prizes have a name offset");
            let species = pick_byte(&rom, species_offsets[0], &mut rng)?;
            for &offset in species_offsets {
                rom[offset] = species;
            }
            write_prize_name(&mut rom, info, species, name)?;
        }
        if let Some(odd_eggs) = info.odd_eggs {
            randomize_odd_eggs(&mut rom, info, odd_eggs, pool, &mut rng)?;
        }
    }
    if (options.randomize_wild_pokemon || options.randomize_static_encounters)
        && let Some(checks) = info.unown_checks
    {
        allow_unown(&mut rom, checks)?;
    }
    if options.rare_candies_in_pc
        && let Some(item) = info.pc_potion
    {
        give_rare_candies(&mut rom, item)?;
    }
    // the header's global checksum stays as it was: it tells same-titled languages apart (Gen 1),
    // and real hardware ignores it
    Ok(rom)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unown_checks_are_patched_once_and_only_where_expected() {
        let mut rom = vec![JR_NZ, 0x05, JR_C, 0xF0, 0x00];
        allow_unown(&mut rom, [0, 2]).unwrap();
        assert_eq!(rom, [JR, 0x05, NOP, NOP, 0x00]);
        allow_unown(&mut rom, [0, 2]).unwrap(); // a randomized ROM randomized again
        assert_eq!(rom, [JR, 0x05, NOP, NOP, 0x00]);

        let mut other = vec![JR_NZ, 0x05, 0x3E, 0xF0, 0x00];
        assert!(allow_unown(&mut other, [0, 2]).is_err());
        assert!(allow_unown(&mut other, [0, 4]).is_err(), "the reroll runs past the ROM");
        assert_eq!(other, [JR_NZ, 0x05, 0x3E, 0xF0, 0x00]);
    }

    #[test]
    #[ignore = "requires the local Gold, Silver and Crystal (U) ROMs"]
    fn the_unown_checks_sit_where_the_ini_says_in_the_real_roms() {
        for file in &crate::test_roms::GAME_BOY[2..] {
            let mut rom = crate::read_test_rom(file);
            let info = crate::rom_registry::gbc::lookup_rom(&rom).unwrap();
            allow_unown(&mut rom, info.unown_checks.unwrap()).unwrap();
        }
    }

    #[test]
    fn pointers_resolve_inside_the_bank_that_holds_them() {
        let mut rom = vec![0u8; 0x10000];
        rom[0x8000..0x8002].copy_from_slice(&0x4123u16.to_le_bytes()); // in bank 2
        rom[0x0100..0x0102].copy_from_slice(&0x0200u16.to_le_bytes()); // bank 0 pointer
        assert_eq!(read_pointer(&rom, 0x8000).unwrap(), 0x8123);
        assert_eq!(read_pointer(&rom, 0x0100).unwrap(), 0x0200);
    }

    #[test]
    fn a_prize_gets_the_new_name_padded_with_spaces() {
        let info = crate::rom_registry::gbc::lookup_rom(&{
            let mut header = vec![0u8; 0x150];
            header[0x13F..0x143].copy_from_slice(b"BYTE"); // Crystal
            header[0x14A] = 1;
            header
        })
        .unwrap();
        let mut rom = vec![0u8; 0x200000];
        let pikachu = info.pokemon_names + 24 * info.pokemon_name_length;
        rom[pikachu..pikachu + 10].copy_from_slice(&[0x8F, 0x88, 0x8A, 0x80, 0x82, 0x87, 0x94, TEXT_END, TEXT_END, TEXT_END]);
        let at = *info.game_corner[0].last().unwrap();
        rom[at..at + 11].copy_from_slice(&[0x80, 0x81, 0x91, 0x80, TEXT_SPACE, TEXT_SPACE, TEXT_SPACE, TEXT_SPACE, TEXT_SPACE, TEXT_SPACE, TEXT_SPACE]);
        write_prize_name(&mut rom, info, 25, at).unwrap();
        assert_eq!(&rom[at..at + 11], &[0x8F, 0x88, 0x8A, 0x80, 0x82, 0x87, 0x94, TEXT_SPACE, TEXT_SPACE, TEXT_SPACE, TEXT_SPACE]);
        rom[at + 3] = TEXT_END;
        assert!(write_prize_name(&mut rom, info, 25, at).is_err(), "a terminator means the offset is wrong");
    }

    #[test]
    fn odd_eggs_hatch_into_the_new_species_with_its_level_5_experience() {
        let info = crate::rom_registry::gbc::lookup_rom(&{
            let mut header = vec![0u8; 0x150];
            header[0x13F..0x143].copy_from_slice(b"BYTE"); // Crystal
            header[0x14A] = 1;
            header
        })
        .unwrap();
        let (first, size) = info.odd_eggs.unwrap();
        let mut rom = vec![0u8; 0x200000];
        for i in 0..ODD_EGGS {
            rom[first + i * size] = 172; // Pichu
            rom[first + i * size + MON_LEVEL] = ODD_EGG_LEVEL;
        }
        rom[info.stats + (74 - 1) * 0x20 + BASE_GROWTH_RATE] = 3; // Geodude: medium slow
        let geodude_only = SpeciesPool::uniform(vec![74]);
        randomize_odd_eggs(&mut rom, info, (first, size), &geodude_only, &mut StdRng::seed_from_u64(1)).unwrap();
        for i in 0..ODD_EGGS {
            let egg = first + i * size;
            assert_eq!(rom[egg], 74);
            assert_eq!(rom[egg + MON_EXP..egg + MON_EXP + 3], [0, 0, 135]);
        }
        rom[first + size + MON_LEVEL] = 6;
        assert!(randomize_odd_eggs(&mut rom, info, (first, size), &geodude_only, &mut StdRng::seed_from_u64(1)).is_err());
    }

    #[test]
    fn the_new_game_pc_gets_a_full_stack_of_rare_candies_only_where_the_code_matches() {
        let mut rom = vec![0u8; 16];
        rom[3..10].copy_from_slice(&[LD_A, 0x14, LD_ADDRESS_A, 0x1D, 0xCF, LD_A, 1]); // POTION × 1
        give_rare_candies(&mut rom, 4).unwrap();
        assert_eq!((rom[4], rom[9]), (RARE_CANDY, MAX_ITEM_STACK));
        assert!(give_rare_candies(&mut rom, 5).is_err(), "other code stays untouched");
    }

    #[test]
    fn gen1_trainers_of_both_formats_list_only_species_bytes() {
        let info = crate::rom_registry::gbc::lookup_rom(&{
            let mut header = vec![0u8; 0x150];
            header[0x134..0x134 + 11].copy_from_slice(b"POKEMON RED");
            header[0x14A] = 1;
            header
        })
        .unwrap();
        let mut rom = vec![0u8; 0x80000];
        let table = info.trainer_table;
        // class 0 points to 0x39E00 in the table's bank: a fixed-level and a per-level trainer
        let data = 0x39E00;
        rom[table..table + 2].copy_from_slice(&((data % BANK_SIZE + BANK_SIZE) as u16).to_le_bytes());
        rom[data..data + 9].copy_from_slice(&[12, 0x24, 0x25, 0, 0xFF, 10, 0x30, 11, 0x31]);
        rom[data + 9] = 0;
        let one_class = GbcRomInfo { trainers_per_class: vec![2], ..info.clone() };
        let teams: Vec<Vec<(usize, usize)>> = trainers(&rom, &one_class).unwrap().into_iter().map(|t| t.team).collect();
        assert_eq!(teams, [vec![(data, data + 1), (data, data + 2)], vec![(data + 5, data + 6), (data + 7, data + 8)]]);
    }

    #[test]
    fn gen2_wild_lists_walk_all_six_groups_and_skip_time_of_day_fishing_slots() {
        let mut info = crate::rom_registry::gbc::lookup_rom(&{
            let mut header = vec![0u8; 0x150];
            header[0x13F..0x143].copy_from_slice(b"BYTE");
            header[0x14A] = 1;
            header
        })
        .unwrap()
        .clone();
        let mut rom = vec![0xFFu8; 0x2000];
        // one Johto grass map, then every other list empty
        info.wild = 0x100;
        rom[0x100..0x100 + 47].fill(5);
        info.fishing = 0x400;
        rom[0x400..0x400 + 12 * 33].fill(7);
        rom[0x400 + 1] = 0; // first fishing slot is a time-of-day reference
        info.headbutt = 0x700;
        info.headbutt_areas = 1;
        info.bug_contest = 0x710;
        let tables: Vec<Table> = gen2_areas(&rom, &info).unwrap().into_iter().map(|a| a.table).collect();
        let grass: Vec<&Table> = tables.iter().filter(|t| t.kind == Kind::Grass).collect();
        assert_eq!(grass.len(), 3, "morning, day, night");
        assert_eq!(grass[1].slots[0].offset, 0x100 + 5 + 14 + 1);
        let fishing: Vec<&Table> = tables.iter().filter(|t| t.kind == Kind::Fishing).collect();
        assert_eq!(fishing.len(), 12 + 11);
        assert_eq!(fishing[0].slots.len(), 10, "the time-of-day reference slot is skipped");
    }
}
