
pub struct RomInfo {
    pub name: &'static str,
    pub wild_pokemon_table_offset: u32,
    pub starter_pokemon_offset: u32,
}

const KNOWN_ROMS: &[(u32, RomInfo)] = &[
    (521931003, RomInfo {name: "Pokemon - Emerald Version (USA, Europe)", wild_pokemon_table_offset: 0x552D48, starter_pokemon_offset: 0x5B1DF8}),
];

pub fn lookup_rom(hash: u32) -> Option<&'static RomInfo> {
    KNOWN_ROMS.iter().find(|entry| entry.0 == hash).map(|entry| &entry.1)
}