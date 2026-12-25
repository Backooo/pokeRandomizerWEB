use crate::gen3::constants::{MAX_PC_ITEM_QUANTITY, POTION, RARE_CANDY};
use crate::bytes::{read_u16, write_u16};

/// Replaces the Potion in the new-game PC with a full stack of Rare Candies.
/// `offset` points at the first new-game PC item slot: `item_id u16`, `quantity u16`. Every
/// Gen 3 game starts with one Potion there; anything else means the ini offset is wrong for this ROM.
pub fn give_rare_candies(rom: &mut [u8], offset: usize) -> Result<(), String> {
    if offset + 4 > rom.len() || read_u16(rom, offset) != POTION || read_u16(rom, offset + 2) != 1 {
        return Err("The new-game PC item isn't where the ini says, so no Rare Candies.".into());
    }
    write_u16(rom, offset, RARE_CANDY);
    write_u16(rom, offset + 2, MAX_PC_ITEM_QUANTITY);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_rare_candy_and_max_quantity_into_the_first_pc_slot() {
        // Emerald (U) layout: Potion x1, then the {0, 0} terminator slot
        let mut rom = vec![0xAA, 0x0D, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0xAA];

        give_rare_candies(&mut rom, 1).unwrap();

        assert_eq!(&rom[1..3], &RARE_CANDY.to_le_bytes());
        assert_eq!(&rom[3..5], &999u16.to_le_bytes());
        assert_eq!(&rom[5..9], &[0, 0, 0, 0], "the terminator slot must stay, or the game reads past the list");
        assert_eq!((rom[0], rom[9]), (0xAA, 0xAA));
    }

    #[test]
    fn anything_but_one_potion_at_the_offset_is_left_alone() {
        let mut rom = vec![0x0D, 0x00, 0x02, 0x00, 0x44, 0x00, 0x01, 0x00, 0x0D, 0x00];
        let before = rom.clone();
        assert!(give_rare_candies(&mut rom, 0).is_err(), "two Potions");
        assert!(give_rare_candies(&mut rom, 4).is_err(), "a Rare Candy already");
        assert!(give_rare_candies(&mut rom, 8).is_err(), "past the end");
        assert_eq!(rom, before);
    }
}
