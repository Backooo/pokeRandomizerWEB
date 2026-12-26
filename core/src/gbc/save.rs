//! Game Boy saves (Gen 1 and 2): the 32 KB cartridge RAM. Layouts, checksums and the Gen 2
//! backup copy come from PKHeX (`SAV1Offsets`, `SAV2Offsets`, `SAV2.cs`). A save doesn't name
//! its game, so each layout's checksum is tried, the 16-bit Gen 2 ones first.

use std::ops::Range;

use crate::SaveFile;
use crate::gen3::save::MAX_MONEY;

const SAVE_SIZE: usize = 0x8000;
const PARTY_SIZE: usize = 6;
const LIST_END: u8 = 0xFF;
const EGG: u8 = 0xFD;
/// Gen 1 keeps the level twice; a Pokémon going into a box takes its party level along
/// (pokered `_MoveMon`).
const GEN1_BOX_LEVEL: usize = 3;
const GEN1_PARTY_LEVEL: usize = 33;
const GEN1_RARE_CANDY: u8 = 0x28;
const GEN2_RARE_CANDY: u8 = 0x20;
const MAX_ITEM_QUANTITY: u8 = 99;
const PC_ITEM_CAPACITY: usize = 50;

struct Layout {
    name: &'static str,
    gen1: bool,
    japanese: bool,
    money: usize,
    party: usize,
    /// The active box. Gen 1 loads it from here; Gen 2 keeps only a working copy here and
    /// loads the box from its slot in RAM banks 2 and 3 (pokecrystal `LoadBox`).
    current_box: usize,
    /// The PC item list: count, (item, quantity) pairs, `0xFF`.
    pc_items: usize,
    /// Gen 2: the current box number (`wCurBox`), which picks that slot.
    box_number: Option<usize>,
    /// Gen 1 stores the complement of the byte sum once, Gen 2 the 16-bit sum twice.
    checksummed: Range<usize>,
    checksums: &'static [usize],
    /// Gen 2's backup of the checksummed data: (start, end, destination).
    backup: &'static [(usize, usize, usize)],
}

const LAYOUTS: [Layout; 6] = [
    Layout {
        name: "Gold/Silver",
        gen1: false,
        japanese: false,
        money: 0x23DB,
        party: 0x288A,
        current_box: 0x2D6C,
        pc_items: 0x247E,
        box_number: Some(0x2724),
        checksummed: 0x2009..0x2D69,
        checksums: &[0x2D69, 0x7E6D],
        backup: &[
            (0x2009, 0x222F, 0x15C7),
            (0x222F, 0x23D9, 0x3D69),
            (0x23D9, 0x2856, 0x0C6B),
            (0x2856, 0x288A, 0x7E39),
            (0x288A, 0x2D69, 0x10E8),
        ],
    },
    Layout {
        name: "Crystal",
        gen1: false,
        japanese: false,
        money: 0x23DC,
        party: 0x2865,
        current_box: 0x2D10,
        pc_items: 0x247F,
        box_number: Some(0x2700),
        checksummed: 0x2009..0x2B83,
        checksums: &[0x2D0D, 0x1F0D],
        backup: &[(0x2009, 0x2B83, 0x1209)],
    },
    Layout {
        name: "Gold/Silver (Japanese)",
        gen1: false,
        japanese: true,
        money: 0x23BC,
        party: 0x283E,
        current_box: 0x2D10,
        pc_items: 0x245F,
        box_number: Some(0x2705),
        checksummed: 0x2009..0x2C8C,
        checksums: &[0x2D0D, 0x7F0D],
        backup: &[(0x2009, 0x2C8C, 0x7209)],
    },
    Layout {
        name: "Crystal (Japanese)",
        gen1: false,
        japanese: true,
        money: 0x23BE,
        party: 0x281A,
        current_box: 0x2D10,
        pc_items: 0x2461,
        box_number: Some(0x26E2),
        checksummed: 0x2009..0x2AE3,
        checksums: &[0x2D0D, 0x7F0D],
        backup: &[(0x2009, 0x2AE3, 0x7209)],
    },
    Layout {
        name: "Red/Blue/Yellow",
        gen1: true,
        japanese: false,
        money: 0x25F3,
        party: 0x2F2C,
        current_box: 0x30C0,
        pc_items: 0x27E6,
        box_number: None,
        checksummed: 0x2598..0x3523,
        checksums: &[0x3523],
        backup: &[],
    },
    Layout {
        name: "Red/Green/Blue/Yellow (Japanese)",
        gen1: true,
        japanese: true,
        money: 0x25EE,
        party: 0x2ED5,
        current_box: 0x302D,
        pc_items: 0x27DC,
        box_number: None,
        checksummed: 0x2598..0x3594,
        checksums: &[0x3594],
        backup: &[],
    },
];

/// A Pokémon list as the games store it: count, species bytes ended by `0xFF`, the Pokémon,
/// then their trainer names and nicknames.
struct List {
    start: usize,
    capacity: usize,
    mon_size: usize,
    name_len: usize,
}

/// One list entry: the species byte (`EGG` for an egg in Gen 2), the Pokémon, two names.
type Entry = (u8, Vec<u8>, Vec<u8>, Vec<u8>);

impl List {
    fn species(&self, i: usize) -> usize {
        self.start + 1 + i
    }

    fn mon(&self, i: usize) -> usize {
        self.species(self.capacity + 1) + i * self.mon_size
    }

    fn trainer_name(&self, i: usize) -> usize {
        self.mon(self.capacity) + i * self.name_len
    }

    fn nickname(&self, i: usize) -> usize {
        self.trainer_name(self.capacity) + i * self.name_len
    }

    fn len(&self) -> usize {
        self.nickname(self.capacity) - self.start
    }

    fn count(&self, bytes: &[u8]) -> usize {
        bytes[self.start] as usize
    }

    fn is_valid(&self, bytes: &[u8]) -> bool {
        let count = self.count(bytes);
        count <= self.capacity && bytes[self.species(count)] == LIST_END
    }

    fn entries(&self, bytes: &[u8]) -> Vec<Entry> {
        let slice = |at: usize, len: usize| bytes[at..at + len].to_vec();
        (0..self.count(bytes))
            .map(|i| (bytes[self.species(i)], slice(self.mon(i), self.mon_size), slice(self.trainer_name(i), self.name_len), slice(self.nickname(i), self.name_len)))
            .collect()
    }

    /// Writes the list; slots after the last entry are cleared.
    fn write(&self, bytes: &mut [u8], entries: &[Entry]) {
        bytes[self.start] = entries.len() as u8;
        bytes[self.species(0)..self.mon(0)].fill(LIST_END);
        bytes[self.mon(0)..self.nickname(self.capacity)].fill(0);
        for (i, (species, mon, trainer_name, nickname)) in entries.iter().enumerate() {
            bytes[self.species(i)] = *species;
            bytes[self.mon(i)..self.mon(i) + self.mon_size].copy_from_slice(&mon[..self.mon_size]);
            bytes[self.trainer_name(i)..][..self.name_len].copy_from_slice(trainer_name);
            bytes[self.nickname(i)..][..self.name_len].copy_from_slice(nickname);
        }
    }
}

impl Layout {
    fn name_len(&self) -> usize {
        if self.japanese { 6 } else { 11 }
    }

    fn party(&self) -> List {
        List { start: self.party, capacity: PARTY_SIZE, mon_size: if self.gen1 { 44 } else { 48 }, name_len: self.name_len() }
    }

    /// The box the game loads as the current one (see `current_box`).
    fn current_box(&self, bytes: &[u8]) -> List {
        let capacity = if self.japanese { 30 } else { 20 };
        let mut list = List { start: self.current_box, capacity, mon_size: if self.gen1 { 33 } else { 32 }, name_len: self.name_len() };
        if let Some(number) = self.box_number {
            // PKHeX `SAV2.GetBoxRawDataOffset`; an invalid number means box 1, as in `GetBoxAddress`
            let (boxes, in_bank_2) = if self.japanese { (9, 6) } else { (14, 7) };
            let number = Some(bytes[number] as usize).filter(|&n| n < boxes).unwrap_or(0);
            let stride = list.len() + 2;
            list.start = if number < in_bank_2 { 0x4000 + number * stride } else { 0x6000 + (number - in_bank_2) * stride };
        }
        list
    }

    fn sum(&self, bytes: &[u8]) -> u16 {
        bytes[self.checksummed.clone()].iter().fold(0u16, |sum, &b| sum.wrapping_add(b as u16))
    }

    fn matches(&self, bytes: &[u8]) -> bool {
        let sum = self.sum(bytes);
        let stored = self.checksums[0];
        let checksum_ok = if self.gen1 { bytes[stored] == !(sum as u8) } else { u16::from_le_bytes([bytes[stored], bytes[stored + 1]]) == sum };
        checksum_ok && self.party().is_valid(bytes) && self.current_box(bytes).is_valid(bytes)
    }

    fn is_fainted(&self, (species, mon, ..): &Entry) -> bool {
        let hp = if self.gen1 { 1 } else { 0x22 };
        (self.gen1 || *species != EGG) && mon[hp] == 0 && mon[hp + 1] == 0
    }
}

pub struct Save {
    bytes: Vec<u8>,
    layout: &'static Layout,
}

impl Save {
    pub fn parse(bytes: Vec<u8>) -> Result<Save, &'static str> {
        if bytes.len() < SAVE_SIZE {
            return Err("This isn't a Gen 1 or Gen 2 save file (too small).");
        }
        let layout = LAYOUTS.iter().find(|layout| layout.matches(&bytes)).ok_or("No valid Gen 1 or Gen 2 save found in this file.")?;
        Ok(Save { bytes, layout })
    }

    fn fix_checksums(&mut self) {
        let layout = self.layout;
        let sum = layout.sum(&self.bytes);
        for &position in layout.checksums {
            if layout.gen1 {
                self.bytes[position] = !(sum as u8);
            } else {
                self.bytes[position..position + 2].copy_from_slice(&sum.to_le_bytes());
            }
        }
        for &(start, end, destination) in layout.backup {
            self.bytes.copy_within(start..end, destination);
        }
    }
}

impl SaveFile for Save {
    fn game(&self) -> &'static str {
        self.layout.name
    }

    /// Gen 1 stores six BCD digits, Gen 2 a 24-bit big-endian number.
    fn money(&self) -> u32 {
        let raw = &self.bytes[self.layout.money..][..3];
        if self.layout.gen1 {
            raw.iter().fold(0, |money, &b| money * 100 + (b >> 4) as u32 * 10 + (b & 0xF) as u32)
        } else {
            raw.iter().fold(0, |money, &b| money << 8 | b as u32)
        }
    }

    fn set_money(&mut self, money: u32) {
        let money = money.min(MAX_MONEY);
        let raw = if self.layout.gen1 {
            [money / 10000, money / 100 % 100, money % 100].map(|pair| (((pair / 10) << 4) | (pair % 10)) as u8)
        } else {
            [(money >> 16) as u8, (money >> 8) as u8, money as u8]
        };
        self.bytes[self.layout.money..][..3].copy_from_slice(&raw);
        self.fix_checksums();
    }

    fn party_summary(&self) -> (usize, usize) {
        let party = self.layout.party().entries(&self.bytes);
        (party.len(), party.iter().filter(|entry| self.layout.is_fainted(entry)).count())
    }

    /// Moves every fainted party Pokémon into the current PC box. The save stays untouched on error.
    fn box_fainted(&mut self) -> Result<usize, &'static str> {
        let (party, current_box) = (self.layout.party(), self.layout.current_box(&self.bytes));
        let (fainted, alive): (Vec<_>, Vec<_>) = party.entries(&self.bytes).into_iter().partition(|entry| self.layout.is_fainted(entry));
        if fainted.is_empty() {
            return Ok(0);
        }
        if alive.is_empty() {
            return Err("Every Pokémon in the party fainted, so that run is over.");
        }
        let mut boxed = current_box.entries(&self.bytes);
        if boxed.len() + fainted.len() > current_box.capacity {
            return Err("The active PC box is full. Switch boxes in the game, save, and try again.");
        }
        for (species, mut mon, trainer_name, nickname) in fainted.iter().cloned() {
            if self.layout.gen1 {
                mon[GEN1_BOX_LEVEL] = mon[GEN1_PARTY_LEVEL];
            }
            boxed.push((species, mon, trainer_name, nickname));
        }
        current_box.write(&mut self.bytes, &boxed);
        // Gen 2's working copy follows, as the game's own save does (pokecrystal `SaveBox`)
        self.bytes.copy_within(current_box.start..current_box.start + current_box.len(), self.layout.current_box);
        party.write(&mut self.bytes, &alive);
        self.fix_checksums();
        Ok(fainted.len())
    }

    /// Fills the Rare Candy stack in the PC, or adds one at the end of the item list.
    fn add_rare_candies(&mut self) -> Result<(), &'static str> {
        let (list, candy) = (self.layout.pc_items, if self.layout.gen1 { GEN1_RARE_CANDY } else { GEN2_RARE_CANDY });
        let count = self.bytes[list] as usize;
        let slot = match (0..count).find(|&i| self.bytes[list + 1 + 2 * i] == candy) {
            Some(i) => i,
            None if count < PC_ITEM_CAPACITY => {
                self.bytes[list] += 1;
                self.bytes[list + 1 + 2 * (count + 1)] = LIST_END;
                count
            }
            None => return Err("The PC item storage is full."),
        };
        self.bytes[list + 1 + 2 * slot..][..2].copy_from_slice(&[candy, MAX_ITEM_QUANTITY]);
        self.fix_checksums();
        Ok(())
    }

    fn into_bytes(self: Box<Self>) -> Vec<u8> {
        self.bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty save of `layout`, with a party of (species, hp, level).
    fn save_with_party(layout: &'static Layout, party: &[(u8, u16, u8)]) -> Save {
        let mut save = Save { bytes: vec![0; SAVE_SIZE + 0x30], layout };
        let list = layout.party();
        let entries: Vec<Entry> = party
            .iter()
            .enumerate()
            .map(|(i, &(species, hp, level))| {
                let mut mon = vec![0; list.mon_size];
                mon[0] = species;
                let at = if layout.gen1 { 1 } else { 0x22 };
                mon[at..at + 2].copy_from_slice(&hp.to_be_bytes());
                mon[if layout.gen1 { GEN1_PARTY_LEVEL } else { 31 }] = level;
                (species, mon, vec![0x80 + i as u8; list.name_len], vec![0x90 + i as u8; list.name_len])
            })
            .collect();
        list.write(&mut save.bytes, &entries);
        layout.current_box(&save.bytes).write(&mut save.bytes, &[]);
        save.fix_checksums();
        save
    }

    #[test]
    fn every_layout_is_told_apart_by_its_checksum() {
        for layout in &LAYOUTS {
            let save = save_with_party(layout, &[(25, 20, 5)]);
            let parsed = Save::parse(save.bytes).unwrap();
            assert_eq!(parsed.game(), layout.name);
            assert_eq!(parsed.party_summary(), (1, 0));
        }
    }

    #[test]
    fn fainted_pokemon_go_to_the_active_box_with_their_names() {
        for layout in &LAYOUTS {
            let mut save = save_with_party(layout, &[(1, 0, 7), (2, 12, 8), (3, 0, 9)]);
            assert_eq!(save.party_summary(), (3, 2));
            assert_eq!(save.box_fainted(), Ok(2));

            let save = Save::parse(save.bytes).unwrap();
            let party = layout.party().entries(&save.bytes);
            assert_eq!(party.len(), 1);
            assert_eq!((party[0].0, party[0].2[0], party[0].3[0]), (2, 0x81, 0x91));
            let current_box = layout.current_box(&save.bytes);
            let boxed = current_box.entries(&save.bytes);
            assert_eq!(boxed.iter().map(|entry| (entry.0, entry.2[0], entry.3[0])).collect::<Vec<_>>(), [(1, 0x80, 0x90), (3, 0x82, 0x92)]);
            if layout.gen1 {
                assert_eq!(boxed[1].1[GEN1_BOX_LEVEL], 9, "the box level follows the party level");
            }
            for &(start, end, destination) in layout.backup {
                assert_eq!(save.bytes[start..end], save.bytes[destination..destination + end - start], "the backup copy follows");
            }
            let copy = layout.current_box;
            assert_eq!(save.bytes[current_box.start..][..current_box.len()], save.bytes[copy..copy + current_box.len()], "the working copy follows");
        }
    }

    #[test]
    fn gen_2_boxes_go_into_the_slot_the_game_loads() {
        // Crystal box 10 is the third slot in bank 3; box 1 when the number is out of range
        for (number, slot) in [(9, 0x6000 + 2 * 0x450), (14, 0x4000)] {
            let crystal = &LAYOUTS[1];
            let mut save = save_with_party(crystal, &[(152, 0, 5), (155, 20, 5)]);
            save.bytes[0x2700] = number;
            crystal.current_box(&save.bytes).write(&mut save.bytes, &[]);
            save.fix_checksums();
            assert_eq!(save.box_fainted(), Ok(1));
            assert_eq!(save.bytes[slot..slot + 2], [1, 152]);
            assert_eq!(save.bytes[0x2D10..0x2D12], [1, 152]);
        }
    }

    #[test]
    fn eggs_never_count_as_fainted_and_a_full_box_leaves_the_save_alone() {
        let crystal = &LAYOUTS[1];
        let mut save = save_with_party(crystal, &[(EGG, 0, 5), (152, 0, 5), (155, 20, 5)]);
        assert_eq!(save.party_summary(), (3, 1));
        let full = vec![(1, vec![0; 32], vec![0; 11], vec![0; 11]); 20];
        crystal.current_box(&save.bytes).write(&mut save.bytes, &full);
        let before = save.bytes.clone();
        assert!(save.box_fainted().is_err());
        assert_eq!(save.bytes, before);
    }

    #[test]
    fn money_is_bcd_in_gen_1_and_binary_in_gen_2() {
        let mut red = save_with_party(&LAYOUTS[4], &[(0x99, 20, 5)]);
        red.set_money(123_456);
        assert_eq!(red.bytes[0x25F3..0x25F6], [0x12, 0x34, 0x56]);
        let mut gold = save_with_party(&LAYOUTS[0], &[(25, 20, 5)]);
        gold.set_money(1_000_000);
        assert_eq!(gold.bytes[0x23DB..0x23DE], [0x0F, 0x42, 0x3F], "capped at 999,999");
        for save in [red, gold] {
            let money = save.money();
            assert_eq!(Save::parse(save.bytes).unwrap().money(), money);
        }
    }

    #[test]
    fn rare_candies_join_the_pc_items_once() {
        for layout in &LAYOUTS {
            let mut save = save_with_party(layout, &[(25, 20, 5)]);
            let list = layout.pc_items;
            save.bytes[list..list + 4].copy_from_slice(&[1, 0x14, 1, LIST_END]); // one Potion-like item
            save.fix_checksums();
            save.add_rare_candies().unwrap();
            save.add_rare_candies().unwrap();
            let candy = if layout.gen1 { GEN1_RARE_CANDY } else { GEN2_RARE_CANDY };
            let reparsed = Save::parse(save.bytes).expect("checksums must still be valid");
            assert_eq!(&reparsed.bytes[list..list + 6], &[2, 0x14, 1, candy, MAX_ITEM_QUANTITY, LIST_END], "{}", layout.name);
        }
    }

    #[test]
    fn blank_ram_is_not_a_save() {
        assert!(Save::parse(vec![0; SAVE_SIZE]).is_err());
    }
}
