//! The spoiler log for Gen 4 and Gen 5: each generation gathers names and teams from its ROM
//! (`gen4/spoiler_log.rs`, `gen5/spoiler_log.rs`), this writes them like the other logs.

use std::collections::HashMap;
use std::fmt::Write;

/// Where an encounter table belongs: a member of the wild encounter NARC (named through the
/// map headers that use it), a map (HGSS headbutt trees), or no single map.
#[derive(Clone, Copy, PartialEq)]
pub enum Place {
    WildSet(usize),
    Map(usize),
    Elsewhere,
}

pub type Area = crate::tables::Area<Place>;

/// A trainer's class and name, then (species, level) per Pokémon.
pub type Trainer = (String, Vec<(u16, u16)>);

pub struct Log<'a> {
    pub title: &'a str,
    /// Species names by National Dex number.
    pub species: Vec<String>,
    pub wild_sets: HashMap<usize, String>,
    pub maps: Vec<String>,
    pub areas: Result<Vec<Area>, String>,
    pub starters: Vec<u16>,
    pub statics: Vec<(String, u16)>,
    pub trainers: Result<Vec<Trainer>, String>,
}

impl Log<'_> {
    fn species(&self, id: u16) -> String {
        self.species.get(id as usize).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| format!("#{id}"))
    }

    fn place(&self, place: Place) -> String {
        let name = match place {
            Place::WildSet(set) => self.wild_sets.get(&set).cloned(),
            Place::Map(map) => self.maps.get(map).cloned(),
            Place::Elsewhere => Some("Special encounters".to_string()),
        };
        name.filter(|n| !n.is_empty()).unwrap_or_else(|| match place {
            Place::WildSet(set) => format!("Encounter set {set}"),
            Place::Map(map) => format!("Map {map}"),
            Place::Elsewhere => unreachable!(),
        })
    }

    pub fn write(&self, rom: &[u8]) -> String {
        let mut log = String::new();
        // writing into a String can't fail
        let _ = writeln!(log, "{}\n", self.title);
        let starters: Vec<String> = self.starters.iter().map(|&s| self.species(s)).collect();
        let _ = writeln!(log, "STARTERS\n  {}\n", starters.join(", "));

        let _ = writeln!(log, "WILD POKÉMON");
        match &self.areas {
            Ok(areas) => {
                let mut headings: Vec<String> = Vec::new();
                let mut last = None;
                for area in areas {
                    if last != Some(area.place) {
                        last = Some(area.place);
                        let name = self.place(area.place);
                        let floors = headings.iter().filter(|seen| **seen == name).count();
                        headings.push(name.clone());
                        // caves and buildings list several maps under one name
                        let _ = if floors > 0 { writeln!(log, "{} ({})", name, floors + 1) } else { writeln!(log, "{}", name) };
                    }
                    let _ = writeln!(log, "  {}: {}", area.label, area.summarize(rom, |s| self.species(s)));
                }
            }
            Err(e) => {
                let _ = writeln!(log, "  (not readable: {e})");
            }
        }

        let _ = writeln!(log, "\nSTATIC ENCOUNTERS");
        for (name, species) in &self.statics {
            let _ = writeln!(log, "  {}: {}", name, self.species(*species));
        }

        let _ = writeln!(log, "\nTRAINERS");
        match &self.trainers {
            Ok(trainers) => {
                for (name, team) in trainers {
                    let team: Vec<String> = team.iter().map(|&(species, level)| format!("{} Lv{}", self.species(species), level)).collect();
                    let _ = writeln!(log, "  {}: {}", name, team.join(", "));
                }
            }
            Err(e) => {
                let _ = writeln!(log, "  (not readable: {e})");
            }
        }
        log
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables::{Kind, Slot, Table, Width};

    #[test]
    fn areas_of_one_place_share_a_heading_and_repeated_names_are_numbered() {
        let rom = [25u8, 0, 5, 16, 0];
        let area = |place, label: &str| Area {
            table: Table { banned: Vec::new(), kind: Kind::Grass, slots: vec![Slot { offset: 0, width: Width::U16 }] },
            place,
            label: label.to_string(),
            levels: vec![(2, 3)],
            rates: &[],
        };
        let log = Log {
            title: "test",
            species: (0..=25).map(|i| if i == 25 { "PIKACHU".to_string() } else { String::new() }).collect(),
            wild_sets: HashMap::from([(0, "CAVE".to_string()), (1, "CAVE".to_string())]),
            maps: Vec::new(),
            areas: Ok(vec![area(Place::WildSet(0), "Grass"), area(Place::WildSet(0), "Surfing"), area(Place::WildSet(1), "Grass"), area(Place::Map(7), "Headbutt")]),
            starters: vec![25, 1],
            statics: vec![("Dialga".to_string(), 25)],
            trainers: Err("broken".to_string()),
        }
        .write(&rom);
        assert!(log.contains("STARTERS\n  PIKACHU, #1\n"), "{log}");
        assert!(log.contains("CAVE\n  Grass: PIKACHU Lv5-16\n  Surfing: PIKACHU Lv5-16\nCAVE (2)\n  Grass"), "{log}");
        assert!(log.contains("Map 7\n  Headbutt"), "{log}");
        assert!(log.contains("Dialga: PIKACHU") && log.contains("(not readable: broken)"), "{log}");
    }
}
