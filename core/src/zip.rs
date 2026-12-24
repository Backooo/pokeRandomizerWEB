//! Minimal ZIP writer for the multi-ROM download: stored (uncompressed) entries only.
//!
//! It hands out the archive piece by piece, so the page can append each piece to a Blob
//! instead of holding the whole archive in wasm memory.

use crc32fast::hash;

const LOCAL_HEADER: u32 = 0x04034B50;
const CENTRAL_HEADER: u32 = 0x02014B50;
const END_OF_CENTRAL_DIRECTORY: u32 = 0x06054B50;
const VERSION: u16 = 20; // ZIP 2.0
const UTF8_NAMES: u16 = 1 << 11; // ROM file names may contain "é"
const DOS_DATE_1980_01_01: u16 = (1 << 5) | 1; // a fixed date keeps the output deterministic

// shortcut: no ZIP64, so `add` refuses archives past 4 GB or 65535 entries; upgrade if a
// batch of DS ROMs ever needs more.
pub struct ZipWriter {
    written: u64,
    central_directory: Vec<u8>,
    entries: u16,
}

impl ZipWriter {
    pub fn new() -> Self {
        ZipWriter { written: 0, central_directory: Vec::new(), entries: 0 }
    }

    /// The next piece of the archive: one entry's local header followed by its data.
    pub fn add(&mut self, name: &str, data: &[u8]) -> Result<Vec<u8>, &'static str> {
        let piece_len = 30 + name.len() + data.len();
        if self.written + piece_len as u64 > u32::MAX as u64 || self.entries == u16::MAX {
            return Err("The download would be bigger than 4 GB. Pick fewer ROMs.");
        }
        let local_header_offset = self.written as u32;
        let size = data.len() as u32;

        // the fields both headers share, from "version needed" to "extra field length"
        let mut shared = Vec::with_capacity(26);
        for field in [VERSION, UTF8_NAMES, 0, 0, DOS_DATE_1980_01_01] {
            shared.extend_from_slice(&field.to_le_bytes()); // version, flags, method, time, date
        }
        for field in [hash(data), size, size] {
            shared.extend_from_slice(&field.to_le_bytes()); // CRC-32, compressed and real size
        }
        shared.extend_from_slice(&(name.len() as u16).to_le_bytes());
        shared.extend_from_slice(&[0, 0]); // no extra field

        let mut piece = Vec::with_capacity(piece_len);
        piece.extend_from_slice(&LOCAL_HEADER.to_le_bytes());
        piece.extend_from_slice(&shared);
        piece.extend_from_slice(name.as_bytes());
        piece.extend_from_slice(data);

        let cd = &mut self.central_directory;
        cd.extend_from_slice(&CENTRAL_HEADER.to_le_bytes());
        cd.extend_from_slice(&VERSION.to_le_bytes()); // "version made by"
        cd.extend_from_slice(&shared);
        cd.extend_from_slice(&[0; 10]); // comment length, disk number, internal and external attributes
        cd.extend_from_slice(&local_header_offset.to_le_bytes());
        cd.extend_from_slice(name.as_bytes());
        self.entries += 1;
        self.written += piece_len as u64;
        Ok(piece)
    }

    /// The last piece of the archive: central directory and end record.
    pub fn finish(self) -> Vec<u8> {
        let mut piece = self.central_directory;
        let cd_size = piece.len() as u32;
        piece.extend_from_slice(&END_OF_CENTRAL_DIRECTORY.to_le_bytes());
        piece.extend_from_slice(&[0; 4]); // this disk, disk with the central directory
        piece.extend_from_slice(&self.entries.to_le_bytes()); // entries on this disk
        piece.extend_from_slice(&self.entries.to_le_bytes()); // entries in total
        piece.extend_from_slice(&cd_size.to_le_bytes());
        piece.extend_from_slice(&(self.written as u32).to_le_bytes()); // central directory offset
        piece.extend_from_slice(&[0, 0]); // no archive comment
        piece
    }
}

/// Reads back the `(name, data)` entries of an archive from `ZipWriter`, via the central directory.
#[cfg(test)]
pub fn read_stored_zip(zip: &[u8]) -> Vec<(String, Vec<u8>)> {
    let u16_at = |pos: usize| u16::from_le_bytes([zip[pos], zip[pos + 1]]) as usize;
    let u32_at = |pos: usize| u32::from_le_bytes(zip[pos..pos + 4].try_into().unwrap()) as usize;

    let eocd = zip.len() - 22;
    assert_eq!(u32_at(eocd) as u32, END_OF_CENTRAL_DIRECTORY);
    let mut cd = u32_at(eocd + 16);
    (0..u16_at(eocd + 10))
        .map(|_| {
            assert_eq!(u32_at(cd) as u32, CENTRAL_HEADER);
            let (crc, size, name_len, local) = (u32_at(cd + 16), u32_at(cd + 24), u16_at(cd + 28), u32_at(cd + 42));
            let name = String::from_utf8(zip[cd + 46..cd + 46 + name_len].to_vec()).unwrap();
            cd += 46 + name_len;

            assert_eq!(u32_at(local) as u32, LOCAL_HEADER);
            assert_eq!(&zip[local + 30..local + 30 + name_len], name.as_bytes(), "local and central names differ");
            let data_start = local + 30 + name_len;
            let data = zip[data_start..data_start + size].to_vec();
            assert_eq!(hash(&data) as usize, crc, "{}: CRC-32 mismatch", name);
            (name, data)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_names_and_data_including_an_empty_file() {
        let mut zip = ZipWriter::new();
        let mut archive = Vec::new();
        archive.extend(zip.add("Pokémon-seed1.gba", b"rom bytes").unwrap());
        archive.extend(zip.add("Pokémon-seed1.sav", b"").unwrap());
        archive.extend(zip.add("b.txt", &[0xFF; 300]).unwrap());
        archive.extend(zip.finish());

        assert_eq!(read_stored_zip(&archive), vec![
            ("Pokémon-seed1.gba".to_string(), b"rom bytes".to_vec()),
            ("Pokémon-seed1.sav".to_string(), Vec::new()),
            ("b.txt".to_string(), vec![0xFF; 300]),
        ]);
    }

    #[test]
    fn an_empty_archive_is_just_the_end_record() {
        let archive = ZipWriter::new().finish();
        assert_eq!(archive.len(), 22);
        assert!(read_stored_zip(&archive).is_empty());
    }

    #[test]
    fn refuses_to_grow_past_4_gb() {
        let mut zip = ZipWriter::new();
        zip.written = u32::MAX as u64 - 40; // as if 4 GB were already handed out
        assert!(zip.add("too-much.gba", &[0; 16]).is_err());
        assert_eq!(zip.entries, 0, "a refused entry must not end up in the central directory");
    }
}
