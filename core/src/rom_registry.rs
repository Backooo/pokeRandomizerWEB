use crate::static_encounters::{
    StaticEncounter, STATIC_ENCOUNTERS, STATIC_ENCOUNTERS_FR, STATIC_ENCOUNTERS_DE,
    STATIC_ENCOUNTERS_ES, STATIC_ENCOUNTERS_IT, STATIC_ENCOUNTERS_JP,
};

pub struct RomInfo {
    pub name: &'static str,
    pub wild_pokemon_table_offset: u32,
    pub starter_pokemon_offset: u32,
    pub static_encounters: &'static [StaticEncounter],
}

const KNOWN_ROMS: &[(u32, RomInfo)] = &[
    (0x1F1C08FB, RomInfo {name: "Pokemon - Emerald Version (USA, Europe)", wild_pokemon_table_offset: 0x552D48, starter_pokemon_offset: 0x5B1DF8, static_encounters: STATIC_ENCOUNTERS}),
    (0xA3FDCCB1, RomInfo {name: "Pokemon - Emerald Version (France)", wild_pokemon_table_offset: 0x557C34, starter_pokemon_offset: 0x5B63E4, static_encounters: STATIC_ENCOUNTERS_FR}),
    (0x34C9DF89, RomInfo {name: "Pokemon - Emerald Version (Germany)", wild_pokemon_table_offset: 0x564A78, starter_pokemon_offset: 0x5C2FB0, static_encounters: STATIC_ENCOUNTERS_DE}),
    (0x8C4D3108, RomInfo {name: "Pokemon - Emerald Version (Spain)", wild_pokemon_table_offset: 0x5563A4, starter_pokemon_offset: 0x5B49FC, static_encounters: STATIC_ENCOUNTERS_ES}),
    (0xA0AEC80A, RomInfo {name: "Pokemon - Emerald Version (Italy)", wild_pokemon_table_offset: 0x54FA8C, starter_pokemon_offset: 0x5AE994, static_encounters: STATIC_ENCOUNTERS_IT}),
    (0x4881F3F8, RomInfo {name: "Pokemon - Emerald Version (Japan)", wild_pokemon_table_offset: 0x52D9F4, starter_pokemon_offset: 0x590C08, static_encounters: STATIC_ENCOUNTERS_JP}),
];

pub fn lookup_rom(hash: u32) -> Option<&'static RomInfo> {
    KNOWN_ROMS.iter().find(|entry| entry.0 == hash).map(|entry| &entry.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_known_crc32_resolves_to_its_own_entry() {
        for (crc32, info) in KNOWN_ROMS {
            let found = lookup_rom(*crc32).expect("a known CRC32 must resolve via lookup_rom");
            assert_eq!(found.name, info.name);
        }
    }

    #[test]
    fn unknown_crc32_returns_none() {
        // not one of the CRC32 values in KNOWN_ROMS
        assert!(lookup_rom(0xDEAD_BEEF).is_none());
    }

    #[test]
    fn crc32_keys_are_unique() {
        for (i, (crc_a, _)) in KNOWN_ROMS.iter().enumerate() {
            for (crc_b, _) in &KNOWN_ROMS[i + 1..] {
                assert_ne!(crc_a, crc_b, "duplicate CRC32 key in KNOWN_ROMS — two entries would be indistinguishable");
            }
        }
    }

    #[test]
    fn every_known_rom_has_nonzero_core_offsets() {
        for (_, info) in KNOWN_ROMS {
            assert_ne!(info.wild_pokemon_table_offset, 0, "{}: wild_pokemon_table_offset is 0", info.name);
            assert_ne!(info.starter_pokemon_offset, 0, "{}: starter_pokemon_offset is 0", info.name);
        }
    }

    #[test]
    fn every_known_rom_has_static_encounters() {
        for (_, info) in KNOWN_ROMS {
            assert!(!info.static_encounters.is_empty(), "{}: static_encounters is empty", info.name);
        }
    }
}