//! Roaming Pokémon: Thundurus and Tornadus in Black/White. Their species are constants in the
//! roamer overlay; UPR-FVX's patch first gives Thundurus a constant of its own.

use rand::rngs::StdRng;

use super::POKEMON_COUNT;
use crate::bytes::{read_u16, write_u16, write_u32};
use crate::nds::NdsRom;
use crate::nds::pokemon::script_position;
use crate::rom_registry::gen5::Gen5RomInfo;
use crate::species_pool::SpeciesPool;

const THUNDURUS: u32 = 642;

pub fn randomize_roamers(nds: &mut NdsRom, info: &Gen5RomInfo, pool: &SpeciesPool, rng: &mut StdRng) -> Result<(), String> {
    let (Some(first), Some(overlay_number), Some(function)) =
        (info.roamers.first().map(|roamer| roamer.code[0]), info.roamer_overlay, info.roamer_flag_function)
    else {
        return Ok(());
    };
    let mut overlay = nds.view().overlay(overlay_number)?;
    let ends = info.roamers.iter().flat_map(|roamer| roamer.code.iter().map(|&offset| offset + 2));
    if ends.chain([function + 24]).any(|end| end > overlay.len()) {
        return Err("The roamer code lies outside its overlay.".into());
    }
    // unpatched, Thundurus's place holds the instruction "mov r0, #2" (0x2002)
    if read_u16(&overlay, first) > POKEMON_COUNT {
        // the function returns 0 for Thundurus, 1 for Tornadus, 2 for anything else (never used)
        overlay[function + 10] = 0x00; // bne to the return, past the default case
        write_u32(&mut overlay, function + 20, THUNDURUS); // where the default case was
        overlay[function + 6..function + 8].copy_from_slice(&[0x03, 0x49]); // ldr r1, Thundurus
    }
    let scripts = nds.view().narc_members(info.file("Scripts")?)?;
    for roamer in &info.roamers {
        let species = pool.pick(read_u16(&overlay, roamer.code[0]), rng);
        for &offset in &roamer.code {
            write_u16(&mut overlay, offset, species);
        }
        for &entry in &roamer.scripts {
            if let Some(position) = script_position(&scripts, entry, 2) {
                write_u16(&mut nds.bytes, position, species);
            }
        }
    }
    nds.write_overlay(overlay_number, &overlay)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    use crate::nds::{narc, test_rom::Builder};
    use crate::rom_registry::gen5::lookup_rom;

    #[test]
    fn black_gets_a_thundurus_constant_and_new_roamers_in_overlay_and_scripts() {
        let info = lookup_rom("IRBO", 0).unwrap(); // Black (U)
        let (overlay_number, function) = (info.roamer_overlay.unwrap(), info.roamer_flag_function.unwrap());
        let mut overlay = vec![0u8; 0x9800];
        write_u16(&mut overlay, function + 20, 0x2002); // mov r0, #2
        write_u16(&mut overlay, info.roamers[1].code[0], 641); // Tornadus
        let mut builder = Builder::new();
        builder.overlays = (0..=overlay_number).map(|_| (vec![0u8; 8], false)).collect();
        builder.overlays[overlay_number as usize] = (overlay, true);
        builder.files.push((info.file("Scripts").unwrap().into(), narc::build(&vec![vec![0u8; 0x600]; 675])));
        let mut rom = NdsRom::new(builder.build()).unwrap();

        randomize_roamers(&mut rom, info, &SpeciesPool::uniform(vec![25]), &mut StdRng::seed_from_u64(1)).unwrap();
        let overlay = rom.view().overlay(overlay_number).unwrap();
        assert_eq!((overlay[function + 6], overlay[function + 7], overlay[function + 10]), (0x03, 0x49, 0x00));
        let scripts = rom.view().narc_members(info.file("Scripts").unwrap()).unwrap();
        for roamer in &info.roamers {
            assert!(roamer.code.iter().all(|&o| read_u16(&overlay, o) == 25));
            assert!(roamer.scripts.iter().all(|&e| read_u16(&rom.bytes, script_position(&scripts, e, 2).unwrap()) == 25));
        }
    }
}
