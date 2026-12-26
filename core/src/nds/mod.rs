//! Nintendo DS ROMs: header, file system (FNT/FAT), NARC archives, ARM9 and its overlays.
//!
//! Edits that keep a file's size happen in place. A file that grows moves to the end of the
//! ROM and its FAT entry follows, so nothing else in the ROM shifts.

pub mod blz;
pub mod lz;
pub mod narc;
pub mod pokemon;
pub mod save;
pub mod spoiler_log;
pub mod text;
pub mod type_words;

use std::ops::Range;

use crate::bytes::{read_u16, read_u32, write_u32};

const HEADER_CRC: usize = 0x15E;
const ARM9_OFFSET: usize = 0x20;
const ARM9_RAM_ADDRESS: usize = 0x28;
const ARM9_SIZE: usize = 0x2C;
const FNT_OFFSET: usize = 0x40;
const FAT_OFFSET: usize = 0x48;
const OVERLAY_TABLE_OFFSET: usize = 0x50;
const OVERLAY_TABLE_SIZE: usize = 0x54;
const USED_ROM_SIZE: usize = 0x80;
const DEVICE_CAPACITY: usize = 0x14; // the cartridge holds 128 KB << n
const OVERLAY_ENTRY_SIZE: usize = 32;
const FIRST_DIRECTORY_ID: u16 = 0xF000;
/// NitroSDK module parameters end with these two words; `compressed_static_end` sits 8 bytes before.
const NITROCODE: [u8; 8] = [0x21, 0x06, 0xC0, 0xDE, 0xDE, 0xC0, 0x06, 0x21];
const ITCM_LENGTH: u32 = 0x8000;

/// UPR-FVX `extendARM9`: new code only survives in the part of the ARM9 that the game copies to
/// ITCM (what follows is reused as RAM), so that part grows by `amount` bytes and everything
/// after it moves back. `prefix` (ini `TCMCopyingPrefix`) ends right before the autoload pointers:
/// where the copy table lies, where the ARM9 ends, where the ITCM part starts. The table, moved
/// along, holds the ITCM part's size. Returns where the new space starts.
pub fn extend_arm9(arm9: &mut Vec<u8>, amount: usize, prefix: &[u8], ram: u32) -> Result<usize, String> {
    let pointers = arm9
        .windows(prefix.len())
        .position(|w| w == prefix)
        .ok_or("Couldn't find the ARM9's autoload pointers.")?
        + prefix.len();
    let offset = |at: usize| read_u32(arm9, at).checked_sub(ram).map(|o| o as usize).filter(|&o| o + 8 <= arm9.len());
    let (table, itcm) = offset(pointers).zip(offset(pointers + 8)).ok_or("The ARM9's autoload pointers look wrong.")?;
    let itcm_size = read_u32(arm9, table + 4);
    let space = itcm + itcm_size as usize;
    if itcm_size + amount as u32 > ITCM_LENGTH || pointers >= space || table < space {
        return Err("The ARM9's ITCM part can't grow that much.".into());
    }
    let old_len = arm9.len();
    arm9.resize(old_len + amount, 0);
    write_u32(arm9, pointers, ram + (table + amount) as u32);
    write_u32(arm9, pointers + 4, ram + (old_len + amount) as u32);
    write_u32(arm9, table + 4, itcm_size + amount as u32);
    arm9.copy_within(space..old_len, space + amount);
    Ok(space)
}

/// CRC-16/MODBUS, which the DS uses for its header checksum.
pub fn crc16(data: &[u8]) -> u16 {
    let mut crc = 0xFFFFu16;
    for &byte in data {
        crc ^= byte as u16;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xA001 } else { crc >> 1 };
        }
    }
    crc
}

/// A DS ROM has a 0x200-byte header whose CRC sits at 0x15E.
pub fn is_nds(bytes: &[u8]) -> bool {
    bytes.len() >= 0x200 && crc16(&bytes[..HEADER_CRC]) == u16::from_le_bytes([bytes[HEADER_CRC], bytes[HEADER_CRC + 1]])
}

/// Read access to a DS ROM without owning (or copying) its bytes.
#[derive(Clone, Copy)]
pub struct NdsView<'a> {
    pub bytes: &'a [u8],
}

impl<'a> NdsView<'a> {
    /// The 4-character game code, e.g. `ADAE` for Diamond (U).
    pub fn game_code(&self) -> String {
        String::from_utf8_lossy(&self.bytes[0x0C..0x10]).into_owned()
    }

    pub fn version(&self) -> u8 {
        self.bytes[0x1E]
    }

    /// File ID for a path like `fielddata/encountdata/d_enc_data.narc` or `a/0/3/7`.
    pub fn file_id(&self, path: &str) -> Option<u16> {
        let bytes = self.bytes;
        let fnt = read_u32(bytes, FNT_OFFSET) as usize;
        let parts: Vec<&str> = path.split('/').collect();
        let mut directory = 0usize;
        'parts: for (i, part) in parts.iter().enumerate() {
            let last = i + 1 == parts.len();
            let entry = fnt + directory * 8;
            let mut pos = fnt + read_u32(bytes, entry) as usize;
            let mut file_id = read_u16(bytes, entry + 4);
            loop {
                let kind = *bytes.get(pos)?;
                pos += 1;
                if kind == 0 {
                    return None;
                }
                let len = (kind & 0x7F) as usize;
                let name = bytes.get(pos..pos + len)?;
                pos += len;
                if kind & 0x80 != 0 {
                    let id = read_u16(bytes, pos);
                    pos += 2;
                    if !last && name == part.as_bytes() {
                        directory = id.checked_sub(FIRST_DIRECTORY_ID)? as usize;
                        continue 'parts;
                    }
                } else {
                    if last && name == part.as_bytes() {
                        return Some(file_id);
                    }
                    file_id += 1;
                }
            }
        }
        None
    }

    pub fn file_by_path(&self, path: &str) -> Result<u16, String> {
        self.file_id(path).ok_or_else(|| format!("{} is missing from this ROM.", path))
    }

    /// Where a file's bytes sit in the ROM.
    pub fn file_range(&self, id: u16) -> Range<usize> {
        let entry = read_u32(self.bytes, FAT_OFFSET) as usize + id as usize * 8;
        read_u32(self.bytes, entry) as usize..read_u32(self.bytes, entry + 4) as usize
    }

    pub fn file(&self, id: u16) -> &'a [u8] {
        &self.bytes[self.file_range(id)]
    }

    /// ROM ranges of every member of the NARC archive at `path`.
    pub fn narc_members(&self, path: &str) -> Result<Vec<Range<usize>>, String> {
        let range = self.file_range(self.file_by_path(path)?);
        let members = narc::members(&self.bytes[range.clone()]).map_err(|e| format!("{}: {}", path, e))?;
        Ok(members.into_iter().map(|m| range.start + m.start..range.start + m.end).collect())
    }

    fn overlay_entry(&self, overlay: u32) -> Result<usize, String> {
        let table = read_u32(self.bytes, OVERLAY_TABLE_OFFSET) as usize;
        let count = read_u32(self.bytes, OVERLAY_TABLE_SIZE) as usize / OVERLAY_ENTRY_SIZE;
        if overlay as usize >= count {
            return Err(format!("Overlay {} is missing from this ROM.", overlay));
        }
        Ok(table + overlay as usize * OVERLAY_ENTRY_SIZE)
    }

    /// An ARM9 overlay's contents, decompressed if the overlay table says it is compressed.
    pub fn overlay(&self, overlay: u32) -> Result<Vec<u8>, String> {
        let entry = self.overlay_entry(overlay)?;
        let file = self.file(read_u32(self.bytes, entry + 0x18) as u16);
        let info = read_u32(self.bytes, entry + 0x1C);
        let (compressed_size, flag) = ((info & 0xFF_FFFF) as usize, info >> 24);
        // UPR's rule: compressed only if flagged and the stored size matches the file
        if flag & 1 != 0 && compressed_size != 0 && compressed_size == file.len() {
            blz::decompress(file).map_err(|e| format!("Overlay {}: {}", overlay, e))
        } else {
            Ok(file.to_vec())
        }
    }

    fn arm9_range(&self) -> Range<usize> {
        let start = read_u32(self.bytes, ARM9_OFFSET) as usize;
        start..start + read_u32(self.bytes, ARM9_SIZE) as usize
    }

    /// Where the ARM9 is loaded in RAM (0x02000000 in every game here).
    pub fn arm9_ram_address(&self) -> u32 {
        read_u32(self.bytes, ARM9_RAM_ADDRESS)
    }

    /// The ARM9 binary, decompressed if needed, plus the raw prefix length when it was compressed.
    pub fn arm9(&self) -> Result<(Vec<u8>, Option<usize>), String> {
        let raw = &self.bytes[self.arm9_range()];
        if !blz::looks_compressed(raw) {
            return Ok((raw.to_vec(), None));
        }
        let prefix = blz::raw_prefix_len(raw).ok_or("The ARM9 footer is broken.")?;
        Ok((blz::decompress(raw).map_err(|e| format!("ARM9: {}", e))?, Some(prefix)))
    }
}

/// A DS ROM being edited.
pub struct NdsRom {
    pub bytes: Vec<u8>,
}

impl NdsRom {
    pub fn new(bytes: Vec<u8>) -> Result<NdsRom, &'static str> {
        if !is_nds(&bytes) {
            return Err("Not a DS ROM (bad header checksum).");
        }
        Ok(NdsRom { bytes })
    }

    pub fn view(&self) -> NdsView<'_> {
        NdsView { bytes: &self.bytes }
    }

    fn set_u32(&mut self, offset: usize, value: u32) {
        self.bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    /// Stores new contents for a file: in place if it fits, otherwise at the end of the ROM.
    pub fn replace_file(&mut self, id: u16, data: &[u8]) {
        let range = self.view().file_range(id);
        let start = if data.len() <= range.len() {
            range.start
        } else {
            // after everything in use, with a gap for the download-play signature some ROMs keep there
            let used = read_u32(&self.bytes, USED_ROM_SIZE) as usize;
            let start = (used + 0x88).next_multiple_of(0x200);
            let end = start + data.len();
            if self.bytes.len() < end {
                self.bytes.resize(end, 0xFF);
            }
            self.set_u32(USED_ROM_SIZE, end as u32);
            while (0x20000usize << self.bytes[DEVICE_CAPACITY]) < end {
                self.bytes[DEVICE_CAPACITY] += 1;
            }
            start
        };
        self.bytes[start..start + data.len()].copy_from_slice(data);
        let entry = read_u32(&self.bytes, FAT_OFFSET) as usize + id as usize * 8;
        self.set_u32(entry, start as u32);
        self.set_u32(entry + 4, (start + data.len()) as u32);
        self.fix_header_crc();
    }

    /// Rebuilds the NARC at `path` after `edit` changed its members.
    pub fn edit_narc<T>(&mut self, path: &str, edit: impl FnOnce(&mut Vec<Vec<u8>>) -> Option<T>) -> Option<T> {
        let view = self.view();
        let id = view.file_by_path(path).ok()?;
        let archive = view.file(id);
        let mut members: Vec<Vec<u8>> = narc::members(archive).ok()?.into_iter().map(|range| archive[range].to_vec()).collect();
        let result = edit(&mut members)?;
        let rebuilt = narc::rebuild(archive, &members).ok()?;
        self.replace_file(id, &rebuilt);
        Some(result)
    }

    pub fn fix_header_crc(&mut self) {
        let crc = crc16(&self.bytes[..HEADER_CRC]);
        self.bytes[HEADER_CRC..HEADER_CRC + 2].copy_from_slice(&crc.to_le_bytes());
    }

    /// Stores an overlay uncompressed and clears its compression flag, so the game loads it as is.
    pub fn write_overlay(&mut self, overlay: u32, data: &[u8]) -> Result<(), String> {
        let entry = self.view().overlay_entry(overlay)?;
        let id = read_u32(&self.bytes, entry + 0x18) as u16;
        self.replace_file(id, data);
        self.set_u32(entry + 0x1C, 0);
        Ok(())
    }

    /// Writes a changed ARM9 back, compressed again if it was. When it grew, everything after it
    /// moves back; the header and (if compressed) the module parameters learn the new size.
    pub fn write_arm9(&mut self, data: &[u8], raw_prefix: Option<usize>) -> Result<(), String> {
        let range = self.view().arm9_range();
        let ram = read_u32(&self.bytes, ARM9_RAM_ADDRESS);
        let (encoded, end_field) = match raw_prefix {
            None => (data.to_vec(), None),
            Some(prefix) => {
                let encoded = blz::compress(data, prefix);
                if blz::decompress(&encoded).ok().as_deref() != Some(data) {
                    return Err("Compressing the ARM9 again didn't round-trip.".into());
                }
                let params = data[..prefix]
                    .windows(NITROCODE.len())
                    .position(|w| w == NITROCODE)
                    .ok_or("No NitroSDK module parameters in the ARM9.")?;
                let end_field = range.start + params - 8;
                if read_u32(&self.bytes, end_field) != ram + range.len() as u32 {
                    return Err("The ARM9 module parameters don't match its size.".into());
                }
                (encoded, Some(end_field))
            }
        };
        // new code makes an ARM9 longer, and our compressor is a little worse than Nintendo's
        let footer_len = if self.bytes.get(range.end..range.end + 4) == Some(&NITROCODE[..4]) { 12 } else { 0 };
        let footer = self.bytes[range.end..range.end + footer_len].to_vec();
        if encoded.len() > range.len() {
            self.make_room(range.end, (encoded.len() - range.len()).next_multiple_of(0x200));
        }
        let new_end = range.start + encoded.len();
        self.bytes[range.start..new_end].copy_from_slice(&encoded);
        self.bytes[new_end..new_end + footer_len].copy_from_slice(&footer);
        let old_end = range.end + footer_len;
        if new_end + footer_len < old_end {
            self.bytes[new_end + footer_len..old_end].fill(0xFF);
        }
        if let Some(end_field) = end_field {
            self.set_u32(end_field, ram + encoded.len() as u32);
        }
        self.set_u32(ARM9_SIZE, encoded.len() as u32);
        self.fix_header_crc();
        Ok(())
    }

    /// Moves everything from `at` on by `amount` bytes and points the header and FAT there.
    fn make_room(&mut self, at: usize, amount: usize) {
        self.bytes.splice(at..at, std::iter::repeat_n(0xFFu8, amount));
        let shift = |value: u32| if value as usize >= at { value + amount as u32 } else { value };
        // arm7, FNT, FAT, both overlay tables, banner, used ROM size
        for field in [0x30, 0x40, 0x48, 0x50, 0x58, 0x68, USED_ROM_SIZE] {
            let value = read_u32(&self.bytes, field);
            if value != 0 {
                self.set_u32(field, shift(value));
            }
        }
        let (fat, fat_size) = (read_u32(&self.bytes, FAT_OFFSET) as usize, read_u32(&self.bytes, 0x4C) as usize);
        for entry in (fat..fat + fat_size).step_by(4) {
            let value = read_u32(&self.bytes, entry);
            self.set_u32(entry, shift(value));
        }
        while (0x20000usize << self.bytes[DEVICE_CAPACITY]) < self.bytes.len() {
            self.bytes[DEVICE_CAPACITY] += 1;
        }
    }
}

#[cfg(test)]
pub mod test_rom {
    //! Builds small but well-formed DS ROM images for tests.
    use super::*;

    pub struct Builder {
        /// (path, contents); directories come from the paths
        pub files: Vec<(String, Vec<u8>)>,
        pub overlays: Vec<(Vec<u8>, bool)>, // contents, store BLZ-compressed
        pub arm9: Vec<u8>,
        pub game_code: [u8; 4],
        pub version: u8,
    }

    impl Builder {
        pub fn new() -> Builder {
            Builder { files: Vec::new(), overlays: Vec::new(), arm9: vec![0; 0x100], game_code: *b"TEST", version: 0 }
        }

        pub fn build(&self) -> Vec<u8> {
            // directory tree: directory 0 is the root
            let mut dirs: Vec<String> = vec![String::new()];
            for (path, _) in &self.files {
                let parts: Vec<&str> = path.split('/').collect();
                for depth in 1..parts.len() {
                    let dir = parts[..depth].join("/");
                    if !dirs.contains(&dir) {
                        dirs.push(dir);
                    }
                }
            }
            // overlay files come first (IDs 0..), then named files, grouped by directory
            let mut file_ids: Vec<(String, u16)> = Vec::new();
            let mut next_id = self.overlays.len() as u16;
            let mut first_ids = vec![0u16; dirs.len()];
            for (d, dir) in dirs.iter().enumerate() {
                first_ids[d] = next_id;
                for (path, _) in &self.files {
                    let parent = path.rsplit_once('/').map_or("", |(p, _)| p);
                    if parent == dir {
                        file_ids.push((path.clone(), next_id));
                        next_id += 1;
                    }
                }
            }
            let mut fnt_main = Vec::new();
            let mut fnt_sub = Vec::new();
            for (d, dir) in dirs.iter().enumerate() {
                let sub_offset = (dirs.len() * 8 + fnt_sub.len()) as u32;
                fnt_main.extend_from_slice(&sub_offset.to_le_bytes());
                fnt_main.extend_from_slice(&first_ids[d].to_le_bytes());
                fnt_main.extend_from_slice(&(if d == 0 { dirs.len() as u16 } else { FIRST_DIRECTORY_ID }).to_le_bytes());
                for (path, _) in &file_ids {
                    let (parent, name) = path.rsplit_once('/').unwrap_or(("", path));
                    if parent == dir {
                        fnt_sub.push(name.len() as u8);
                        fnt_sub.extend_from_slice(name.as_bytes());
                    }
                }
                for (sub_index, sub) in dirs.iter().enumerate() {
                    let (parent, name) = sub.rsplit_once('/').unwrap_or(("", sub));
                    if sub_index != 0 && parent == dir {
                        fnt_sub.push(0x80 | name.len() as u8);
                        fnt_sub.extend_from_slice(name.as_bytes());
                        fnt_sub.extend_from_slice(&(FIRST_DIRECTORY_ID + sub_index as u16).to_le_bytes());
                    }
                }
                fnt_sub.push(0);
            }
            let fnt: Vec<u8> = [fnt_main, fnt_sub].concat();

            let mut contents: Vec<Vec<u8>> = self.overlays.iter().map(|(data, compress)| {
                if *compress { blz::compress(data, 0) } else { data.clone() }
            }).collect();
            for (path, _) in &file_ids {
                contents.push(self.files.iter().find(|(p, _)| p == path).unwrap().1.clone());
            }

            let mut rom = vec![0u8; 0x200];
            rom[0x0C..0x10].copy_from_slice(&self.game_code);
            rom[0x1E] = self.version;
            let place = |rom: &mut Vec<u8>, data: &[u8]| -> usize {
                let start = rom.len().next_multiple_of(0x200);
                rom.resize(start, 0xFF);
                rom.extend_from_slice(data);
                start
            };
            let arm9_start = place(&mut rom, &self.arm9);
            rom[ARM9_OFFSET..ARM9_OFFSET + 4].copy_from_slice(&(arm9_start as u32).to_le_bytes());
            rom[ARM9_RAM_ADDRESS..ARM9_RAM_ADDRESS + 4].copy_from_slice(&0x0200_0000u32.to_le_bytes());
            rom[ARM9_SIZE..ARM9_SIZE + 4].copy_from_slice(&(self.arm9.len() as u32).to_le_bytes());
            let fnt_start = place(&mut rom, &fnt);
            rom[FNT_OFFSET..FNT_OFFSET + 4].copy_from_slice(&(fnt_start as u32).to_le_bytes());
            rom[FNT_OFFSET + 4..FNT_OFFSET + 8].copy_from_slice(&(fnt.len() as u32).to_le_bytes());
            let fat_start = place(&mut rom, &vec![0; contents.len() * 8]);
            rom[FAT_OFFSET..FAT_OFFSET + 4].copy_from_slice(&(fat_start as u32).to_le_bytes());
            rom[FAT_OFFSET + 4..FAT_OFFSET + 8].copy_from_slice(&((contents.len() * 8) as u32).to_le_bytes());
            let ovt_start = place(&mut rom, &vec![0; self.overlays.len() * OVERLAY_ENTRY_SIZE]);
            rom[OVERLAY_TABLE_OFFSET..OVERLAY_TABLE_OFFSET + 4].copy_from_slice(&(ovt_start as u32).to_le_bytes());
            rom[OVERLAY_TABLE_SIZE..OVERLAY_TABLE_SIZE + 4].copy_from_slice(&((self.overlays.len() * OVERLAY_ENTRY_SIZE) as u32).to_le_bytes());
            for (id, data) in contents.iter().enumerate() {
                let start = place(&mut rom, data);
                let fat = fat_start + id * 8;
                rom[fat..fat + 4].copy_from_slice(&(start as u32).to_le_bytes());
                rom[fat + 4..fat + 8].copy_from_slice(&((start + data.len()) as u32).to_le_bytes());
            }
            for (i, (_, compress)) in self.overlays.iter().enumerate() {
                let entry = ovt_start + i * OVERLAY_ENTRY_SIZE;
                rom[entry..entry + 4].copy_from_slice(&(i as u32).to_le_bytes());
                rom[entry + 0x18..entry + 0x1C].copy_from_slice(&(i as u32).to_le_bytes());
                let info = if *compress { contents[i].len() as u32 | 1 << 24 } else { 0 };
                rom[entry + 0x1C..entry + 0x20].copy_from_slice(&info.to_le_bytes());
            }
            let used = rom.len() as u32;
            rom[USED_ROM_SIZE..USED_ROM_SIZE + 4].copy_from_slice(&used.to_le_bytes());
            let crc = crc16(&rom[..HEADER_CRC]);
            rom[HEADER_CRC..HEADER_CRC + 2].copy_from_slice(&crc.to_le_bytes());
            rom
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_rom::Builder;
    use super::*;

    #[test]
    fn crc16_matches_the_modbus_check_value() {
        assert_eq!(crc16(b"123456789"), 0x4B37);
    }

    fn sample() -> NdsRom {
        let mut builder = Builder::new();
        builder.files.push(("a/0/3/7".into(), vec![7; 10]));
        builder.files.push(("a/0/3/8".into(), vec![8; 10]));
        builder.files.push(("fielddata/encountdata/d_enc_data.narc".into(), vec![1, 2, 3]));
        builder.files.push(("top.bin".into(), vec![9]));
        builder.overlays.push((vec![5; 64], false));
        builder.overlays.push(((0..200u32).map(|i| (i % 7) as u8).collect(), true));
        NdsRom::new(builder.build()).unwrap()
    }

    fn file_at<'a>(rom: &'a NdsRom, path: &str) -> &'a [u8] {
        let view = rom.view();
        &rom.bytes[view.file_range(view.file_id(path).unwrap())]
    }

    #[test]
    fn finds_files_by_path_through_nested_directories() {
        let rom = sample();
        assert_eq!(file_at(&rom, "a/0/3/7"), &[7; 10]);
        assert_eq!(file_at(&rom, "a/0/3/8"), &[8; 10]);
        assert_eq!(file_at(&rom, "fielddata/encountdata/d_enc_data.narc"), &[1, 2, 3]);
        assert_eq!(file_at(&rom, "top.bin"), &[9]);
        assert_eq!(rom.view().file_id("a/0/3/9"), None);
        assert_eq!(rom.view().file_id("a/0/4/7"), None);
    }

    #[test]
    fn a_grown_file_moves_to_the_end_and_the_header_stays_valid() {
        let mut rom = sample();
        let id = rom.view().file_id("a/0/3/7").unwrap();
        let neighbour = file_at(&rom, "a/0/3/8").to_vec();
        rom.replace_file(id, &[3; 5000]);
        assert_eq!(file_at(&rom, "a/0/3/7"), &[3; 5000]);
        assert_eq!(file_at(&rom, "a/0/3/8"), &neighbour[..], "other files must not move");
        assert!(is_nds(&rom.bytes), "header CRC must be updated");
        rom.replace_file(id, &[4; 3]);
        assert_eq!(file_at(&rom, "a/0/3/7"), &[4; 3], "a smaller file is stored in place");
    }

    #[test]
    fn compressed_overlays_are_read_decompressed_and_written_back_plain() {
        let mut rom = sample();
        let expected: Vec<u8> = (0..200u32).map(|i| (i % 7) as u8).collect();
        assert_eq!(rom.view().overlay(1).unwrap(), expected);
        assert_eq!(rom.view().overlay(0).unwrap(), vec![5; 64]);

        let mut changed = expected.clone();
        changed[100] = 0xAB;
        rom.write_overlay(1, &changed).unwrap();
        assert_eq!(rom.view().overlay(1).unwrap(), changed, "stored plain, flag cleared");
        assert!(rom.view().overlay(9).is_err());
    }

    #[test]
    fn a_compressed_arm9_is_compressed_again_and_its_size_fields_follow() {
        // ARM9 with a raw prefix holding the module parameters, then compressible code
        let mut arm9 = vec![0u8; 0x800];
        let params = 0x200;
        arm9[params + 0x1C..params + 0x24].copy_from_slice(&NITROCODE);
        arm9.extend((0..20_000u32).map(|i| [0x00, 0x20, 0x47, 0x70][(i % 4) as usize] ^ (i % 97 == 0) as u8));
        let mut packed = blz::compress(&arm9, 0x800);
        // the game stores the RAM end of the compressed ARM9 in the module parameters
        let end = 0x0200_0000u32 + packed.len() as u32;
        packed[params + 0x14..params + 0x18].copy_from_slice(&end.to_le_bytes());
        arm9[params + 0x14..params + 0x18].copy_from_slice(&end.to_le_bytes());
        let mut builder = Builder::new();
        builder.arm9 = packed;
        builder.files.push(("after/arm9.bin".into(), vec![0x5A; 300]));
        builder.overlays.push((vec![6; 40], false));
        let mut rom = NdsRom::new(builder.build()).unwrap();

        let (mut code, prefix) = rom.view().arm9().unwrap();
        assert_eq!(code, arm9);
        assert!(prefix.unwrap() >= 0x800);
        // scatter changes so the new ARM9 can't stay as small as the original
        for i in (0x900..code.len()).step_by(7) {
            code[i] ^= 0x5A;
        }
        rom.write_arm9(&code, prefix).unwrap();
        assert!(is_nds(&rom.bytes));
        let new_size = read_u32(&rom.bytes, ARM9_SIZE);
        let start = read_u32(&rom.bytes, ARM9_OFFSET) as usize;
        assert_eq!(read_u32(&rom.bytes, start + params + 0x14), 0x0200_0000 + new_size, "module params track the size");
        let (again, _) = rom.view().arm9().unwrap();
        code[params + 0x14..params + 0x18].copy_from_slice(&(0x0200_0000 + new_size).to_le_bytes());
        assert!(again == code, "the ARM9 must read back as written, apart from the size field");
        assert_eq!(file_at(&rom, "after/arm9.bin"), &[0x5A; 300], "files behind the ARM9 moved with their FAT entries");
        assert_eq!(rom.view().overlay(0).unwrap(), vec![6; 40], "and the overlay table followed");
    }

    #[test]
    fn extending_the_arm9_grows_its_itcm_part_and_moves_what_follows() {
        const RAM: u32 = 0x0200_0000;
        let prefix = [0xAB; 4];
        // code with the autoload pointers, ITCM part (0x40), DTCM part (0x20), copy table
        let mut arm9 = vec![0u8; 0x100];
        arm9[0x10..0x14].copy_from_slice(&prefix);
        let (itcm, dtcm, table) = (0x80usize, 0xC0usize, 0xE0usize);
        write_u32(&mut arm9, 0x14, RAM + table as u32);
        write_u32(&mut arm9, 0x18, RAM + 0x100);
        write_u32(&mut arm9, 0x1C, RAM + itcm as u32);
        write_u32(&mut arm9, table + 4, 0x40);
        arm9[dtcm..dtcm + 0x20].fill(0xDD);

        let space = extend_arm9(&mut arm9, 0x30, &prefix, RAM).unwrap();
        assert_eq!((space, arm9.len()), (dtcm, 0x130));
        assert_eq!(read_u32(&arm9, 0x14), RAM + table as u32 + 0x30, "the copy table moved");
        assert_eq!(read_u32(&arm9, 0x18), RAM + 0x130, "the ARM9 end");
        assert_eq!(read_u32(&arm9, table + 0x30 + 4), 0x70, "the ITCM part grew");
        assert_eq!(&arm9[dtcm + 0x30..dtcm + 0x50], &[0xDD; 0x20], "the DTCM part moved back");

        let mut builder = Builder::new();
        builder.arm9 = vec![1; 0x100];
        builder.files.push(("after/arm9.bin".into(), vec![0x5A; 30]));
        let mut rom = NdsRom::new(builder.build()).unwrap();
        rom.write_arm9(&arm9, None).unwrap();
        assert_eq!(rom.view().arm9().unwrap().0, arm9, "an uncompressed ARM9 may grow as well");
        assert_eq!(file_at(&rom, "after/arm9.bin"), &[0x5A; 30]);
    }
}
