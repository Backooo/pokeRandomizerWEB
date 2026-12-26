pub const START_ADDRESS:u32  = 0x08000000;

pub const POTION: u16 = 13;

pub const RARE_CANDY: u16 = 68;

pub const MAX_PC_ITEM_QUANTITY: u16 = 999;
/// Unown's internal ID. FRLG take a wild Unown's letter from a per-chamber table indexed by the
/// map number, so one outside the Tanoby Ruins reads past it and can roll personalities forever
/// (pokefirered `GenerateWildMon`); UPR bans it from FRLG's wild Pokémon as well.
pub const UNOWN: u16 = 201;
