//! Gen 4 and 5 save files (512 KB flash): party, money, boxing fainted Pokémon, Rare Candies.
//! Layouts from PKHeX (`SAV4DP`/`SAV4Pt`/`SAV4HGSS`/`SAV4Sinnoh`, `SAV5`,
//! `SaveBlockAccessor5BW`/`5B2W2`, `PlayerBag4*`/`PlayerBag5*`, `PokeCrypto`).
//!
//! Gen 4 keeps two copies (partitions at `0x0` and `0x40000`) of a general block and a storage
//! block (the PC boxes); each block ends in a footer with save counters, its size, a magic number
//! and a CRC-16-CCITT of the rest. The newer valid copy of each block is the current one. Gen 5
//! has one copy of 70-odd blocks, each followed by its checksum, which a checksum table repeats;
//! the table has a checksum of its own.

use crate::SaveFile;
use crate::bytes::{read_u16, read_u32, write_u16, write_u32};
use crate::gen3::save::MAX_MONEY;

const SAVE_SIZE: usize = 0x80000;
const PARTITION: usize = 0x40000;
const GEN4_MAGICS: [u32; 2] = [0x2006_0623, 0x2007_0903]; // Japan/international, Korea
const PARTY_SIZE: usize = 6;
const BOX_SLOTS: usize = 30;
const BOX_MON_SIZE: usize = 136; // a party Pokémon starts with its box data
const STATS_HP: usize = 0x8E; // in the party stats, which follow the box data
const IVS: usize = 0x38; // in the decrypted data: bit 30 marks an egg
const RARE_CANDY: u16 = 50;
const MAX_ITEM_QUANTITY: u16 = 999;
/// Which stored 32-byte block holds the decrypted block at each position, for each of the 24
/// orders a Pokémon's PID picks (PKHeX `PokeCrypto.BlockPosition`).
const BLOCK_POSITION: [[u8; 4]; 24] = [
    [0, 1, 2, 3], [0, 1, 3, 2], [0, 2, 1, 3], [0, 3, 1, 2], [0, 2, 3, 1], [0, 3, 2, 1],
    [1, 0, 2, 3], [1, 0, 3, 2], [2, 0, 1, 3], [3, 0, 1, 2], [2, 0, 3, 1], [3, 0, 2, 1],
    [1, 2, 0, 3], [1, 3, 0, 2], [2, 1, 0, 3], [3, 1, 0, 2], [2, 3, 0, 1], [3, 2, 0, 1],
    [1, 2, 3, 0], [1, 3, 2, 0], [2, 1, 3, 0], [3, 1, 2, 0], [2, 3, 1, 0], [3, 2, 1, 0],
];

/// CRC-16-CCITT (initial value 0xFFFF), as PKHeX `Checksums.CRC16_CCITT`.
fn crc16_ccitt(data: &[u8]) -> u16 {
    data.iter().fold(0xFFFF, |crc, &b| {
        let mut crc = crc ^ ((b as u16) << 8);
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 { (crc << 1) ^ 0x1021 } else { crc << 1 };
        }
        crc
    })
}

/// XORs `data` with the games' LCRNG stream (Gen 4/5 Pokémon encryption; it is its own inverse).
fn crypt(data: &mut [u8], mut seed: u32) {
    for word in data.as_chunks_mut::<2>().0 {
        seed = seed.wrapping_mul(0x41C6_4E6D).wrapping_add(0x6073);
        *word = (u16::from_le_bytes(*word) ^ (seed >> 16) as u16).to_le_bytes();
    }
}

/// A fainted party Pokémon: current HP 0 and not an egg.
fn is_fainted(mon: &[u8]) -> bool {
    let pid = read_u32(mon, 0);
    let mut data = mon.to_vec();
    crypt(&mut data[8..BOX_MON_SIZE], read_u16(mon, 6) as u32);
    crypt(&mut data[BOX_MON_SIZE..], pid);
    // IVS sits in block B (decrypted position 1)
    let stored_b = BLOCK_POSITION[((pid >> 13) & 31) as usize % 24][1] as usize;
    let ivs = read_u32(&data, 8 + stored_b * 32 + (IVS - 8 - 32));
    let is_egg = ivs & (1 << 30) != 0;
    !is_egg && read_u16(&data, STATS_HP) == 0
}

/// An empty slot as the games write it: zeros, encrypted with PID 0 and checksum 0.
fn empty_mon(size: usize) -> Vec<u8> {
    let mut mon = vec![0; size];
    crypt(&mut mon[8..BOX_MON_SIZE], 0);
    crypt(&mut mon[BOX_MON_SIZE..], 0);
    mon
}

/// PID 0 and a zero first word: both an all-zero slot and an encrypted empty one (the first
/// keystream word of seed 0 is 0).
fn is_empty_slot(mon: &[u8]) -> bool {
    read_u32(mon, 0) == 0 && read_u16(mon, 8) == 0
}

/// Where a game keeps what the save tools touch. Gen 4 offsets are inside the general or storage
/// block; Gen 5 offsets are file offsets.
struct Layout {
    name: &'static str,
    party_count: usize,
    party: usize,
    party_mon_size: usize,
    money: usize,
    /// The Medicine pocket: `slots` × (u16 item, u16 quantity).
    medicine: usize,
    medicine_slots: usize,
    boxes: usize,
    /// First box, and the distance between boxes (30 Pokémon, padded in HGSS and Gen 5).
    first_box: usize,
    box_stride: usize,
    gen4: Option<Gen4Blocks>,
    gen5: Option<Gen5Blocks>,
}

struct Gen4Blocks {
    general_size: usize,
    storage_start: usize,
    storage_size: usize,
    footer_size: usize,
    /// HGSS writes only boxes flagged as changed (PKHeX sets them all).
    box_changed_flags: Option<usize>,
}

/// Gen 5 blocks: `(offset, length, index in the checksum table)`; a block's checksum follows it
/// at `offset + length + 2`.
struct Gen5Blocks {
    table: usize,
    table_len: usize,
    inventory_len: usize,
    misc: usize,
    misc_len: usize,
}

const BW_PARTY: usize = 0x18E00;
const BW_INVENTORY: usize = 0x18400;

const LAYOUTS: [Layout; 5] = [
    Layout {
        name: "Diamond/Pearl",
        party_count: 0x94,
        party: 0x98,
        party_mon_size: 236,
        money: 0x64 + 0x14,
        medicine: 0x624 + 0x51C,
        medicine_slots: 40,
        boxes: 18,
        first_box: 4,
        box_stride: BOX_SLOTS * BOX_MON_SIZE,
        gen4: Some(Gen4Blocks { general_size: 0xC100, storage_start: 0xC100, storage_size: 0x121E0, footer_size: 0x14, box_changed_flags: None }),
        gen5: None,
    },
    Layout {
        name: "Platinum",
        party_count: 0x9C,
        party: 0xA0,
        party_mon_size: 236,
        money: 0x68 + 0x14,
        medicine: 0x630 + 0x51C,
        medicine_slots: 40,
        boxes: 18,
        first_box: 4,
        box_stride: BOX_SLOTS * BOX_MON_SIZE,
        gen4: Some(Gen4Blocks { general_size: 0xCF2C, storage_start: 0xCF2C, storage_size: 0x121E4, footer_size: 0x14, box_changed_flags: None }),
        gen5: None,
    },
    Layout {
        name: "HeartGold/SoulSilver",
        party_count: 0x94,
        party: 0x98,
        party_mon_size: 236,
        money: 0x64 + 0x14,
        medicine: 0x644 + 0x520,
        medicine_slots: 40,
        boxes: 18,
        first_box: 0,
        box_stride: 0x1000,
        gen4: Some(Gen4Blocks {
            general_size: 0xF628,
            storage_start: 0xF700,
            storage_size: 0x12310,
            footer_size: 0x10,
            box_changed_flags: Some(18 * 0x1000 + 4),
        }),
        gen5: None,
    },
    Layout {
        name: "Black/White",
        party_count: BW_PARTY + 4,
        party: BW_PARTY + 8,
        party_mon_size: 220,
        money: 0x21200,
        medicine: BW_INVENTORY + 0x7D8,
        medicine_slots: 48,
        boxes: 24,
        first_box: 0x400,
        box_stride: 0x1000,
        gen4: None,
        gen5: Some(Gen5Blocks { table: 0x23F00, table_len: 0x8C, inventory_len: 0x9C0, misc: 0x21200, misc_len: 0xEC }),
    },
    Layout {
        name: "Black 2/White 2",
        party_count: BW_PARTY + 4,
        party: BW_PARTY + 8,
        party_mon_size: 220,
        money: 0x21100,
        medicine: BW_INVENTORY + 0x7D8,
        medicine_slots: 48,
        boxes: 24,
        first_box: 0x400,
        box_stride: 0x1000,
        gen4: None,
        gen5: Some(Gen5Blocks { table: 0x25F00, table_len: 0x94, inventory_len: 0x9EC, misc: 0x21100, misc_len: 0xF0 }),
    },
];

impl Gen5Blocks {
    /// The blocks the save tools write: the 24 boxes, the bag, the party and the money.
    fn edited(&self) -> Vec<(usize, usize, usize)> {
        let mut blocks: Vec<_> = (0..24).map(|i| (0x400 + i * 0x1000, 0xFF0, i + 1)).collect();
        blocks.extend([(BW_INVENTORY, self.inventory_len, 25), (BW_PARTY, 0x534, 26), (self.misc, self.misc_len, 52)]);
        blocks
    }

    fn table_checksum(&self) -> usize {
        self.table + self.table_len + 0xE
    }
}

/// The current copy of a Gen 4 block of `size` bytes at `start` (or `start + PARTITION`).
fn current_gen4_block(bytes: &[u8], start: usize, size: usize, footer_size: usize) -> Option<usize> {
    let valid = |at: usize| {
        let footer = at + size;
        read_u32(bytes, footer - 0xC) as usize == size
            && GEN4_MAGICS.contains(&read_u32(bytes, footer - 0x8))
            && crc16_ccitt(&bytes[at..footer - footer_size]) == read_u16(bytes, footer - 2)
    };
    // the save counters (PKHeX `SAV4BlockDetection.CompareFooters`)
    let counters = |at: usize| (read_u32(bytes, at + size - 0x14), read_u32(bytes, at + size - 0x10));
    match (valid(start), valid(start + PARTITION)) {
        (true, true) => Some(if counters(start + PARTITION) > counters(start) { start + PARTITION } else { start }),
        (true, false) => Some(start),
        (false, true) => Some(start + PARTITION),
        (false, false) => None,
    }
}

pub struct Save {
    bytes: Vec<u8>,
    layout: &'static Layout,
    /// Gen 4: file offsets of the current general and storage blocks; Gen 5: both 0.
    general: usize,
    storage: usize,
}

impl Save {
    pub fn parse(bytes: Vec<u8>) -> Result<Save, &'static str> {
        if bytes.len() < SAVE_SIZE {
            return Err("This isn't a Gen 4 or Gen 5 save file (too small).");
        }
        for layout in &LAYOUTS {
            if let Some(blocks) = &layout.gen4 {
                let general = current_gen4_block(&bytes, 0, blocks.general_size, blocks.footer_size);
                let storage = current_gen4_block(&bytes, blocks.storage_start, blocks.storage_size, blocks.footer_size);
                if let (Some(general), Some(storage)) = (general, storage) {
                    return Ok(Save { bytes, layout, general, storage });
                }
            }
            if let Some(blocks) = &layout.gen5 {
                let table = &bytes[blocks.table..blocks.table + blocks.table_len];
                if crc16_ccitt(table) == read_u16(&bytes, blocks.table_checksum()) {
                    return Ok(Save { bytes, layout, general: 0, storage: 0 });
                }
            }
        }
        Err("No valid Gen 4 or Gen 5 save found in this file.")
    }

    fn party(&self) -> Vec<Vec<u8>> {
        let (layout, general) = (self.layout, self.general);
        let count = (self.bytes[general + layout.party_count] as usize).min(PARTY_SIZE);
        (0..count).map(|i| self.bytes[general + layout.party + i * layout.party_mon_size..][..layout.party_mon_size].to_vec()).collect()
    }

    fn box_slot(&self, slot: usize) -> usize {
        let layout = self.layout;
        self.storage + layout.first_box + slot / BOX_SLOTS * layout.box_stride + slot % BOX_SLOTS * BOX_MON_SIZE
    }

    fn fix_checksums(&mut self) {
        let bytes = &mut self.bytes;
        if let Some(blocks) = &self.layout.gen4 {
            for (at, size) in [(self.general, blocks.general_size), (self.storage, blocks.storage_size)] {
                let crc = crc16_ccitt(&bytes[at..at + size - blocks.footer_size]);
                write_u16(bytes, at + size - 2, crc);
            }
        }
        if let Some(blocks) = &self.layout.gen5 {
            for (offset, len, index) in blocks.edited() {
                let crc = crc16_ccitt(&bytes[offset..offset + len]);
                write_u16(bytes, offset + len + 2, crc);
                write_u16(bytes, blocks.table + 2 * index, crc);
            }
            let crc = crc16_ccitt(&bytes[blocks.table..blocks.table + blocks.table_len]);
            write_u16(bytes, blocks.table_checksum(), crc);
        }
    }
}

impl SaveFile for Save {
    fn game(&self) -> &'static str {
        self.layout.name
    }

    fn money(&self) -> u32 {
        read_u32(&self.bytes, self.general + self.layout.money)
    }

    fn set_money(&mut self, money: u32) {
        write_u32(&mut self.bytes, self.general + self.layout.money, money.min(MAX_MONEY));
        self.fix_checksums();
    }

    fn party_summary(&self) -> (usize, usize) {
        let party = self.party();
        (party.len(), party.iter().filter(|mon| is_fainted(mon)).count())
    }

    /// Moves every fainted party Pokémon into the first free PC box slots and closes the gaps in
    /// the party. The save stays untouched on error.
    fn box_fainted(&mut self) -> Result<usize, &'static str> {
        let layout = self.layout;
        let (fainted, alive): (Vec<_>, Vec<_>) = self.party().into_iter().partition(|mon| is_fainted(mon));
        if fainted.is_empty() {
            return Ok(0);
        }
        if alive.is_empty() {
            return Err("Every Pokémon in the party fainted, so that run is over.");
        }
        let free: Vec<usize> = (0..layout.boxes * BOX_SLOTS)
            .map(|slot| self.box_slot(slot))
            .filter(|&at| is_empty_slot(&self.bytes[at..at + BOX_MON_SIZE]))
            .take(fainted.len())
            .collect();
        if free.len() < fainted.len() {
            return Err("The PC boxes are full.");
        }
        for (mon, &at) in fainted.iter().zip(&free) {
            self.bytes[at..at + BOX_MON_SIZE].copy_from_slice(&mon[..BOX_MON_SIZE]);
        }
        let party = self.general + layout.party;
        for slot in 0..PARTY_SIZE {
            let mon = alive.get(slot).cloned().unwrap_or_else(|| empty_mon(layout.party_mon_size));
            self.bytes[party + slot * layout.party_mon_size..][..layout.party_mon_size].copy_from_slice(&mon);
        }
        self.bytes[self.general + layout.party_count] = alive.len() as u8;
        if let Some(flags) = layout.gen4.as_ref().and_then(|blocks| blocks.box_changed_flags) {
            write_u32(&mut self.bytes, self.storage + flags, (1 << layout.boxes) - 1);
        }
        self.fix_checksums();
        Ok(fainted.len())
    }

    /// Fills the Rare Candy stack in the Medicine pocket, or starts one in its first free slot.
    fn add_rare_candies(&mut self) -> Result<(), &'static str> {
        let pocket = self.general + self.layout.medicine;
        let slots: Vec<usize> = (0..self.layout.medicine_slots).map(|i| pocket + 4 * i).collect();
        let slot = slots
            .iter()
            .find(|&&at| read_u16(&self.bytes, at) == RARE_CANDY)
            .or_else(|| slots.iter().find(|&&at| read_u16(&self.bytes, at) == 0))
            .ok_or("The Medicine pocket is full.")?;
        write_u16(&mut self.bytes, *slot, RARE_CANDY);
        write_u16(&mut self.bytes, *slot + 2, MAX_ITEM_QUANTITY);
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

    #[test]
    fn crc16_ccitt_matches_the_standard_check_value() {
        assert_eq!(crc16_ccitt(b"123456789"), 0x29B1);
    }

    /// An encrypted party Pokémon with this PID, HP and egg flag.
    fn party_mon(pid: u32, hp: u16, egg: bool, size: usize) -> Vec<u8> {
        let mut mon = vec![0; size];
        mon[0..4].copy_from_slice(&pid.to_le_bytes());
        mon[8] = 1; // species: anything but 0
        let order = BLOCK_POSITION[((pid >> 13) & 31) as usize % 24];
        // build the decrypted blocks, then store them shuffled
        let mut plain = [0u8; 128];
        plain[0] = 1;
        if egg {
            plain[IVS - 8 + 3] = 0x40;
        }
        let mut stored = [0u8; 128];
        for (position, &block) in order.iter().enumerate() {
            stored[block as usize * 32..][..32].copy_from_slice(&plain[position * 32..][..32]);
        }
        let checksum = stored.as_chunks::<2>().0.iter().fold(0u16, |sum, w| sum.wrapping_add(u16::from_le_bytes(*w)));
        mon[6..8].copy_from_slice(&checksum.to_le_bytes());
        mon[8..BOX_MON_SIZE].copy_from_slice(&stored);
        crypt(&mut mon[8..BOX_MON_SIZE], checksum as u32);
        mon[STATS_HP..STATS_HP + 2].copy_from_slice(&hp.to_le_bytes());
        crypt(&mut mon[BOX_MON_SIZE..], pid);
        mon
    }

    #[test]
    fn reads_hp_and_the_egg_flag_through_the_encryption() {
        for pid in [0x1234_5678, 0xFFFF_0000, 0x0000_E000, 7] {
            assert!(is_fainted(&party_mon(pid, 0, false, 236)));
            assert!(!is_fainted(&party_mon(pid, 12, false, 236)));
            assert!(!is_fainted(&party_mon(pid, 0, true, 220)), "an egg never faints");
        }
        assert!(is_empty_slot(&empty_mon(236)) && is_empty_slot(&[0; BOX_MON_SIZE]));
        assert!(!is_empty_slot(&party_mon(1, 5, false, 236)));
    }

    /// A Gen 4 save whose newer copy is in the second partition, or a Gen 5 save.
    fn blank(layout: &'static Layout) -> Save {
        let mut bytes = vec![0xFF; SAVE_SIZE];
        let (mut general, mut storage) = (0, 0);
        if let Some(blocks) = &layout.gen4 {
            general = PARTITION;
            storage = PARTITION + blocks.storage_start;
            for (at, size) in [(general, blocks.general_size), (storage, blocks.storage_size)] {
                bytes[at..at + size].fill(0);
                write_u32(&mut bytes, at + size - 0x14, 3);
                write_u32(&mut bytes, at + size - 0xC, size as u32);
                write_u32(&mut bytes, at + size - 0x8, GEN4_MAGICS[0]);
            }
        } else {
            bytes.fill(0);
        }
        let mut save = Save { bytes, layout, general, storage };
        for slot in 0..PARTY_SIZE {
            let at = general + layout.party + slot * layout.party_mon_size;
            save.bytes[at..at + layout.party_mon_size].copy_from_slice(&empty_mon(layout.party_mon_size));
        }
        save.fix_checksums();
        save
    }

    fn with_party(layout: &'static Layout, party: &[Vec<u8>]) -> Save {
        let mut save = blank(layout);
        let general = save.general;
        save.bytes[general + layout.party_count] = party.len() as u8;
        for (i, mon) in party.iter().enumerate() {
            save.bytes[general + layout.party + i * layout.party_mon_size..][..mon.len()].copy_from_slice(mon);
        }
        save.fix_checksums();
        save
    }

    #[test]
    fn finds_each_game_and_its_current_blocks() {
        for layout in &LAYOUTS {
            let save = Save::parse(blank(layout).bytes).unwrap();
            assert_eq!(save.layout.name, layout.name);
            if layout.gen4.is_some() {
                assert_eq!(save.general, PARTITION, "{}: the newer copy wins", layout.name);
            }
        }
        let mut broken = blank(&LAYOUTS[0]).bytes;
        broken[PARTITION + 0x10] ^= 1;
        assert!(Save::parse(broken).is_err(), "a broken checksum and no other copy");
    }

    #[test]
    fn boxes_fainted_mons_keeps_eggs_and_survivors_in_order() {
        for layout in &LAYOUTS {
            let size = layout.party_mon_size;
            let party = [party_mon(11, 0, false, size), party_mon(22, 9, false, size), party_mon(33, 0, true, size), party_mon(44, 0, false, size)];
            let mut save = with_party(layout, &party);
            assert_eq!(save.party_summary(), (4, 2), "{}", layout.name);
            assert_eq!(save.box_fainted(), Ok(2));
            assert_eq!(save.money(), 0);

            let reparsed = Save::parse(save.bytes).expect("checksums must still be valid");
            let now = reparsed.party();
            assert_eq!((now.len(), read_u32(&now[0], 0), read_u32(&now[1], 0)), (2, 22, 33), "{}", layout.name);
            for (slot, pid) in [(0, 11), (1, 44)] {
                let at = reparsed.box_slot(slot);
                assert_eq!(read_u32(&reparsed.bytes, at), pid);
                assert_eq!(&reparsed.bytes[at..at + BOX_MON_SIZE], &party[if pid == 11 { 0 } else { 3 }][..BOX_MON_SIZE]);
            }
            let third = reparsed.general + layout.party + 2 * size;
            assert_eq!(reparsed.bytes[third..third + size].to_vec(), empty_mon(size));
        }
    }

    #[test]
    fn refuses_to_box_the_whole_party() {
        let mut save = with_party(&LAYOUTS[3], &[party_mon(5, 0, false, 220)]);
        let before = save.bytes.clone();
        assert!(save.box_fainted().is_err());
        assert!(save.bytes == before);
    }

    /// For each in-game save `roms/saves/<name>.sav`: writes `<name>-edited.sav`, where a copy of
    /// the first party Pokémon with 0 HP joined the party and was then boxed, the money is 123456
    /// and the bag has 999 Rare Candies. Loading that in the game and saving again gives
    /// `<name>-resaved.sav`, which is checked here as well.
    #[test]
    #[ignore = "requires in-game saves in roms/saves/"]
    fn real_saves_round_trip_through_the_game() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../roms/saves/");
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for path in entries.map(|e| e.unwrap().path()) {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let bytes = std::fs::read(&path).unwrap();
            let Ok(mut save) = Save::parse(bytes) else { continue };
            let party = save.party();
            println!("{name}: {} money {} party {:?}", save.layout.name, save.money(), save.party_summary());
            if name.ends_with("-resaved.sav") {
                let edited = std::fs::read(path.with_file_name(name.replace("-resaved", "-edited"))).unwrap();
                assert!(save.bytes != edited, "{name}: the game saved again");
                let pocket = save.general + save.layout.medicine;
                let candies = (0..save.layout.medicine_slots)
                    .map(|i| (read_u16(&save.bytes, pocket + 4 * i), read_u16(&save.bytes, pocket + 4 * i + 2)))
                    .find(|&(item, _)| item == RARE_CANDY);
                assert_eq!((save.money(), candies), (123_456, Some((RARE_CANDY, MAX_ITEM_QUANTITY))), "{name}");
                if let Some(first) = party.first() {
                    assert_eq!(party.len(), 1, "{name}");
                    assert_eq!(read_u32(&save.bytes, save.box_slot(0)), read_u32(first, 0), "{name}: the fainted copy sits in box 1");
                }
                continue;
            }
            if name.contains('-') {
                continue;
            }
            if party.is_empty() {
                save.set_money(123_456);
                save.add_rare_candies().unwrap();
                std::fs::write(path.with_file_name(name.replace(".sav", "-edited.sav")), &save.bytes).unwrap();
                continue;
            }
            // a fainted copy of the first party Pokémon joins the party
            let layout = save.layout;
            let mut copy = party[0].clone();
            let pid = read_u32(&copy, 0);
            crypt(&mut copy[BOX_MON_SIZE..], pid);
            copy[STATS_HP..STATS_HP + 2].fill(0);
            crypt(&mut copy[BOX_MON_SIZE..], pid);
            let at = save.general + layout.party + party.len() * layout.party_mon_size;
            save.bytes[at..at + layout.party_mon_size].copy_from_slice(&copy);
            save.bytes[save.general + layout.party_count] += 1;
            save.fix_checksums();
            assert_eq!(save.party_summary(), (party.len() + 1, 1), "{name}");
            assert_eq!(save.box_fainted(), Ok(1));
            save.set_money(123_456);
            save.add_rare_candies().unwrap();
            std::fs::write(path.with_file_name(name.replace(".sav", "-edited.sav")), &save.bytes).unwrap();
        }
    }

    #[test]
    fn money_and_rare_candies_round_trip() {
        for layout in &LAYOUTS {
            let mut save = blank(layout);
            save.set_money(123_456);
            save.add_rare_candies().unwrap();
            save.add_rare_candies().unwrap();
            let reparsed = Save::parse(save.bytes).unwrap();
            assert_eq!(reparsed.money(), 123_456, "{}", layout.name);
            let pocket = reparsed.general + layout.medicine;
            assert_eq!((read_u16(&reparsed.bytes, pocket), read_u16(&reparsed.bytes, pocket + 2)), (RARE_CANDY, MAX_ITEM_QUANTITY));
            assert_eq!(read_u16(&reparsed.bytes, pocket + 4), 0, "one stack, not two");
        }
    }
}
