//! Minimal ZIP writer for the multi-ROM download: stored (uncompressed) entries only.

use crc32fast::hash;

const LOCAL_HEADER: u32 = 0x04034B50;
const CENTRAL_HEADER: u32 = 0x02014B50;
const END_OF_CENTRAL_DIRECTORY: u32 = 0x06054B50;
const VERSION: u16 = 20; // ZIP 2.0
const UTF8_NAMES: u16 = 1 << 11; // ROM file names may contain "é"
const DOS_DATE_1980_01_01: u16 = (1 << 5) | 1; // a fixed date keeps the output deterministic

// shortcut: no ZIP64, so an archive must stay under 4 GB and 65535 entries; the batch limit
// keeps it far below, upgrade only if that limit ever grows past ~100 ROMs.
pub struct ZipWriter {
    out: Vec<u8>,
    central_directory: Vec<u8>,
    entries: u16,
}

impl ZipWriter {
    /// `capacity`: expected archive size, so a large batch isn't copied while growing.
    pub fn with_capacity(capacity: usize) -> Self {
        ZipWriter { out: Vec::with_capacity(capacity), central_directory: Vec::new(), entries: 0 }
    }

    pub fn add(&mut self, name: &str, data: &[u8]) {
        let local_header_offset = self.out.len() as u32;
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

        self.out.extend_from_slice(&LOCAL_HEADER.to_le_bytes());
        self.out.extend_from_slice(&shared);
        self.out.extend_from_slice(name.as_bytes());
        self.out.extend_from_slice(data);

        let cd = &mut self.central_directory;
        cd.extend_from_slice(&CENTRAL_HEADER.to_le_bytes());
        cd.extend_from_slice(&VERSION.to_le_bytes()); // "version made by"
        cd.extend_from_slice(&shared);
        cd.extend_from_slice(&[0; 10]); // comment length, disk number, internal and external attributes
        cd.extend_from_slice(&local_header_offset.to_le_bytes());
        cd.extend_from_slice(name.as_bytes());
        self.entries += 1;
    }

    pub fn finish(mut self) -> Vec<u8> {
        let cd_offset = self.out.len() as u32;
        let cd_size = self.central_directory.len() as u32;
        self.out.extend_from_slice(&self.central_directory);
        self.out.extend_from_slice(&END_OF_CENTRAL_DIRECTORY.to_le_bytes());
        self.out.extend_from_slice(&[0; 4]); // this disk, disk with the central directory
        self.out.extend_from_slice(&self.entries.to_le_bytes()); // entries on this disk
        self.out.extend_from_slice(&self.entries.to_le_bytes()); // entries in total
        self.out.extend_from_slice(&cd_size.to_le_bytes());
        self.out.extend_from_slice(&cd_offset.to_le_bytes());
        self.out.extend_from_slice(&[0, 0]); // no archive comment
        self.out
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
        let mut zip = ZipWriter::with_capacity(0);
        zip.add("Pokémon-seed1.gba", b"rom bytes");
        zip.add("Pokémon-seed1.sav", b"");
        zip.add("b.txt", &[0xFF; 300]);

        let entries = read_stored_zip(&zip.finish());

        assert_eq!(entries, vec![
            ("Pokémon-seed1.gba".to_string(), b"rom bytes".to_vec()),
            ("Pokémon-seed1.sav".to_string(), Vec::new()),
            ("b.txt".to_string(), vec![0xFF; 300]),
        ]);
    }

    #[test]
    fn an_empty_archive_is_just_the_end_record() {
        let zip = ZipWriter::with_capacity(0).finish();
        assert_eq!(zip.len(), 22);
        assert!(read_stored_zip(&zip).is_empty());
    }
}
