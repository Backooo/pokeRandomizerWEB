//! Roaming Pokémon: Latios or Latias in Ruby/Sapphire/Emerald, the legendary beasts in FireRed and
//! LeafGreen. Their species are constants in the code that creates the roamer; Ruby, Emerald and
//! FRLG first need UPR-FVX's patches (`applyRubyRoamerPatch`, `applyEmeraldRoamerPatch`, the
//! `RoamingPokemonTweak` IPS files) to give every roamer its own constant.

use rand::rngs::StdRng;

use crate::bytes::{read_u16, write_u16, write_u32};
use crate::ips;
use crate::rom_registry::RomInfo;
use crate::species_pool::SpeciesPool;

const LATIOS: u16 = 381; // dex number

pub enum RoamerPatch {
    /// Sapphire: each roamer already has its own constant.
    Unneeded,
    /// Function offsets from `FindMapsWithMonFunctionStartOffset` and `CreateInitialRoamerMonFunctionStartOffset`.
    Ruby { find_maps_with_mon: usize, create_roamer: usize },
    Emerald { create_roamer: usize },
    Frlg(&'static [u8]),
    /// No patch for this version (FRLG outside the USA): the roamers stay.
    Unavailable,
}

/// The patch an ini section needs; `game` is its name up to the bracket, e.g. "Ruby".
pub fn roamer_patch(game: &str, find_maps_with_mon: Option<usize>, create_roamer: Option<usize>, tweak: Option<&str>) -> RoamerPatch {
    match (game, find_maps_with_mon, create_roamer, tweak) {
        ("Sapphire", ..) => RoamerPatch::Unneeded,
        ("Ruby", Some(find_maps_with_mon), Some(create_roamer), _) => RoamerPatch::Ruby { find_maps_with_mon, create_roamer },
        ("Emerald", _, Some(create_roamer), _) => RoamerPatch::Emerald { create_roamer },
        (_, _, _, Some("hardcoded_statics/roamers/fr_roamers_10")) => RoamerPatch::Frlg(include_bytes!("../../patches/roamers/fr_roamers_10.ips")),
        (_, _, _, Some("hardcoded_statics/roamers/fr_roamers_11")) => RoamerPatch::Frlg(include_bytes!("../../patches/roamers/fr_roamers_11.ips")),
        (_, _, _, Some("hardcoded_statics/roamers/lg_roamers_10")) => RoamerPatch::Frlg(include_bytes!("../../patches/roamers/lg_roamers_10.ips")),
        (_, _, _, Some("hardcoded_statics/roamers/lg_roamers_11")) => RoamerPatch::Frlg(include_bytes!("../../patches/roamers/lg_roamers_11.ips")),
        _ => RoamerPatch::Unavailable,
    }
}

/// Ruby computes Latios as `0xCC << 1` in two functions; each gets a pc-relative constant instead.
fn patch_ruby(rom: &mut [u8], find_maps_with_mon: usize, create_roamer: usize, latios: u16) {
    rom[find_maps_with_mon + 22] = 0x57; // ldr r2, [pc, #0x15C]: the second copy of 0x2000000
    write_u32(rom, find_maps_with_mon + 128, latios as u32); // where the first copy was
    rom[find_maps_with_mon + 12..find_maps_with_mon + 16].copy_from_slice(&[0x00, 0x00, 0x1C, 0x48]); // nop; ldr r0, Latios
    rom[create_roamer + 182..create_roamer + 184].copy_from_slice(&[0x00, 0xBD]); // pop {pc} frees 4 bytes
    write_u32(rom, create_roamer + 184, latios as u32);
    rom[create_roamer + 10..create_roamer + 14].copy_from_slice(&[0x00, 0x00, 0x2A, 0x4E]); // nop; ldr r6, Latios
}

/// Emerald loads Latias from a constant but computes Latios; Latios gets a constant as well.
fn patch_emerald(rom: &mut [u8], create_roamer: usize, latios: u16) {
    rom[create_roamer + 14] = 0x41; // ldr r0, [pc, #0x104]: the second copy of 0x03005D8C
    write_u32(rom, create_roamer + 28, latios as u32); // where the first copy was
    rom[create_roamer + 8..create_roamer + 12].copy_from_slice(&[0x00, 0x28, 0x04, 0x4B]); // cmp r0, #0; ldr r3, Latios
    rom[create_roamer + 48..create_roamer + 52].copy_from_slice(&[0x1A, 0x46, 0x00, 0x00]); // mov r2, r3
}

/// Emerald's roamers take the species of their Southern Island statics (UPR links them), so it
/// draws nothing; the other games draw one species per roamer.
pub fn randomize_roamers(rom: &mut [u8], info: &RomInfo, pool: &SpeciesPool, rng: &mut StdRng) {
    let Some(first) = info.roamers.first().map(|r| r.species_offsets[0]) else { return };
    let dex = |id: u16| read_u16(rom, info.pokedex_order_offset as usize + (id as usize - 1) * 2);
    let Some(latios) = (1..=info.pokemon_count as u16).find(|&id| dex(id) == LATIOS) else { return };
    // each check tells an unpatched ROM: Ruby reads 0 there, Emerald a pointer, FRLG free space
    match info.roamer_patch {
        RoamerPatch::Unavailable => return,
        RoamerPatch::Unneeded => {}
        RoamerPatch::Ruby { find_maps_with_mon, create_roamer } if read_u16(rom, first) == 0 => {
            patch_ruby(rom, find_maps_with_mon, create_roamer, latios)
        }
        RoamerPatch::Emerald { create_roamer } if read_u16(rom, first) as u32 > info.pokemon_count => {
            patch_emerald(rom, create_roamer, latios)
        }
        // a ROM cut short has no room for it; its roamers stay
        RoamerPatch::Frlg(patch) if read_u16(rom, first) == 0xFFFF && ips::apply(rom, patch, rom.len()..rom.len()).is_err() => return,
        _ => {}
    }
    for (i, roamer) in info.roamers.iter().enumerate() {
        let species = match info.southern_island_statics.get(i) {
            Some(&index) => read_u16(rom, info.static_encounters[index].species_offsets[0]),
            None => pool.pick(read_u16(rom, roamer.species_offsets[0]), rng),
        };
        for &offset in &roamer.species_offsets {
            write_u16(rom, offset, species);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    use crate::rom_registry::lookup_rom;

    #[test]
    fn the_frlg_patch_gives_each_beast_its_own_constant() {
        let RoamerPatch::Frlg(patch) = roamer_patch("Fire Red", None, None, Some("hardcoded_statics/roamers/fr_roamers_10")) else {
            panic!("FireRed (U) 1.0 has a patch");
        };
        let mut rom = vec![0xFF; 0xA80300];
        ips::apply(&mut rom, patch, 0xA80300..0xA80300).unwrap();
        // Raikou, Entei, Suicune (internal = dex below 252), where the ini's RoamingPokemon{} say
        assert_eq!([read_u16(&rom, 0xA80224), read_u16(&rom, 0xA8021C), read_u16(&rom, 0xA80220)], [243, 244, 245]);
    }

    #[test]
    fn every_version_with_roamers_knows_how_to_reach_them() {
        let emerald = lookup_rom(0x1F1C08FB).expect("Emerald (U)");
        assert!(matches!(emerald.roamer_patch, RoamerPatch::Emerald { create_roamer: 0x161B94 }));
        assert_eq!(emerald.southern_island_statics, [16, 17]);
        assert_eq!(emerald.roamers.len(), 2);
    }

    #[test]
    #[ignore = "requires the local Emerald, Sapphire, Ruby, FireRed and LeafGreen (U) ROMs"]
    fn real_roamers_get_new_species() {
        let mut emerald = crate::read_test_rom(crate::EMERALD_U);
        let info = lookup_rom(crate::hash(&emerald)).unwrap();
        let pool = SpeciesPool::uniform((1..=251).collect());
        let mut rng = StdRng::seed_from_u64(1);
        crate::gen3::static_encounters::randomize_static_encounters(&mut emerald, &info.static_encounters, &pool, &mut rng);
        randomize_roamers(&mut emerald, info, &pool, &mut rng);
        for (roamer, &island) in info.roamers.iter().zip(&info.southern_island_statics) {
            let species = read_u16(&emerald, info.static_encounters[island].species_offsets[0]);
            assert!(roamer.species_offsets.iter().all(|&o| read_u16(&emerald, o) == species), "{}", roamer.name);
        }

        let mut sapphire = crate::read_test_rom("Pokemon - Sapphire Version (USA).gba");
        let info = lookup_rom(crate::hash(&sapphire)).unwrap();
        assert!(matches!(info.roamer_patch, RoamerPatch::Unneeded));
        let roamer = info.roamers[0].species_offsets[0];
        assert_eq!(read_u16(&sapphire, roamer), 407, "Sapphire's roamer is Latias");
        randomize_roamers(&mut sapphire, info, &SpeciesPool::uniform(vec![25]), &mut rng);
        assert!(info.roamers[0].species_offsets.iter().all(|&o| read_u16(&sapphire, o) == 25));

        for file in [crate::test_roms::RUBY_U, crate::test_roms::FIRERED_U, crate::test_roms::LEAFGREEN_U] {
            let mut rom = crate::read_test_rom(file);
            let info = lookup_rom(crate::hash(&rom)).unwrap();
            randomize_roamers(&mut rom, info, &SpeciesPool::uniform(vec![25]), &mut rng);
            for roamer in &info.roamers {
                assert!(roamer.species_offsets.iter().all(|&o| read_u16(&rom, o) == 25), "{file}: {}", roamer.name);
            }
        }
    }
}
