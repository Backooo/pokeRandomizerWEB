//! BPS patches (byuu's format): a randomized ROM can be shared without sharing the ROM itself.
//! Only SourceRead and TargetRead actions are needed, since randomizing changes bytes in place.

use crc32fast::hash;

const SOURCE_READ: u64 = 0;
const TARGET_READ: u64 = 1;

fn write_number(out: &mut Vec<u8>, mut n: u64) {
    loop {
        let low = (n & 0x7F) as u8;
        n >>= 7;
        if n == 0 {
            out.push(0x80 | low);
            return;
        }
        out.push(low);
        n -= 1;
    }
}

/// A patch that turns `source` into `target`.
pub fn create(source: &[u8], target: &[u8]) -> Vec<u8> {
    let mut patch = b"BPS1".to_vec();
    write_number(&mut patch, source.len() as u64);
    write_number(&mut patch, target.len() as u64);
    write_number(&mut patch, 0); // no metadata

    let same = |i: usize| source.get(i) == Some(&target[i]);
    let mut i = 0;
    while i < target.len() {
        let start = i;
        let unchanged = same(i);
        while i < target.len() && same(i) == unchanged {
            i += 1;
        }
        let action = if unchanged { SOURCE_READ } else { TARGET_READ };
        write_number(&mut patch, ((i - start - 1) as u64) << 2 | action);
        if !unchanged {
            patch.extend_from_slice(&target[start..i]);
        }
    }

    patch.extend_from_slice(&hash(source).to_le_bytes());
    patch.extend_from_slice(&hash(target).to_le_bytes());
    let patch_crc = hash(&patch);
    patch.extend_from_slice(&patch_crc.to_le_bytes());
    patch
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_number(patch: &[u8], pos: &mut usize) -> u64 {
        let (mut n, mut shift) = (0u64, 1u64);
        loop {
            let byte = patch[*pos] as u64;
            *pos += 1;
            n += (byte & 0x7F) * shift;
            if byte & 0x80 != 0 {
                return n;
            }
            shift <<= 7;
            n += shift;
        }
    }

    /// A minimal BPS applier (all four actions), to check `create` against the format.
    fn apply(source: &[u8], patch: &[u8]) -> Vec<u8> {
        assert_eq!(&patch[..4], b"BPS1");
        let footer = patch.len() - 12;
        assert_eq!(hash(&patch[..footer + 8]).to_le_bytes(), patch[footer + 8..], "patch CRC");
        let mut pos = 4;
        assert_eq!(read_number(patch, &mut pos) as usize, source.len());
        let target_len = read_number(patch, &mut pos) as usize;
        let metadata = read_number(patch, &mut pos) as usize;
        pos += metadata;
        let mut target = Vec::with_capacity(target_len);
        let (mut source_rel, mut target_rel) = (0i64, 0i64);
        while pos < footer {
            let command = read_number(patch, &mut pos);
            let len = (command >> 2) as usize + 1;
            match command & 3 {
                0 => {
                    let at = target.len();
                    target.extend_from_slice(&source[at..at + len]);
                }
                1 => {
                    target.extend_from_slice(&patch[pos..pos + len]);
                    pos += len;
                }
                action => {
                    let raw = read_number(patch, &mut pos) as i64;
                    let delta = if raw & 1 != 0 { -(raw >> 1) } else { raw >> 1 };
                    if action == 2 {
                        source_rel += delta;
                        for _ in 0..len {
                            target.push(source[source_rel as usize]);
                            source_rel += 1;
                        }
                    } else {
                        target_rel += delta;
                        for _ in 0..len {
                            target.push(target[target_rel as usize]);
                            target_rel += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(hash(source).to_le_bytes(), patch[footer..footer + 4], "source CRC");
        assert_eq!(hash(&target).to_le_bytes(), patch[footer + 4..footer + 8], "target CRC");
        target
    }

    #[test]
    fn numbers_use_bps_varint_encoding() {
        let mut out = Vec::new();
        write_number(&mut out, 0);
        write_number(&mut out, 127);
        write_number(&mut out, 128);
        assert_eq!(out, [0x80, 0xFF, 0x00, 0x80]);
    }

    #[test]
    fn round_trips_changed_runs_at_the_start_middle_and_end() {
        let source: Vec<u8> = (0..1000u32).map(|i| (i * 7) as u8).collect();
        let mut target = source.clone();
        target[0] ^= 1;
        target[500..505].copy_from_slice(&[1, 2, 3, 4, 5]);
        target[999] ^= 0xFF;
        assert_eq!(apply(&source, &create(&source, &target)), target);
    }

    #[test]
    fn handles_identical_files_and_a_longer_target() {
        let source = vec![9u8; 300];
        assert_eq!(apply(&source, &create(&source, &source)), source);
        let mut longer = source.clone();
        longer.extend_from_slice(&[1, 2, 3]);
        assert_eq!(apply(&source, &create(&source, &longer)), longer);
    }

    #[test]
    #[ignore = "requires a local Emerald (U) ROM file that is not checked into the repo"]
    fn patches_a_randomized_rom_in_a_small_file() {
        let rom = crate::read_test_rom(crate::EMERALD_U);
        let randomized = crate::randomize_rom(rom.clone(), 5, crate::Options::new()).unwrap();
        let patch = create(&rom, &randomized);
        assert!(apply(&rom, &patch) == randomized);
        assert!(patch.len() < 200_000, "patch is {} bytes", patch.len());
    }
}
