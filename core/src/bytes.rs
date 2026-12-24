//! Little-endian reads and writes (the byte order of every GBA and DS value) and pattern search.

pub fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

pub fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

pub fn write_u16(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

pub fn write_u32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

/// Where `needle` starts, if it occurs exactly once in `haystack`.
pub fn find_unique(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return None;
    }
    let mut found = haystack.windows(needle.len()).enumerate().filter(|(_, w)| *w == needle).map(|(i, _)| i);
    match (found.next(), found.next()) {
        (Some(position), None) => Some(position),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_unique_rejects_missing_repeated_and_empty_patterns() {
        assert_eq!(find_unique(&[1, 2, 3, 2, 3], &[1, 2]), Some(0));
        assert_eq!(find_unique(&[1, 2, 3, 2, 3], &[2, 3]), None, "found twice");
        assert_eq!(find_unique(&[1, 2, 3], &[4]), None);
        assert_eq!(find_unique(&[1, 2, 3], &[]), None);
    }
}
