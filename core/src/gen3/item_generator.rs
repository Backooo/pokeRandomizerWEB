use crate::gen3::constants::{MAX_PC_ITEM_QUANTITY, RARE_CANDY};

/// Replaces the Potion in the new-game PC with a full stack of Rare Candies.
/// `offset` points at the first new-game PC item slot: `item_id u16`, `quantity u16`.
pub fn give_rare_candies(rom: &mut Vec<u8>, offset: usize) {
    rom[offset..offset + 2].copy_from_slice(&RARE_CANDY.to_le_bytes());
    rom[offset + 2..offset + 4].copy_from_slice(&MAX_PC_ITEM_QUANTITY.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_rare_candy_and_max_quantity_into_the_first_pc_slot() {
        // Emerald (U) layout: Potion x1, then the {0, 0} terminator slot
        let mut rom = vec![0xAA, 0x0D, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0xAA];

        give_rare_candies(&mut rom, 1);

        assert_eq!(&rom[1..3], &RARE_CANDY.to_le_bytes());
        assert_eq!(&rom[3..5], &999u16.to_le_bytes());
        assert_eq!(&rom[5..9], &[0, 0, 0, 0], "the terminator slot must stay, or the game reads past the list");
        assert_eq!((rom[0], rom[9]), (0xAA, 0xAA));
    }
}
