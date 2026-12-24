//! NARC archives: the DS games' file bundles. Most members are edited in place, so only their
//! positions are needed: `BTAF` lists start/end per member relative to the `GMIF` data. Members
//! that change size need the archive rebuilt.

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

/// The archive again with new members; its name table (`BTNF`) stays as it was.
pub fn rebuild(narc: &[u8], files: &[Vec<u8>]) -> Result<Vec<u8>, &'static str> {
    members(narc)?;
    let btaf = u16_at(narc, 0x0C).ok_or("broken NARC archive")?;
    let btnf = btaf + u32_at(narc, btaf + 4).ok_or("broken NARC archive")?;
    let gmif = btnf + u32_at(narc, btnf + 4).ok_or("broken NARC archive")?;
    Ok(assemble(&narc[btnf..gmif], files))
}

/// Builds a NARC without file names, for tests of code that reads them.
#[cfg(test)]
pub fn build(files: &[Vec<u8>]) -> Vec<u8> {
    let btnf: Vec<u8> = [b"BTNF".to_vec(), 16u32.to_le_bytes().to_vec(), vec![4, 0, 0, 0, 0, 0, 1, 0]].concat();
    assemble(&btnf, files)
}

fn assemble(btnf: &[u8], files: &[Vec<u8>]) -> Vec<u8> {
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
    let mut gmif = b"GMIF".to_vec();
    gmif.extend_from_slice(&((8 + gmif_data.len()) as u32).to_le_bytes());
    gmif.extend_from_slice(&gmif_data);
    let total = 16 + btaf.len() + btnf.len() + gmif.len();
    let mut narc = b"NARC".to_vec();
    narc.extend_from_slice(&[0xFE, 0xFF, 0x00, 0x01]);
    narc.extend_from_slice(&(total as u32).to_le_bytes());
    narc.extend_from_slice(&[0x10, 0x00, 0x03, 0x00]);
    [narc, btaf, btnf.to_vec(), gmif].concat()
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
    fn rebuilding_keeps_the_names_and_takes_new_members() {
        let mut narc = build(&[vec![1, 2], vec![3]]);
        let btaf = u16_at(&narc, 0x0C).unwrap();
        let btnf = btaf + u32_at(&narc, btaf + 4).unwrap();
        narc[btnf + 8] = 0x42; // a name table detail that must survive
        let rebuilt = rebuild(&narc, &[vec![7; 9], vec![]]).unwrap();
        let ranges = members(&rebuilt).unwrap();
        assert_eq!((&rebuilt[ranges[0].clone()], ranges[1].len()), (&[7u8; 9][..], 0));
        assert_eq!(rebuilt[btnf + 8], 0x42);
        assert_eq!(u32_at(&rebuilt, 8).unwrap(), rebuilt.len(), "the header holds the new size");
    }

    #[test]
    fn rejects_other_data() {
        assert!(members(b"NOPE").is_err());
        let mut narc = build(&[vec![1]]);
        narc.truncate(narc.len() - 4); // the member and its padding
        assert!(members(&narc).is_err(), "a member past the end");
    }
}
