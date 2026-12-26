# pokeRandomizerWEB

A Pokémon ROM randomizer that runs in the browser, made for Nuzlocke runs. The randomizer is
written in Rust and compiled to WebAssembly; your ROM stays in the browser tab and is never
uploaded anywhere.

Version 0.2.0, beta.

## What it does

- **Randomizes** wild Pokémon (grass, water, fishing, Rock Smash, headbutt trees, swarms and the
  other special tables), starters, static encounters (legendaries, gifts, Game Corner prizes,
  roaming Pokémon) and trainer teams. Levels, moves and held items stay as they are.
- **Rules:** no legendaries, similar strength (replacements have about the same base stat
  total), unique wild Pokémon (no species on two routes until all have been used), legendaries
  only swap with legendaries.
- **Several ROMs at once:** up to 50 ROMs (fewer of the large DS ones) with consecutive seeds, in one
  ZIP, so the next run is ready when the current one ends.
- **Start save:** save right before you pick your starter and add that save to the download.
  Every ROM gets its own copy, and "Continue" starts the next run at the starter choice instead
  of the intro.
- **Rare Candies:** a stack in the starting PC (Gen I and III), or written into the start save
  (PC in Gen I to III, Bag in Gen IV and V).
- **Spoiler log** per ROM, and **BPS patches** instead of ROMs if you want to share a run.
- **Save tools** (Gen I to V): move fainted Pokémon from the party into the PC, set the money,
  add Rare Candies.

Randomized games get the fixes they need to stay playable, most of them taken from the Universal
Pokemon Randomizer: Mew and Deoxys obey in Emerald and FireRed/LeafGreen, FireRed/LeafGreen
evolve into later species without the National Dex, and the Unown and Distortion World cases that
would freeze the game are patched or avoided.

The same ROM, seed, options and app version always give the same result.

## Supported games

| Generation | Games |
|---|---|
| I | Red, Blue, Green, Yellow |
| II | Gold, Silver, Crystal |
| III | Ruby, Sapphire, Emerald, FireRed, LeafGreen |
| IV | Diamond, Pearl, Platinum, HeartGold, SoulSilver |
| V | Black, White, Black 2, White 2 |

Every language and revision listed in the Universal Pokemon Randomizer's offset files is
recognized. The English releases were checked in an emulator up to the starter (or booted, for
Pearl, SoulSilver, White and White 2); for every other release the page says it is untested.
Please [report problems](https://github.com/Backooo/pokeRandomizerWEB/issues).

Use only ROMs of games you own. The repository contains no ROMs.

## Building

You need stable Rust with the `wasm32-unknown-unknown` target, [wasm-pack](https://rustwasm.github.io/wasm-pack/)
and Node 22.

```sh
cd web
npm install
npm run dev     # builds the WebAssembly core, then starts the dev server
npm run build   # static site in web/dist
```

Tests:

```sh
cd core
cargo test --release                        # unit tests on synthetic data
cargo test --release -- --include-ignored   # also against the ROMs in roms/ (No-Intro file names)
```

The ROM tests take every ROM in `roms/`, check that randomizing is repeatable and leaves the ROM
detectable, and write spoiler logs to `roms/logs/`. The emulator scripts behind the in-game checks
are in [`tools/playtest`](tools/playtest/README.md). Notes on every generation's data structures
are in [`CLAUDE.md`](CLAUDE.md).

## Credits and license

The ROM offset data and character tables in `romentries/`, the patches in `core/patches/` and
much of the structure knowledge for every generation come from the
[Universal Pokemon Randomizer](https://github.com/Dabomstew/universal-pokemon-randomizer)
and its successors [UPR ZX](https://github.com/Ajarmar/universal-pokemon-randomizer-zx) and
[UPR FVX](https://github.com/upr-fvx/universal-pokemon-randomizer-fvx). Save file layouts for
Gen IV and V follow [PKHeX](https://github.com/kwsch/PKHeX); RAM addresses for the emulator
scripts come from the [pret](https://github.com/pret) disassemblies.

Licensed under the GNU General Public License v3.0 or later, see `LICENSE`.
