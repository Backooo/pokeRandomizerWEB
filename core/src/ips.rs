//! IPS patches: `PATCH`, records of a 3-byte offset and a 2-byte size (both big-endian) with that
//! many bytes, or size 0 with a 2-byte run length and one byte to repeat, then `EOF`.

/// Applies a well-formed patch (the ones this crate embeds); the data grows if a record ends past it.
pub fn apply(data: &mut Vec<u8>, patch: &[u8]) {
    let be = |at: usize, len: usize| patch[at..at + len].iter().fold(0usize, |v, &b| v << 8 | b as usize);
    let mut pos = 5; // after "PATCH"
    while &patch[pos..pos + 3] != b"EOF" {
        let (offset, size) = (be(pos, 3), be(pos + 3, 2));
        pos += 5;
        let bytes = if size == 0 {
            pos += 3;
            vec![patch[pos - 1]; be(pos - 3, 2)]
        } else {
            pos += size;
            patch[pos - size..pos].to_vec()
        };
        if data.len() < offset + bytes.len() {
            data.resize(offset + bytes.len(), 0);
        }
        data[offset..offset + bytes.len()].copy_from_slice(&bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_records_and_runs() {
        let patch = [b"PATCH".as_slice(), &[0, 0, 1, 0, 2, 7, 8], &[0, 0, 4, 0, 0, 0, 3, 9], b"EOF"].concat();
        let mut data = vec![0u8; 5];
        apply(&mut data, &patch);
        assert_eq!(data, [0, 7, 8, 0, 9, 9, 9]);
    }
}
