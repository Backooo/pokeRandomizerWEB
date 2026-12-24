//! IPS patches: `PATCH`, records of a 3-byte offset and a 2-byte size (both big-endian) with that
//! many bytes, or size 0 with a 2-byte run length and one byte to repeat, then `EOF`.

use std::ops::Range;

/// Applies a patch, or changes nothing if a record is cut off, ends past the data (UPR-FVX
/// refuses those as well) or reaches into `new_space` without lying inside it: new code must land
/// in the space made for it, while hooks into the old code stay before it.
pub fn apply(data: &mut [u8], patch: &[u8], new_space: Range<usize>) -> Result<(), String> {
    let broken = || "The IPS patch doesn't fit this data.".to_string();
    let be = |at: usize, len: usize| patch.get(at..at + len).map(|b| b.iter().fold(0usize, |v, &b| v << 8 | b as usize));
    let mut records = Vec::new();
    let mut pos = 5; // after "PATCH"
    while patch.get(pos..pos + 3) != Some(b"EOF") {
        let (offset, size) = (be(pos, 3).ok_or_else(broken)?, be(pos + 3, 2).ok_or_else(broken)?);
        pos += 5;
        let bytes = if size == 0 {
            pos += 3;
            vec![*patch.get(pos - 1).ok_or_else(broken)?; be(pos - 3, 2).ok_or_else(broken)?]
        } else {
            pos += size;
            patch.get(pos - size..pos).ok_or_else(broken)?.to_vec()
        };
        let end = offset + bytes.len();
        if end > data.len() || (end > new_space.start && (offset < new_space.start || end > new_space.end)) {
            return Err(broken());
        }
        records.push((offset, bytes));
    }
    for (offset, bytes) in records {
        data[offset..offset + bytes.len()].copy_from_slice(&bytes);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_records_and_runs_but_nothing_past_the_end() {
        let patch = [b"PATCH".as_slice(), &[0, 0, 1, 0, 2, 7, 8], &[0, 0, 4, 0, 0, 0, 3, 9], b"EOF"].concat();
        let mut data = vec![0u8; 7];
        apply(&mut data, &patch, 3..7).unwrap();
        assert_eq!(data, [0, 7, 8, 0, 9, 9, 9]);
        let mut short = vec![0u8; 6];
        assert!(apply(&mut short, &patch, 6..6).is_err());
        assert!(apply(&mut data, &patch, 2..7).is_err(), "the first record reaches into 2..7 from before");
        assert!(apply(&mut data, &patch, 4..6).is_err(), "the second one ends past 4..6");
        assert_eq!(short, [0; 6], "a patch that doesn't fit leaves the data alone");
    }
}
