
pub struct TrainerHeader {
    pub poke_data_type: u8,
    pub num_pokemon: u8,
    pub pokemon_offset: usize,
}

pub fn read_trainer_header(rom: &[u8], offset: usize) -> TrainerHeader {
    let poke_data_type = rom[offset];
    //let num_pokemon = rom[]
    todo!()
}