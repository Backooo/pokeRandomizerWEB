//! NARC archives: the DS games' file bundles. Members are edited in place, so only their
//! positions are needed: `BTAF` lists start/end per member relative to the `GMIF` data.

use std::ops::Range;

fn u16_at(data: &[u8], offset: usize) -> Option<usize> {
    Some(u16::from_le_bytes(data.get(offset..offset + 2)?.try_into().ok()?) as usize)
}

fn u32_at(data: &[u8], offset: usize) -> Option<usize> {
    Some(u32::from_le_bytes(data.get(offset..offset + 4)?.try_into().ok()?) as usize)
}

/// Each member's byte range inside `narc`.
pub fn members(narc: &[u8]) -> Result<Vec<Range<usize>>, &'static str> {
    let broken = "broken NARC archive";
    if narc.get(..4) != Some(b"NARC") {
        return Err("not a NARC archive");
    }
    let btaf = u16_at(narc, 0x0C).ok_or(broken)?;
    if narc.get(btaf..btaf + 4) != Some(b"BTAF") {
        return Err(broken);
    }
    let btnf = btaf + u32_at(narc, btaf + 4).ok_or(broken)?;
    let gmif = btnf + u32_at(narc, btnf + 4).ok_or(broken)?;
    if narc.get(gmif..gmif + 4) != Some(b"GMIF") {
        return Err(broken);
    }
    let data = gmif + 8;
    let count = u16_at(narc, btaf + 8).ok_or(broken)?;
    (0..count)
        .map(|i| {
            let entry = btaf + 12 + i * 8;
            let range = data + u32_at(narc, entry).ok_or(broken)?..data + u32_at(narc, entry + 4).ok_or(broken)?;
            if range.start > range.end || range.end > narc.len() { Err(broken) } else { Ok(range) }
        })
        .collect()
}

/// Builds a NARC with the given members, for tests of code that reads them.
#[cfg(test)]
pub fn build(files: &[Vec<u8>]) -> Vec<u8> {
    let mut btaf = b"BTAF".to_vec();
    btaf.extend_from_slice(&((12 + files.len() * 8) as u32).to_le_bytes());
    btaf.extend_from_slice(&(files.len() as u16).to_le_bytes());
    btaf.extend_from_slice(&[0, 0]);
    let mut gmif_data = Vec::new();
    for file in files {
        btaf.extend_from_slice(&(gmif_data.len() as u32).to_le_bytes());
        gmif_data.extend_from_slice(file);
        btaf.extend_from_slice(&(gmif_data.len() as u32).to_le_bytes());
        while gmif_data.len() % 4 != 0 {
            gmif_data.push(0xFF);
        }
    }
    let btnf: Vec<u8> = [b"BTNF".to_vec(), 16u32.to_le_bytes().to_vec(), vec![4, 0, 0, 0, 0, 0, 1, 0]].concat();
    let mut gmif = b"GMIF".to_vec();
    gmif.extend_from_slice(&((8 + gmif_data.len()) as u32).to_le_bytes());
    gmif.extend_from_slice(&gmif_data);
    let total = 16 + btaf.len() + btnf.len() + gmif.len();
    let mut narc = b"NARC".to_vec();
    narc.extend_from_slice(&[0xFE, 0xFF, 0x00, 0x01]);
    narc.extend_from_slice(&(total as u32).to_le_bytes());
    narc.extend_from_slice(&[0x10, 0x00, 0x03, 0x00]);
    [narc, btaf, btnf, gmif].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_every_member() {
        let files = vec![vec![1, 2, 3], vec![], vec![9; 10]];
        let narc = build(&files);
        let ranges = members(&narc).unwrap();
        assert_eq!(ranges.len(), 3);
        for (range, file) in ranges.iter().zip(&files) {
            assert_eq!(&narc[range.clone()], &file[..]);
        }
    }

    #[test]
    fn rejects_other_data() {
        assert!(members(b"NOPE").is_err());
        let mut narc = build(&[vec![1]]);
        narc.truncate(narc.len() - 4); // the member and its padding
        assert!(members(&narc).is_err(), "a member past the end");
    }
}
