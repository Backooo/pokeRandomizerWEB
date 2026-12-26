//! Gen 3 save files (128 KB flash): reading the party and money, boxing fainted Pokémon.
//!
//! Layout (pret/pokeemerald `save.c`): two slots of 14 sectors × 4 KB at `0x0000` and `0xE000`.
//! Each sector holds up to 3968 data bytes and a footer: section ID `u16` at `0xFF4`, checksum
//! `u16` at `0xFF6`, signature `0x08012025` at `0xFF8`, save counter `u32` at `0xFFC`. Sections are
//! stored rotated, so they are found by ID: 0 = SaveBlock2, 1–4 = SaveBlock1, 5–13 = PC boxes.
//! The slot with the higher counter is the current save.

use crate::SaveFile;
use crate::bytes::{read_u16, read_u32};
use crate::gen3::constants::{MAX_PC_ITEM_QUANTITY, RARE_CANDY};

const SECTOR_SIZE: usize = 0x1000;
const SECTOR_DATA_SIZE: usize = 3968;
const SECTIONS_PER_SLOT: usize = 14;
const SLOTS: [usize; 2] = [0x0000, 0xE000];
const SIGNATURE: u32 = 0x08012025;
const FIRST_SAVEBLOCK1_SECTION: usize = 1;
const FIRST_BOX_SECTION: usize = 5;

const PARTY_MON_SIZE: usize = 100;
const BOX_MON_SIZE: usize = 80; // the first 80 bytes of a party Pokémon
const PARTY_SIZE: usize = 6;
const BOXES: usize = 14;
const BOX_SLOTS: usize = 30;
const BOXES_OFFSET: usize = 4; // after `currentBox` and padding
const MON_FLAGS: usize = 19; // bit 2: egg
const MON_HP: usize = 86;
pub const MAX_MONEY: u32 = 999_999;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Game {
    RubySapphire,
    Emerald,
    FireRedLeafGreen,
}

impl Game {
    pub fn name(self) -> &'static str {
        match self {
            Game::RubySapphire => "Ruby/Sapphire",
            Game::Emerald => "Emerald",
            Game::FireRedLeafGreen => "FireRed/LeafGreen",
        }
    }

    /// `playerPartyCount` in SaveBlock1; the party follows 4 bytes later, money after the party.
    fn party_count_offset(self) -> usize {
        if self == Game::FireRedLeafGreen { 0x34 } else { 0x234 }
    }

    fn money_offset(self) -> usize {
        self.party_count_offset() + 4 + PARTY_SIZE * PARTY_MON_SIZE
    }

    /// `pcItems` in SaveBlock1 and its slots: (u16 item, u16 quantity), unencrypted.
    fn pc_items(self) -> (usize, usize) {
        if self == Game::FireRedLeafGreen { (0x298, 30) } else { (0x498, 50) }
    }

    /// Money is XORed with this SaveBlock2 value, except in Ruby/Sapphire.
    fn encryption_key_offset(self) -> Option<usize> {
        match self {
            Game::RubySapphire => None,
            Game::Emerald => Some(0xAC),
            Game::FireRedLeafGreen => Some(0xF20),
        }
    }
}

pub struct Save {
    bytes: Vec<u8>,
    /// File offset of each section ID's sector in the current slot.
    sections: [usize; SECTIONS_PER_SLOT],
    pub game: Game,
}

fn checksum(data: &[u8]) -> u16 {
    let sum = data.as_chunks::<4>().0.iter().fold(0u32, |sum, &word| sum.wrapping_add(u32::from_le_bytes(word)));
    ((sum >> 16) as u16).wrapping_add(sum as u16)
}

impl Save {
    pub fn parse(bytes: Vec<u8>) -> Result<Save, &'static str> {
        if bytes.len() < SLOTS[1] + SECTIONS_PER_SLOT * SECTOR_SIZE {
            return Err("This isn't a Gen 3 save file (too small).");
        }
        // a slot counts only if all 14 sections are there with valid checksums
        let read_slot = |slot: usize| -> Option<(u32, [usize; SECTIONS_PER_SLOT])> {
            let mut sections = [usize::MAX; SECTIONS_PER_SLOT];
            let mut counter = 0;
            for i in 0..SECTIONS_PER_SLOT {
                let sector = slot + i * SECTOR_SIZE;
                let id = read_u16(&bytes, sector + 0xFF4) as usize;
                let stored = read_u16(&bytes, sector + 0xFF6);
                if read_u32(&bytes, sector + 0xFF8) != SIGNATURE || id >= SECTIONS_PER_SLOT || sections[id] != usize::MAX {
                    return None;
                }
                if checksum(&bytes[sector..sector + SECTOR_DATA_SIZE]) != stored {
                    return None;
                }
                sections[id] = sector;
                counter = read_u32(&bytes, sector + 0xFFC);
            }
            Some((counter, sections))
        };
        let (_, sections) = match (read_slot(SLOTS[0]), read_slot(SLOTS[1])) {
            (Some(a), Some(b)) => if a.0 >= b.0 { a } else { b },
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => return Err("No valid Gen 3 save found in this file."),
        };
        // SaveBlock2 0xAC: 0 in Ruby/Sapphire, 1 in FireRed/LeafGreen, a random key in Emerald
        let game = match read_u32(&bytes, sections[0] + 0xAC) {
            0 => Game::RubySapphire,
            1 => Game::FireRedLeafGreen,
            _ => Game::Emerald,
        };
        Ok(Save { bytes, sections, game })
    }

    /// File offset of byte `offset` in the data spread over sections `first..`.
    fn position(&self, first_section: usize, offset: usize) -> usize {
        self.sections[first_section + offset / SECTOR_DATA_SIZE] + offset % SECTOR_DATA_SIZE
    }

    fn read(&self, first_section: usize, offset: usize, len: usize) -> Vec<u8> {
        (offset..offset + len).map(|o| self.bytes[self.position(first_section, o)]).collect()
    }

    fn write(&mut self, first_section: usize, offset: usize, data: &[u8]) {
        for (i, &byte) in data.iter().enumerate() {
            let position = self.position(first_section, offset + i);
            self.bytes[position] = byte;
        }
    }

    fn fix_checksums(&mut self) {
        for &sector in &self.sections {
            let sum = checksum(&self.bytes[sector..sector + SECTOR_DATA_SIZE]);
            self.bytes[sector + 0xFF6..sector + 0xFF8].copy_from_slice(&sum.to_le_bytes());
        }
    }

    fn key(&self) -> u32 {
        self.game.encryption_key_offset().map_or(0, |o| read_u32(&self.bytes, self.sections[0] + o))
    }

    fn party(&self) -> Vec<Vec<u8>> {
        let count_offset = self.game.party_count_offset();
        let count = (self.read(FIRST_SAVEBLOCK1_SECTION, count_offset, 1)[0] as usize).min(PARTY_SIZE);
        (0..count).map(|i| self.read(FIRST_SAVEBLOCK1_SECTION, count_offset + 4 + i * PARTY_MON_SIZE, PARTY_MON_SIZE)).collect()
    }
}

impl SaveFile for Save {
    fn game(&self) -> &'static str {
        self.game.name()
    }

    fn money(&self) -> u32 {
        let raw = self.read(FIRST_SAVEBLOCK1_SECTION, self.game.money_offset(), 4);
        u32::from_le_bytes(raw.try_into().unwrap()) ^ self.key()
    }

    fn set_money(&mut self, money: u32) {
        let stored = money.min(MAX_MONEY) ^ self.key();
        self.write(FIRST_SAVEBLOCK1_SECTION, self.game.money_offset(), &stored.to_le_bytes());
        self.fix_checksums();
    }

    fn party_summary(&self) -> (usize, usize) {
        let party = self.party();
        (party.len(), party.iter().filter(|mon| is_fainted(mon)).count())
    }

    /// Moves every fainted party Pokémon into the first free PC box slots and closes the gaps in
    /// the party. Returns how many were moved. The save stays untouched on error.
    fn box_fainted(&mut self) -> Result<usize, &'static str> {
        let party = self.party();
        let (fainted, alive): (Vec<_>, Vec<_>) = party.into_iter().partition(|mon| is_fainted(mon));
        if fainted.is_empty() {
            return Ok(0);
        }
        if alive.is_empty() {
            return Err("Every Pokémon in the party fainted, so that run is over.");
        }
        let free_slots: Vec<usize> = (0..BOXES * BOX_SLOTS)
            .map(|slot| BOXES_OFFSET + slot * BOX_MON_SIZE)
            .filter(|&offset| self.read(FIRST_BOX_SECTION, offset, BOX_MON_SIZE).iter().all(|&b| b == 0))
            .take(fainted.len())
            .collect();
        if free_slots.len() < fainted.len() {
            return Err("The PC boxes are full.");
        }
        for (mon, &offset) in fainted.iter().zip(&free_slots) {
            self.write(FIRST_BOX_SECTION, offset, &mon[..BOX_MON_SIZE]);
        }
        let count_offset = self.game.party_count_offset();
        for slot in 0..PARTY_SIZE {
            let mon = alive.get(slot).cloned().unwrap_or_else(|| vec![0; PARTY_MON_SIZE]);
            self.write(FIRST_SAVEBLOCK1_SECTION, count_offset + 4 + slot * PARTY_MON_SIZE, &mon);
        }
        self.write(FIRST_SAVEBLOCK1_SECTION, count_offset, &[alive.len() as u8]);
        self.fix_checksums();
        Ok(fainted.len())
    }

    /// Fills the Rare Candy stack in the PC, or starts one in its first free slot.
    fn add_rare_candies(&mut self) -> Result<(), &'static str> {
        let (list, slots) = self.game.pc_items();
        let items: Vec<u16> = (0..slots).map(|i| read_u16(&self.read(FIRST_SAVEBLOCK1_SECTION, list + 4 * i, 2), 0)).collect();
        let slot = items
            .iter()
            .position(|&item| item == RARE_CANDY)
            .or_else(|| items.iter().position(|&item| item == 0))
            .ok_or("The PC item storage is full.")?;
        let entry = [RARE_CANDY.to_le_bytes(), MAX_PC_ITEM_QUANTITY.to_le_bytes()].concat();
        self.write(FIRST_SAVEBLOCK1_SECTION, list + 4 * slot, &entry);
        self.fix_checksums();
        Ok(())
    }

    fn into_bytes(self: Box<Self>) -> Vec<u8> {
        self.bytes
    }
}

fn is_fainted(mon: &[u8]) -> bool {
    let is_egg = mon[MON_FLAGS] & 0b100 != 0;
    !is_egg && read_u16(mon, MON_HP) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A save with one valid slot: every section empty except what `fill` writes.
    fn blank_save(game_code: u32) -> Vec<u8> {
        let mut bytes = vec![0xFF; 0x20000];
        for id in 0..SECTIONS_PER_SLOT {
            // store the sections rotated by 3, as the game does after a few saves
            let sector = SLOTS[1] + ((id + 3) % SECTIONS_PER_SLOT) * SECTOR_SIZE;
            bytes[sector..sector + SECTOR_SIZE].fill(0);
            bytes[sector + 0xFF4..sector + 0xFF6].copy_from_slice(&(id as u16).to_le_bytes());
            bytes[sector + 0xFF8..sector + 0xFFC].copy_from_slice(&SIGNATURE.to_le_bytes());
            bytes[sector + 0xFFC..sector + 0x1000].copy_from_slice(&7u32.to_le_bytes());
            if id == 0 {
                bytes[sector + 0xAC..sector + 0xB0].copy_from_slice(&game_code.to_le_bytes());
            }
        }
        let mut save = Save::parse_unchecked(bytes);
        save.fix_checksums();
        save.bytes
    }

    impl Save {
        fn parse_unchecked(bytes: Vec<u8>) -> Save {
            let mut sections = [0; SECTIONS_PER_SLOT];
            for i in 0..SECTIONS_PER_SLOT {
                let sector = SLOTS[1] + i * SECTOR_SIZE;
                sections[read_u16(&bytes, sector + 0xFF4) as usize] = sector;
            }
            Save { bytes, sections, game: Game::Emerald }
        }
    }

    fn party_mon(tag: u8, hp: u16, egg: bool) -> Vec<u8> {
        let mut mon = vec![tag; PARTY_MON_SIZE];
        mon[MON_FLAGS] = if egg { 0b110 } else { 0b010 };
        mon[MON_HP..MON_HP + 2].copy_from_slice(&hp.to_le_bytes());
        mon
    }

    fn with_party(game_code: u32, party: &[Vec<u8>]) -> Save {
        let mut save = Save::parse(blank_save(game_code)).unwrap();
        let count_offset = save.game.party_count_offset();
        save.write(FIRST_SAVEBLOCK1_SECTION, count_offset, &[party.len() as u8]);
        for (i, mon) in party.iter().enumerate() {
            save.write(FIRST_SAVEBLOCK1_SECTION, count_offset + 4 + i * PARTY_MON_SIZE, mon);
        }
        save.fix_checksums();
        save
    }

    #[test]
    fn tells_the_games_apart_by_the_saveblock2_game_code() {
        assert_eq!(Save::parse(blank_save(0)).unwrap().game, Game::RubySapphire);
        assert_eq!(Save::parse(blank_save(1)).unwrap().game, Game::FireRedLeafGreen);
        assert_eq!(Save::parse(blank_save(0x1234_5678)).unwrap().game, Game::Emerald);
    }

    #[test]
    fn rejects_files_without_a_valid_slot() {
        assert!(Save::parse(vec![0; 100]).is_err());
        let mut broken = blank_save(0);
        broken[SLOTS[1] + 10] ^= 1; // one flipped bit breaks a checksum
        assert!(Save::parse(broken).is_err());
    }

    #[test]
    fn boxes_fainted_mons_keeps_eggs_and_survivors_in_order() {
        for game_code in [0, 1, 0x55AA_55AA] {
            let party = [party_mon(1, 0, false), party_mon(2, 20, false), party_mon(3, 0, true), party_mon(4, 0, false)];
            let mut save = with_party(game_code, &party);

            assert_eq!(save.party_summary(), (4, 2));
            assert_eq!(save.box_fainted(), Ok(2));

            let reparsed = Save::parse(save.bytes).expect("checksums must still be valid");
            let party_now = reparsed.party();
            assert_eq!(party_now.len(), 2);
            assert_eq!((party_now[0][0], party_now[1][0]), (2, 3), "survivor and egg move up");
            assert_eq!(reparsed.read(FIRST_BOX_SECTION, BOXES_OFFSET, BOX_MON_SIZE), party[0][..BOX_MON_SIZE].to_vec());
            assert_eq!(reparsed.read(FIRST_BOX_SECTION, BOXES_OFFSET + BOX_MON_SIZE, BOX_MON_SIZE), party[3][..BOX_MON_SIZE].to_vec());
            let empty_slot = reparsed.game.party_count_offset() + 4 + 2 * PARTY_MON_SIZE;
            assert!(reparsed.read(FIRST_SAVEBLOCK1_SECTION, empty_slot, PARTY_MON_SIZE).iter().all(|&b| b == 0));
        }
    }

    #[test]
    fn a_box_mon_that_straddles_two_sectors_is_written_to_both() {
        // box slot 49 starts at 4 + 49 * 80 = 3924 and ends at 4004, past the 3968-byte sector
        let mut save = with_party(0, &[party_mon(1, 20, false)]);
        for slot in 0..49 {
            save.write(FIRST_BOX_SECTION, BOXES_OFFSET + slot * BOX_MON_SIZE, &[9; BOX_MON_SIZE]);
        }
        let mut save = with_party_on(save, &[party_mon(1, 20, false), party_mon(7, 0, false)]);
        assert_eq!(save.box_fainted(), Ok(1));
        let reparsed = Save::parse(save.bytes).unwrap();
        let expected = party_mon(7, 0, false)[..BOX_MON_SIZE].to_vec();
        assert_eq!(reparsed.read(FIRST_BOX_SECTION, BOXES_OFFSET + 49 * BOX_MON_SIZE, BOX_MON_SIZE), expected);
    }

    fn with_party_on(mut save: Save, party: &[Vec<u8>]) -> Save {
        let count_offset = save.game.party_count_offset();
        save.write(FIRST_SAVEBLOCK1_SECTION, count_offset, &[party.len() as u8]);
        for (i, mon) in party.iter().enumerate() {
            save.write(FIRST_SAVEBLOCK1_SECTION, count_offset + 4 + i * PARTY_MON_SIZE, mon);
        }
        save.fix_checksums();
        save
    }

    #[test]
    fn refuses_to_box_the_whole_party() {
        let mut save = with_party(0, &[party_mon(1, 0, false)]);
        let before = save.bytes.clone();
        assert!(save.box_fainted().is_err());
        assert!(save.bytes == before, "a refused edit must not change the save");
    }

    #[test]
    fn money_round_trips_with_and_without_the_key() {
        for game_code in [0, 0xDEAD_BEEF] {
            let mut save = Save::parse(blank_save(game_code)).unwrap();
            save.set_money(123_456);
            let reparsed = Save::parse(save.bytes).unwrap();
            assert_eq!(reparsed.money(), 123_456);
        }
    }

    #[test]
    fn rare_candies_fill_one_pc_slot() {
        for game_code in [0, 1, 0xDEAD_BEEF] {
            let mut save = Save::parse(blank_save(game_code)).unwrap();
            let (list, _) = save.game.pc_items();
            save.write(FIRST_SAVEBLOCK1_SECTION, list, &[13, 0, 1, 0]); // the new-game Potion
            save.add_rare_candies().unwrap();
            save.add_rare_candies().unwrap();
            let reparsed = Save::parse(save.bytes).expect("checksums must still be valid");
            let slots = reparsed.read(FIRST_SAVEBLOCK1_SECTION, list, 12);
            assert_eq!(slots, [13, 0, 1, 0, 68, 0, 0xE7, 0x03, 0, 0, 0, 0]);
        }
    }

    #[test]
    #[ignore = "requires a local Emerald save file (roms/randomized.sav) that is not checked into the repo"]
    fn reads_a_real_emerald_save_before_the_starter() {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../roms/randomized.sav")).unwrap();
        let save = Save::parse(bytes).unwrap();
        assert_eq!(save.game, Game::Emerald);
        assert_eq!(save.money(), 3000, "the start money");
        assert_eq!(save.party_summary(), (0, 0));
    }
}
