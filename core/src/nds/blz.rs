//! BLZ ("bottom LZ"), the backwards LZ77 the DS uses for ARM9 binaries and overlays (CUE's blz.c).
//!
//! The data decompresses in place from the end: an 8-byte footer holds the compressed length
//! (low 24 bits) with the header length (high byte), then the size gain. Reading backwards, a flag
//! byte announces 8 tokens, MSB first: a 0 bit copies one literal, a 1 bit reads two bytes,
//! `count = high nibble + 3` and `distance = low 12 bits + 3`. Everything before the compressed
//! length stays raw.

const MIN_MATCH: usize = 3;
const MAX_MATCH: usize = 18;
const MIN_DISTANCE: usize = 3;
const MAX_DISTANCE: usize = 0xFFF + 3;
const MAX_CHAIN: usize = 256; // hash-chain steps per position; plenty for executable code

fn u32_at(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(data[offset..offset + 4].try_into().unwrap())
}

/// The footer's header length is 8 to 11 (8 plus up to 3 bytes of alignment padding).
pub fn looks_compressed(file: &[u8]) -> bool {
    file.len() >= 8 && (0x08..=0x0B).contains(&file[file.len() - 5])
}

/// How many bytes at the start are stored raw.
pub fn raw_prefix_len(file: &[u8]) -> Option<usize> {
    let encoded = (u32_at(file, file.len().checked_sub(8)?) & 0xFF_FFFF) as usize;
    file.len().checked_sub(encoded)
}

/// Decompresses the way the game does: inside one buffer, which only works for data that is
/// safe to decompress in place, and Nintendo's always is.
pub fn decompress(file: &[u8]) -> Result<Vec<u8>, &'static str> {
    let len = file.len();
    if len < 8 {
        return Err("too short to be BLZ data");
    }
    let footer = u32_at(file, len - 8);
    let (header_len, encoded_len) = ((footer >> 24) as usize, (footer & 0xFF_FFFF) as usize);
    let extra = u32_at(file, len - 4) as usize;
    if header_len < 8 || header_len > encoded_len || encoded_len > len {
        return Err("bad BLZ footer");
    }
    let start = len - encoded_len;
    let mut buf = file.to_vec();
    buf.resize(len + extra, 0);
    let (mut src, mut dst) = (len - header_len, len + extra);
    while src > start && dst > start {
        src -= 1;
        let flags = buf[src];
        for bit in 0..8 {
            if src <= start || dst <= start {
                break;
            }
            if flags & (0x80 >> bit) == 0 {
                src -= 1;
                dst -= 1;
                buf[dst] = buf[src];
            } else {
                if src < start + 2 {
                    return Err("BLZ data ends inside a token");
                }
                src -= 2;
                let token = (buf[src + 1] as usize) << 8 | buf[src] as usize;
                let distance = (token & 0xFFF) + MIN_DISTANCE;
                let count = ((token >> 12) + MIN_MATCH).min(dst - start);
                for _ in 0..count {
                    dst -= 1;
                    buf[dst] = *buf.get(dst + distance).ok_or("BLZ copy reaches past the end")?;
                }
            }
        }
    }
    Ok(buf)
}

/// Compresses everything after the first `min_raw_prefix` bytes (code that runs before the game
/// decompresses itself must stay raw). Like blz.c it cuts the compressed part where raw + packed
/// size is smallest, which is also what makes in-place decompression safe.
pub fn compress(data: &[u8], min_raw_prefix: usize) -> Vec<u8> {
    let raw: Vec<u8> = data[min_raw_prefix..].iter().rev().copied().collect(); // work back to front
    let raw_len = raw.len();
    let mut packed: Vec<u8> = Vec::with_capacity(raw_len + raw_len / 8 + 16);
    let (mut best_packed, mut best_raw) = (0, raw_len);

    let hash = |i: usize| ((raw[i] as usize) << 16 | (raw[i + 1] as usize) << 8 | raw[i + 2] as usize) % 65521;
    let mut head = vec![usize::MAX; 65521];
    let mut previous = vec![usize::MAX; raw_len];
    let mut inserted = 0; // positions below this are in the hash chains
    let mut insert_up_to = |end: usize, head: &mut Vec<usize>, previous: &mut Vec<usize>| {
        while inserted < end.min(raw_len.saturating_sub(2)) {
            let h = hash(inserted);
            previous[inserted] = head[h];
            head[h] = inserted;
            inserted += 1;
        }
    };

    let (mut pos, mut flag_at, mut mask) = (0, 0, 0u8);
    while pos < raw_len {
        if mask == 0 {
            flag_at = packed.len();
            packed.push(0);
            mask = 0x80;
        }
        // a match may start at most MIN_DISTANCE before the current position
        insert_up_to(pos.saturating_sub(MIN_DISTANCE - 1), &mut head, &mut previous);
        let (mut best_len, mut best_distance) = (0, 0);
        if pos + MIN_MATCH <= raw_len {
            let mut candidate = head[hash(pos)];
            let mut steps = 0;
            while candidate != usize::MAX && steps < MAX_CHAIN && pos - candidate <= MAX_DISTANCE {
                if pos - candidate >= MIN_DISTANCE {
                    let len = (0..MAX_MATCH.min(raw_len - pos)).take_while(|&k| raw[candidate + k] == raw[pos + k]).count();
                    if len > best_len {
                        (best_len, best_distance) = (len, pos - candidate);
                        if len == MAX_MATCH {
                            break;
                        }
                    }
                }
                candidate = previous[candidate];
                steps += 1;
            }
        }
        if best_len >= MIN_MATCH {
            packed[flag_at] |= mask;
            let token = (best_len - MIN_MATCH) << 12 | (best_distance - MIN_DISTANCE);
            packed.push((token >> 8) as u8);
            packed.push(token as u8);
            pos += best_len;
        } else {
            packed.push(raw[pos]);
            pos += 1;
        }
        mask >>= 1;
        if packed.len() + raw_len - pos < best_packed + best_raw {
            (best_packed, best_raw) = (packed.len(), raw_len - pos);
        }
    }

    // no gain: the data stays uncompressed, without a footer
    if best_packed == 0 || min_raw_prefix + best_raw + best_packed + 11 >= data.len() {
        return data.to_vec();
    }
    let raw_prefix = min_raw_prefix + best_raw;
    let mut out = data[..raw_prefix].to_vec();
    out.extend(packed[..best_packed].iter().rev());
    let mut header_len = 8;
    while out.len() % 4 != 0 {
        out.push(0xFF);
        header_len += 1;
    }
    let encoded_len = best_packed + header_len;
    out.extend_from_slice(&((encoded_len as u32) | (header_len as u32) << 24).to_le_bytes());
    let file_len = out.len() + 4;
    out.extend_from_slice(&((data.len() - file_len) as u32).to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pseudo_code(len: usize) -> Vec<u8> {
        // repetitive like machine code, with some noise
        let mut state = 12345u32;
        (0..len)
            .map(|i| {
                state = state.wrapping_mul(1103515245).wrapping_add(12345);
                if (state >> 16) % 5 == 0 { (state >> 24) as u8 } else { [0x00, 0x20, 0x47, 0x70, 0xB5, 0x1C][i % 6] }
            })
            .collect()
    }

    #[test]
    fn round_trips_and_shrinks_compressible_data() {
        for (len, prefix) in [(1000, 0), (50_000, 0x4000), (4099, 17)] {
            let data = pseudo_code(len);
            let packed = compress(&data, prefix);
            assert!(packed.len() < data.len(), "{} bytes did not shrink", len);
            assert!(looks_compressed(&packed));
            assert!(raw_prefix_len(&packed).unwrap() >= prefix, "the required raw prefix must stay raw");
            assert_eq!(&packed[..prefix], &data[..prefix]);
            assert_eq!(decompress(&packed).unwrap(), data);
        }
    }

    #[test]
    fn long_runs_use_overlapping_matches() {
        let data = vec![0xAAu8; 5000];
        let packed = compress(&data, 0);
        assert!(packed.len() < 700);
        assert_eq!(decompress(&packed).unwrap(), data);
    }

    #[test]
    fn incompressible_data_stays_as_it_is() {
        assert_eq!(compress(b"XYZ", 0), b"XYZ");
    }

    #[test]
    fn rejects_broken_footers() {
        assert!(decompress(&[1, 2, 3]).is_err());
        assert!(decompress(&[0, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0x08, 0, 0, 0, 0]).is_err(), "encoded length past the file");
    }
}
