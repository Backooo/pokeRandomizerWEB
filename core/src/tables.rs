//! Encounter tables described by where their species fields sit in the ROM, so DS generations
//! can share one randomizer (Gen 3 keeps its own, older code path).

use std::collections::HashSet;

use rand::rngs::StdRng;

use crate::species_pool::SpeciesPool;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Width {
    U16,
    /// DPPt store species as `u32`; only the low 16 bits are used.
    U32,
    /// Gen 5: species in the low 11 bits, forme above; writing clears the old forme.
    U16Forme,
    /// Gen 1 and 2: one byte.
    U8,
}

#[derive(Debug, Clone, Copy)]
pub struct Slot {
    pub offset: usize,
    pub width: Width,
}

/// Unique wild Pokémon hands out species in this order, grass first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Grass,
    Surfing,
    RockSmash,
    Fishing,
    /// Swarms, radio, headbutt trees, honey trees, contests.
    Special,
}

#[derive(Debug)]
pub struct Table {
    pub kind: Kind,
    pub slots: Vec<Slot>,
    /// Species this table must not get (Gen 1: Marowak in Pokémon Tower and fishing, where the
    /// game treats it as the ghost; FRLG: Unown, which freezes outside the Tanoby Ruins; Gen 4:
    /// Unown; B2W2 Hidden Hollows: the Unova species UPR leaves out).
    pub banned: Vec<u16>,
}

/// Grass rates in percent from Gen 3 on (12 slots), and the surfing rates (5 slots).
pub const GRASS_RATES: [u8; 12] = [20, 20, 10, 10, 10, 10, 5, 5, 4, 4, 1, 1];
pub const SURFING_RATES: [u8; 5] = [60, 30, 5, 4, 1];

/// A wild table and what a spoiler log shows about it.
pub struct Area<P> {
    pub table: Table,
    /// Where it is; each generation finds its map names differently.
    pub place: P,
    pub label: String,
    /// Each slot's minimum and maximum level byte; empty where the slots hold no levels.
    pub levels: Vec<(usize, usize)>,
    /// Each slot's chance in percent; empty where it isn't fixed.
    pub rates: &'static [u8],
}

impl<P> Area<P> {
    /// One entry per species, most likely first: summed chance and level range.
    pub fn summarize(&self, rom: &[u8], name: impl Fn(u16) -> String) -> String {
        let mut rows: Vec<(u16, u32, u8, u8)> = Vec::new(); // species, chance, min level, max level
        for (i, &slot) in self.table.slots.iter().enumerate() {
            if slot.offset + 2 > rom.len() {
                continue;
            }
            let species = read_species(rom, slot);
            let rate = self.rates.get(i).copied().unwrap_or(0) as u32;
            let (min, max) = self.levels.get(i).map_or((0, 0), |&(min, max)| {
                (rom.get(min).copied().unwrap_or(0), rom.get(max).copied().unwrap_or(0))
            });
            match rows.iter_mut().find(|row| row.0 == species) {
                Some(row) => {
                    row.1 += rate;
                    row.2 = row.2.min(min);
                    row.3 = row.3.max(max);
                }
                None => rows.push((species, rate, min, max)),
            }
        }
        rows.sort_by_key(|row| std::cmp::Reverse(row.1)); // stable: equal chances keep their slot order
        rows.iter()
            .map(|&(species, chance, min, max)| {
                let mut entry = name(species);
                if !self.rates.is_empty() {
                    entry += &format!(" {chance}%");
                }
                if !self.levels.is_empty() {
                    entry += &if min == max { format!(" Lv{min}") } else { format!(" Lv{min}-{max}") };
                }
                entry
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
}

pub fn read_species(rom: &[u8], slot: Slot) -> u16 {
    if slot.width == Width::U8 {
        return rom[slot.offset] as u16;
    }
    let raw = u16::from_le_bytes([rom[slot.offset], rom[slot.offset + 1]]);
    if slot.width == Width::U16Forme { raw & 0x7FF } else { raw }
}

fn write_species(rom: &mut [u8], slot: Slot, species: u16) {
    if slot.width == Width::U8 {
        rom[slot.offset] = species as u8;
        return;
    }
    rom[slot.offset..slot.offset + 2].copy_from_slice(&species.to_le_bytes());
    if slot.width == Width::U32 {
        rom[slot.offset + 2..slot.offset + 4].fill(0);
    }
}

/// Every slot independently, or with `unique` the way Gen 3's unique wild Pokémon works: no
/// species in two tables while the pool lasts, each original species in a table keeps one
/// replacement.
pub fn randomize_tables(rom: &mut [u8], tables: &[Table], pool: &SpeciesPool, rng: &mut StdRng, unique: bool) {
    // a banned species leaves the pool, so no fallback (legendary kind, used up) can bring it back
    let banned_pool = |table: &Table| (!table.banned.is_empty()).then(|| pool.without(&table.banned));
    if !unique {
        for table in tables {
            let without = banned_pool(table);
            let pool = without.as_ref().unwrap_or(pool);
            for &slot in &table.slots {
                let original = read_species(rom, slot);
                write_species(rom, slot, pool.pick(original, rng));
            }
        }
        return;
    }
    let mut ordered: Vec<&Table> = tables.iter().collect();
    ordered.sort_by_key(|t| t.kind); // stable: map order stays within a kind
    let mut used: HashSet<u16> = HashSet::new();
    for table in ordered {
        let without = banned_pool(table);
        let pool = without.as_ref().unwrap_or(pool);
        let mut replacements: Vec<(u16, u16)> = Vec::new();
        for &slot in &table.slots {
            let original = read_species(rom, slot);
            let replacement = match replacements.iter().find(|(o, _)| *o == original) {
                Some(&(_, r)) => r,
                None => {
                    if pool.species().iter().all(|s| used.contains(s)) {
                        used.clear();
                    }
                    let r = pool.pick_where(original, rng, |s| !used.contains(&s));
                    used.insert(r);
                    replacements.push((original, r));
                    r
                }
            };
            write_species(rom, slot, replacement);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    fn tables() -> (Vec<u8>, Vec<Table>) {
        // two grass tables with species 1, 1, 2 (u16) and one surf table with 1 (u32)
        let mut rom = vec![0u8; 32];
        for (i, s) in [1u16, 1, 2, 1, 1, 2].iter().enumerate() {
            rom[i * 2..i * 2 + 2].copy_from_slice(&s.to_le_bytes());
        }
        rom[20..24].copy_from_slice(&1u32.to_le_bytes());
        let slot = |offset, width| Slot { offset, width };
        let tables = vec![
            Table { banned: Vec::new(), kind: Kind::Surfing, slots: vec![slot(20, Width::U32)] },
            Table { banned: Vec::new(), kind: Kind::Grass, slots: (0..3).map(|i| slot(i * 2, Width::U16)).collect() },
            Table { banned: Vec::new(), kind: Kind::Grass, slots: (3..6).map(|i| slot(i * 2, Width::U16)).collect() },
        ];
        (rom, tables)
    }

    #[test]
    fn unique_mode_keeps_slot_structure_and_never_repeats_while_the_pool_lasts() {
        let pool = SpeciesPool::uniform((10..30).collect());
        let (mut rom, tables) = tables();
        randomize_tables(&mut rom, &tables, &pool, &mut StdRng::seed_from_u64(4), true);
        let s: Vec<u16> = (0..6).map(|i| read_species(&rom, Slot { offset: i * 2, width: Width::U16 })).collect();
        assert_eq!(s[0], s[1], "one original species keeps one replacement inside a table");
        let surf = read_species(&rom, Slot { offset: 20, width: Width::U32 });
        let all: HashSet<u16> = [s[0], s[2], s[3], s[5], surf].into_iter().collect();
        assert_eq!(all.len(), 5, "no species in two tables");
        assert_eq!(&rom[22..24], &[0, 0], "u32 slots keep a clean high half");
    }

    #[test]
    fn a_summary_merges_slots_of_one_species_and_orders_by_chance() {
        let (rom, tables) = tables();
        let mut rom = rom;
        rom[30] = 3;
        rom[31] = 5;
        let table = Table { banned: Vec::new(), kind: Kind::Grass, slots: tables[1].slots.clone() };
        let area = Area { table, place: (), label: String::new(), levels: vec![(30, 30), (30, 31), (31, 31)], rates: &[10, 10, 30] };
        assert_eq!(area.summarize(&rom, |s| format!("#{s}")), "#2 30% Lv5, #1 20% Lv3-5");
        let plain = Area { levels: Vec::new(), rates: &[], ..area };
        assert_eq!(plain.summarize(&rom, |s| format!("#{s}")), "#1, #2");
    }

    #[test]
    fn normal_mode_draws_every_slot_from_the_pool() {
        let pool = SpeciesPool::uniform(vec![7, 8]);
        let (mut rom, tables) = tables();
        randomize_tables(&mut rom, &tables, &pool, &mut StdRng::seed_from_u64(1), false);
        for slot in tables.iter().flat_map(|t| &t.slots) {
            assert!([7, 8].contains(&read_species(&rom, *slot)));
        }
    }

    #[test]
    fn a_banned_species_never_lands_in_its_table_even_when_it_is_the_last_one_unused() {
        // 7 goes to the surf table first; the grass tables then have only the banned 8 unused
        let pool = SpeciesPool::uniform(vec![7, 8]);
        for unique in [false, true] {
            for seed in 0..20 {
                let (mut rom, mut tables) = tables();
                for table in &mut tables {
                    table.banned = if table.kind == Kind::Grass { vec![8] } else { Vec::new() };
                }
                randomize_tables(&mut rom, &tables, &pool, &mut StdRng::seed_from_u64(seed), unique);
                assert!(tables[1..].iter().flat_map(|t| &t.slots).all(|s| read_species(&rom, *s) == 7), "seed {seed}");
            }
        }
    }
}
