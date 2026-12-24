//! Roaming Pokémon: Mesprit and Cresselia (Diamond/Pearl), plus the legendary birds (Platinum),
//! Raikou, Entei and Latios or Latias (HeartGold/SoulSilver). Their species are constants in the
//! ARM9 code that creates them; UPR-FVX's patches first give each roamer a constant of its own.

use rand::rngs::StdRng;

use crate::bytes::{read_u16, write_u16, write_u32};
use crate::ips;
use crate::nds::pokemon::script_position;
use crate::nds::{NdsRom, extend_arm9};
use crate::rom_registry::gen4::{Gen4Kind, Gen4RomInfo};
use crate::species_pool::SpeciesPool;

const CRESSELIA: u32 = 488;
/// The base stats' gender ratio; 0xFE means always female.
const GENDER_RATIO: usize = 16;
const ALWAYS_FEMALE: u8 = 0xFE;

pub fn randomize_roamers(nds: &mut NdsRom, info: &Gen4RomInfo, pool: &SpeciesPool, rng: &mut StdRng) -> Result<(), String> {
    let Some(first) = info.roamers.first().map(|roamer| roamer.code[0]) else { return Ok(()) };
    let view = nds.view();
    let (mut arm9, raw_prefix) = view.arm9()?;
    // Platinum inherits the Diamond/Pearl key through CopyFrom, so the kind decides (as in UPR)
    if info.kind == Gen4Kind::DiamondPearl {
        let Some(function) = info.roamer_function else { return Ok(()) };
        if arm9.len() < function + 248 {
            return Err("The roamer code lies outside the ARM9.".into());
        }
        // Diamond/Pearl compute Cresselia as 0x7A << 2; unpatched, that shift sits at +44
        if read_u16(&arm9, function + 44) != 0 {
            write_u32(&mut arm9, function + 244, CRESSELIA); // over Darkrai's constant, which is never used
            arm9[function + 42..function + 46].copy_from_slice(&[0x32, 0x4F, 0x00, 0x00]); // ldr r7, Cresselia; nop
        }
    } else if let Some(patch) = info.roamer_patch {
        // unpatched, the roamer constants lie past the ARM9's end; the patch must land in the new space
        let mut space = arm9.len()..arm9.len();
        if arm9.len() < first + 2 {
            let start = extend_arm9(&mut arm9, info.arm9_extension, &info.tcm_prefix, view.arm9_ram_address())?;
            space = start..start + info.arm9_extension;
        }
        if read_u16(&arm9, first) == 0 {
            ips::apply(&mut arm9, patch, space)?;
        }
    } else {
        return Ok(());
    }
    let scripts = view.narc_members(info.file("Scripts")?)?;
    let stats = view.narc_members(info.file("PokemonStats")?)?;
    let mut script_words = Vec::new();
    for roamer in &info.roamers {
        if roamer.code.iter().any(|&offset| offset + 2 > arm9.len()) {
            return Err("A roamer's species lies outside the ARM9.".into());
        }
        let species = pool.pick(read_u16(&arm9, roamer.code[0]), rng);
        for &offset in &roamer.code {
            write_u16(&mut arm9, offset, species);
        }
        let female = stats.get(species as usize).and_then(|m| nds.bytes.get(m.start + GENDER_RATIO)) == Some(&ALWAYS_FEMALE);
        script_words.extend(roamer.scripts.iter().map(|&entry| (entry, species)));
        script_words.extend(roamer.genders.iter().map(|&entry| (entry, female as u16)));
    }
    for (entry, value) in script_words {
        if let Some(position) = script_position(&scripts, entry, 2) {
            write_u16(&mut nds.bytes, position, value);
        }
    }
    nds.write_arm9(&arm9, raw_prefix)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    use crate::bytes::read_u32;
    use crate::nds::{narc, test_rom::Builder};
    use crate::rom_registry::gen4::lookup_rom;

    const LATIAS: u16 = 380;

    /// A ROM with the Scripts and base stats NARCs (Latias always female) and the given ARM9.
    fn rom(info: &Gen4RomInfo, arm9: Vec<u8>) -> NdsRom {
        let mut builder = Builder::new();
        builder.game_code = info.game_code.as_bytes().try_into().unwrap();
        builder.arm9 = arm9;
        builder.files.push((info.file("Scripts").unwrap().into(), narc::build(&vec![vec![0u8; 0x30]; 360])));
        let mut stats = vec![vec![0u8; 44]; 494];
        stats[LATIAS as usize][GENDER_RATIO] = ALWAYS_FEMALE;
        builder.files.push((info.file("PokemonStats").unwrap().into(), narc::build(&stats)));
        NdsRom::new(builder.build()).unwrap()
    }

    fn check_scripts(rom: &NdsRom, info: &Gen4RomInfo) {
        let scripts = rom.view().narc_members(info.file("Scripts").unwrap()).unwrap();
        for roamer in &info.roamers {
            for &entry in &roamer.scripts {
                assert_eq!(read_u16(&rom.bytes, script_position(&scripts, entry, 2).unwrap()), LATIAS);
            }
            for &entry in &roamer.genders {
                assert_eq!(read_u16(&rom.bytes, script_position(&scripts, entry, 2).unwrap()), 1, "female");
            }
        }
    }

    #[test]
    fn diamond_gets_cresselia_as_a_constant_and_new_roamers() {
        let info = lookup_rom("ADAE", 5).unwrap();
        let function = info.roamer_function.unwrap();
        let mut arm9 = vec![0u8; function + 0x200];
        arm9[function + 42..function + 46].copy_from_slice(&[0x7A, 0x27, 0xBF, 0x00]); // mov r7, #0x7A; lsl r7, #2
        write_u16(&mut arm9, info.roamers[0].code[0], 481); // Mesprit
        let mut rom = rom(info, arm9);
        randomize_roamers(&mut rom, info, &SpeciesPool::uniform(vec![LATIAS]), &mut StdRng::seed_from_u64(1)).unwrap();

        let (arm9, _) = rom.view().arm9().unwrap();
        assert_eq!(&arm9[function + 42..function + 46], &[0x32, 0x4F, 0, 0]);
        for roamer in &info.roamers {
            assert!(roamer.code.iter().all(|&o| read_u16(&arm9, o) == LATIAS));
        }
        check_scripts(&rom, info);
    }

    #[test]
    fn platinum_grows_its_arm9_for_the_patch_and_gets_new_roamers() {
        let info = lookup_rom("CPUE", 0).unwrap();
        const RAM: u32 = 0x0200_0000;
        // the old DTCM part starts at 0x1023A0, so the grown ITCM part holds the patch (0x1023F8..0x102528)
        let space = 0x1023A0;
        let mut arm9 = vec![0u8; space + 0x40];
        arm9[0x100..0x100 + info.tcm_prefix.len()].copy_from_slice(&info.tcm_prefix);
        let pointers = 0x100 + info.tcm_prefix.len();
        write_u32(&mut arm9, pointers, RAM + space as u32 + 0x20); // copy table after the DTCM part
        write_u32(&mut arm9, pointers + 4, RAM + space as u32 + 0x40); // the ARM9 end
        write_u32(&mut arm9, pointers + 8, RAM + space as u32 - 0x400); // ITCM part of 0x400 bytes
        write_u32(&mut arm9, space + 0x24, 0x400);
        let old_len = arm9.len();
        let mut rom = rom(info, arm9);
        randomize_roamers(&mut rom, info, &SpeciesPool::uniform(vec![LATIAS]), &mut StdRng::seed_from_u64(1)).unwrap();

        let (arm9, _) = rom.view().arm9().unwrap();
        assert_eq!(arm9.len(), old_len + info.arm9_extension);
        assert_eq!(read_u32(&arm9, space + 0x20 + info.arm9_extension + 4), 0x400 + info.arm9_extension as u32);
        for roamer in &info.roamers {
            assert!(roamer.code.iter().all(|&o| read_u16(&arm9, o) == LATIAS));
        }
        check_scripts(&rom, info);
    }
}
