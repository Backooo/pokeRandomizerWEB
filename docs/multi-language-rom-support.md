# Multi-language ROM support — research handoff

## Goal

Extend `KNOWN_ROMS` in [`core/src/rom_registry.rs`](../core/src/rom_registry.rs) to cover
all official Emerald language releases, not just Emerald (U). Emerald (U) already serves
as the reference implementation — match its shape exactly for every new entry.

## Scope

Add entries for:

- Emerald (F) — France
- Emerald (G) — Germany
- Emerald (S) — Spain
- Emerald (I) — Italy
- Emerald (J) — Japan

Source data: [`gen3_offsets.ini`](../gen3_offsets.ini), sections `[Emerald (F)]`, `[Emerald (G)]`,
`[Emerald (S)]`, `[Emerald (I)]`, `[Emerald (J)]`. Each section provides `WildPokemon`,
`StarterPokemon`, `CRC32`, and a full `StaticPokemon{}=...` list — everything needed to
build one `RomInfo` entry per language.

**Do not use `[Emerald (T-Eng)]`** (line ~3173 in the ini). It's a fan-translation patch of
the Japanese ROM, not an official release — it has no `CRC32` of its own and can't be
identified by our hash-based lookup. Skip it entirely.

Japanese Emerald is **not** `CopyFrom=Emerald (U)` — it has its own complete, independent
offset set (different text table, different code layout). Don't derive it from the U offsets;
read its own section fully.

## Conventions (established, do not deviate)

- **Const-only, no runtime `.ini` parsing.** All ROM data is compiled into the binary as
  `const` arrays. The `.ini` file is a research source, never read at runtime.
- **GBA pointer rule:** offsets that come from a *pointer table* (like `WildPokemon`) are
  stored in ROM as `0x08000000`-based pointers and need `- 0x08000000` to become a file
  offset (see `read_header` / `read_info` in `wild_encounters.rs`).
  Offsets from `StaticPokemon{}.Species` and `StarterPokemon` are already raw file offsets
  in the `.ini` — **no adjustment needed** for those.
- **Species range fix:** valid species IDs are `1..412` (or `1..387` for starters, which
  predate later Pokémon) — see `set_random` in `wild_encounters.rs` and
  `randomize_starters` in `starters.rs`. Keep new code consistent with whichever range the
  function it's in already uses.
- **English code comments only**, regardless of the source language's text in the `.ini`.
- **Levels are intentionally excluded.** Only species IDs are randomized; level offsets
  from the `.ini` (`StaticPokemon{}.Level=[...]`) are not modeled anywhere and should not
  be added.
- **Roaming Pokémon are out of scope.** `RoamingPokemon{}=...` entries in the `.ini`
  (Latios/Latias) are deliberately not part of `static_encounters` — different mechanic,
  not handled by this randomizer (yet).

## `RomInfo.name` convention

Not sourced from the `.ini` (its section headers use short codes like `Emerald (F)`).
Use the No-Intro-style dump filename convention, matching the existing Emerald (U) entry:

| Section | `name` value |
|---|---|
| Emerald (F) | `Pokemon - Emerald Version (France)` |
| Emerald (G) | `Pokemon - Emerald Version (Germany)` |
| Emerald (S) | `Pokemon - Emerald Version (Spain)` |
| Emerald (I) | `Pokemon - Emerald Version (Italy)` |
| Emerald (J) | `Pokemon - Emerald Version (Japan)` |

## CRC32 → hash key

`.ini` `CRC32=XXXXXXXX` values are the exact `u32` produced by `crc32fast::hash` over the
full ROM file — write them as `0x`-prefixed hex literals in `KNOWN_ROMS`, not decimal
(matches the Emerald (U) entry after cleanup).

## Reference shape (Emerald U, already done)

```rust
// starters.rs
StaticEncounter { name: "Lileep", species_offset: &[0x211A1C, 0x211A41, 0x211A44, 0x211AC6, 0x211AD4] },
// ... one entry per StaticPokemon{} line in the .ini section, name = the ini's trailing comment

// rom_registry.rs
(0x1F1C08FB, RomInfo {
    name: "Pokemon - Emerald Version (USA, Europe)",
    wild_pokemon_table_offset: 0x552D48,
    starter_pokemon_offset: 0x5B1DF8,
    static_encounters: STATIC_ENCOUNTERS,
}),
```

For each new language: build one `const` static-encounter array (name it e.g.
`STATIC_ENCOUNTERS_FR`, `STATIC_ENCOUNTERS_DE`, ...) in `starters.rs` from that section's
`StaticPokemon{}` lines, then add one `KNOWN_ROMS` tuple in `rom_registry.rs` referencing it.
