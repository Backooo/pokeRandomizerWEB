//! Nintendo's LZ77 variants (types 0x10 and 0x11), which Gen 5 uses for Pokémon sprites. A header
//! byte names the type, 3 bytes give the decompressed size; then flag bytes, MSB first, tell
//! literal bytes from back-references.

pub fn decompress(data: &[u8]) -> Result<Vec<u8>, &'static str> {
    let broken = "broken LZ data";
    let kind = *data.first().ok_or(broken)?;
    if kind != 0x10 && kind != 0x11 {
        return Err("not LZ10 or LZ11 data");
    }
    let size = data.get(1..4).ok_or(broken)?.iter().rev().fold(0usize, |v, &b| v << 8 | b as usize);
    let mut out = Vec::with_capacity(size);
    let mut pos = 4;
    let mut next = || {
        pos += 1;
        data.get(pos - 1).copied().ok_or(broken)
    };
    while out.len() < size {
        let flags = next()?;
        for bit in (0..8).rev() {
            if out.len() >= size {
                break;
            }
            if flags >> bit & 1 == 0 {
                out.push(next()?);
                continue;
            }
            let b0 = next()? as usize;
            let (length, distance) = if kind == 0x10 {
                let b1 = next()? as usize;
                ((b0 >> 4) + 3, ((b0 & 0xF) << 8 | b1) + 1)
            } else {
                match b0 >> 4 {
                    0 => {
                        let (b1, b2) = (next()? as usize, next()? as usize);
                        (((b0 & 0xF) << 4 | b1 >> 4) + 0x11, ((b1 & 0xF) << 8 | b2) + 1)
                    }
                    1 => {
                        let (b1, b2, b3) = (next()? as usize, next()? as usize, next()? as usize);
                        (((b0 & 0xF) << 12 | b1 << 4 | b2 >> 4) + 0x111, ((b2 & 0xF) << 8 | b3) + 1)
                    }
                    n => {
                        let b1 = next()? as usize;
                        (n + 1, ((b0 & 0xF) << 8 | b1) + 1)
                    }
                }
            };
            let start = out.len().checked_sub(distance).ok_or(broken)?;
            for i in 0..length.min(size - out.len()) {
                out.push(out[start + i]);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literals_and_back_references_of_both_kinds() {
        // "abc" then copy 6 bytes from 3 back: "abcabcabc"
        let lz10 = [0x10, 9, 0, 0, 0b0001_0000, b'a', b'b', b'c', 0x30, 0x02];
        assert_eq!(decompress(&lz10).unwrap(), b"abcabcabc");
        // LZ11: 2-byte form (length 6 = 5 + 1), then the 3-byte form (length 0x11 + 1)
        let lz11 = [0x11, 27, 0, 0, 0b0001_1000, b'a', b'b', b'c', 0x50, 0x02, 0x00, 0x10, 0x08];
        assert_eq!(decompress(&lz11).unwrap(), [b"abcabcabc".as_slice(), &b"abcabcabcabcabcabc"[..18]].concat());
        assert!(decompress(&[0x40, 1, 0, 0]).is_err());
        assert!(decompress(&[0x10, 9, 0, 0, 0b1000_0000, 0x30, 0x02]).is_err(), "a reference before the start");
    }
}
