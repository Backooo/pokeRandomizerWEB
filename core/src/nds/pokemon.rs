//! What Gen 4 and Gen 5 store the same way: species are National Dex numbers, base stats sit in
//! one NARC member per species, scripted encounters name their species in the `Scripts` NARC.

use std::ops::Range;

use rand::rngs::StdRng;

use super::{NdsRom, NdsView};
use crate::Options;
use crate::bytes::{read_u16, write_u16};
use crate::rom_registry::DsStatic;
use crate::species_pool::{LEGENDARIES, SpeciesPool};

/// Species `1..=count`; `stats_narc` is only read for similar strength.
pub fn species_pool(rom: &[u8], stats_narc: &str, count: u16, options: &Options) -> Result<SpeciesPool, String> {
    let species = (1..=count).filter(|s| !(options.ban_legendaries && LEGENDARIES.contains(s))).collect();
    let totals = if options.similar_strength {
        let members = NdsView { bytes: rom }.narc_members(stats_narc)?;
        // HP, Attack, Defense, Speed, Sp. Atk, Sp. Def come first
        let totals = (0..=count as usize)
            .map(|i| members.get(i).and_then(|m| rom.get(m.start..m.start + 6)).map(|s| s.iter().map(|&b| b as u16).sum()))
            .collect::<Option<Vec<u16>>>()
            .ok_or_else(|| format!("The base stats table is shorter than {count} Pokémon."))?;
        Some(totals)
    } else {
        None
    };
    Ok(SpeciesPool::new(species, totals, options.legendaries_stay_legendary.then(|| LEGENDARIES.to_vec())))
}

/// Where `len` bytes at a `(Scripts member, offset)` entry lie in the ROM, if inside the member.
pub fn script_position(scripts: &[Range<usize>], (member, offset): (u16, usize), len: usize) -> Option<usize> {
    let range = scripts.get(member as usize)?;
    (range.start + offset + len <= range.end).then_some(range.start + offset)
}

/// Each static encounter writes one new species to all its script places and resets its forme.
pub fn randomize_statics<'a>(
    nds: &mut NdsRom,
    scripts_narc: &str,
    statics: impl IntoIterator<Item = &'a DsStatic>,
    pool: &SpeciesPool,
    rng: &mut StdRng,
) -> Result<(), String> {
    let scripts = nds.view().narc_members(scripts_narc)?;
    let at = |entry, len| script_position(&scripts, entry, len);
    for encounter in statics {
        let Some(first) = at(encounter.species[0], 2) else { continue };
        let species = pool.pick(read_u16(&nds.bytes, first), rng);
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

/// A trainer and the start of each team entry; in both generations the entry has the level as a
/// `u16` at +2 and the species (forme above) at +4.
pub struct DsTrainer {
    /// The trainer's index, which is also its name's index in the text.
    pub index: usize,
    pub class: u8,
    pub team: Vec<usize>,
}

/// `TrainerData` member i: flags at 0 (1: moves, 2: items), class at 1, team size at 3;
/// `TrainerPokemon` member i: the team, `base_size` bytes per entry plus the item and moves.
/// Entries shorter than `needed` bytes are cut off. Member 0 is a placeholder.
pub fn trainers(view: NdsView, data_narc: &str, pokemon_narc: &str, base_size: usize, needed: usize) -> Result<Vec<DsTrainer>, String> {
    let rom = view.bytes;
    let trainers = view.narc_members(data_narc)?;
    let teams = view.narc_members(pokemon_narc)?;
    let mut list = Vec::new();
    for (index, (trainer, team)) in trainers.iter().zip(&teams).enumerate().skip(1) {
        if trainer.len() < 4 {
            continue;
        }
        let flags = rom[trainer.start];
        let size = base_size + if flags & 2 != 0 { 2 } else { 0 } + if flags & 1 != 0 { 8 } else { 0 };
        let entries = (0..rom[trainer.start + 3] as usize).map(|i| team.start + i * size).take_while(|&entry| entry + needed <= team.end);
        list.push(DsTrainer { index, class: rom[trainer.start + 1], team: entries.collect() });
    }
    Ok(list)
}
