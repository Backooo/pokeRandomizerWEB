//! Starter texts that name a starter's type (HGSS: "CHIKORITA, the Grass-type Pokémon"; Gen 5's
//! starter scene: "The Grass-type Pokémon"). UPR-FVX writes English sentences there; here only
//! the type word changes, taken from the game's own type list, so every language keeps its text.

use super::NdsView;
use super::text::{gen4_decrypt, gen5_decrypt, swap_word};
use crate::bytes::read_u16;

/// Personal data: the primary type is byte 6.
const PRIMARY_TYPE: usize = 6;
/// Gen 4 lists 18 types (with "???"), Gen 5 17.
const GEN4_TYPES: usize = 18;
const GEN5_TYPES: usize = 17;

/// Gives starter `i`'s texts (`places[i]` in `strings`) the new starter's primary type word.
/// The type list is the message file in `types_path` with one string per type whose words for
/// the old starters' types stand in their texts. Cosmetic: false when anything is missing.
#[allow(clippy::too_many_arguments)]
pub fn swap_starter_types(
    view: NdsView,
    stats_path: &str,
    types_path: &str,
    gen5: bool,
    old: [u16; 3],
    new: [u16; 3],
    strings: &mut [Vec<u16>],
    places: [&[usize]; 3],
) -> bool {
    (|| {
        let stats = view.narc_members(stats_path).ok()?;
        let primary = |species: u16| Some(*view.bytes.get(stats.get(species as usize)?.start + PRIMARY_TYPE)? as usize);
        let (mut old_types, mut new_types) = ([0; 3], [0; 3]);
        for i in 0..3 {
            (old_types[i], new_types[i]) = (primary(old[i])?, primary(new[i])?);
        }
        let (count, count_at) = if gen5 { (GEN5_TYPES, 2) } else { (GEN4_TYPES, 0) };
        let types = view.narc_members(types_path).ok()?.into_iter().find_map(|range| {
            let data = view.bytes.get(range)?;
            (data.len() >= 4 && read_u16(data, count_at) as usize == count).then_some(())?;
            let list = if gen5 { gen5_decrypt(data)?.strings } else { gen4_decrypt(data)?.strings };
            let names_its_type = |i: usize| {
                let text = strings.get(*places[i].first()?)?;
                Some(contains_word(text, list.get(old_types[i])?, gen5))
            };
            (0..3).all(|i| names_its_type(i) == Some(true)).then_some(list)
        })?;
        let mut changed = false;
        for i in 0..3 {
            let (from, to) = (types.get(old_types[i])?, types.get(new_types[i])?);
            for &place in places[i] {
                changed |= swap_word(strings.get_mut(place)?, from, to, gen5);
            }
        }
        Some(changed)
    })()
    .unwrap_or(false)
}

/// Whether `word` stands in `text` as a whole word, in any case.
fn contains_word(text: &[u16], word: &[u16], gen5: bool) -> bool {
    // dropping it changes the text only if it's there
    swap_word(&mut text.to_vec(), word, &[], gen5)
}
