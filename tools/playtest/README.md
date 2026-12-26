# Playtest scripts

The scripts behind the emulator checks in `CLAUDE.md` section 6. They play randomized ROMs
headless, read the game's RAM and take screenshots, so a check can be run again after a change.
They are working tools, not a test suite: each run is a chain of steps, and each step loads the
emulator state the step before it saved.

## Setup

- Python 3.12 or later: `pip install -r tools/playtest/requirements.txt` (PyBoy, py-desmume,
  libretro.py, Pillow, NumPy). If pip finds no wheel of PyBoy or py-desmume for your Python
  version, take one from the project's GitHub releases.
- GBA only: the mGBA libretro core. Download `mgba_libretro` for your system from the libretro
  buildbot (`https://buildbot.libretro.com/nightly/`, e.g. `windows/x86_64/latest/mgba_libretro.dll.zip`)
  and put it next to `gba/gba.py`, or set `MGBA_CORE` to its path.
- Node and the WASM build (`npm run build` in `web/`) for the two Node helpers.

RAM addresses are constants in the scripts, taken from pret's symbol files (`pokered.sym`,
`pokecrystal.sym`, `pokeemerald.sym`, ...); the scripts don't need those files.

## Work folder

Run everything from `roms/playtest/` (inside the git-ignored `roms/`), so ROMs, states and
screenshots stay out of the repo:

```sh
mkdir -p roms/playtest && cd roms/playtest
node ../../tools/playtest/make_rom.mjs "../Pokemon - Red Version (USA, Europe).gb" 1 red-seed1.gb
python ../../tools/playtest/gb/red.py boot
python ../../tools/playtest/gb/red.py names
```

`make_rom.mjs` randomizes with the same WASM module the page uses (default options plus Rare
Candies). The scripts expect these file names:

| Script | ROM |
|---|---|
| `gb/red.py`, `gb/yellow.py` | `red-seed1.gb`, `yellow-seed1.gb` |
| `gb/crystal.py`, `gb/gold.py`, `gb/unown.py` | `crystal-seed1.gbc`, `gold-seed1.gbc` |
| `gba/fr.py`, `gba/frball.py` (default) | `fr-seed1.gba`; the other GBA scripts take the ROM as an argument |
| `ds/play.py` (`dp`, `pt`, `hg`) | `Diamond_Version-seed1.nds`, `Platinum_Version-seed1.nds`, `HeartGold_Version-seed1.nds` |
| `ds/dproute.py`, `ds/ptroute.py`, `ds/hgroute.py`, `ds/black.py` | the same, and `Black-seed1.nds` |

## Runs

**Game Boy** (`gb/`, PyBoy). `red.py` and `yellow.py` take these steps in order: `boot names pc
leave outside oak lab ball take rival rival2 battle fight route1 route1b route1c wild`;
`crystal.py` and `gold.py`: `boot menu new clock intro name downstairs mom out out2 lab lab2 elm
elm2 ball take leave nick west wild`. They print the starter, the rival's team and the wild
Pokémon to compare with the spoiler log. `makesave` writes a real save after the run, `continue
<save>` loads one. `unown.py` fills Crystal's Route 29 grass with Unown with and without the
Unown patch. `candycheck.py <rom> <save> <PC item count address>` loads a save and prints the PC
items.

**GBA** (`gba/`, mGBA through libretro.py). `fr.py <state-in|-> <state-out> "keys"` and
`g3.py <game> <rom> <state-in|-> <state-out> "keys"` press key groups (`a*5`, `w60` waits frames,
`walk:UUL` walks) and save a state plus `strip.png`; that is how the RSE intros were played.
`frlg_flow.py` plays FireRed/LeafGreen from boot to Oak's balls, `frball.py` picks one,
`frlg_after.py` takes it through the rival battle to Route 1. `rs_lab.py` goes from Birch's
battle to the Route 101 grass, `g3wild.py` logs wild encounters there. `mew.py` and `g3mew.py`
turn party slot 0 into a Mew in battle (the obedience check), `frunown.py` puts Unown into
vanilla FireRed's Route 1 grass, `emcandy.py <rom> <save>` loads a save and prints the PC items.

**DS** (`ds/`, py-desmume). `play.py <rom|dp|pt|hg> <state-in|-> <state-out> "keys" [top|both]`
presses key groups (`a*5`, `w60`, `t100/150` touches, `hup/40` holds a direction,
`export:<file>` / `import:<file>` write or load the game's save) and saves a state plus
`strip.png`; the intros and the save tool round trips were played with it. `dproute.py`,
`ptroute.py` and `hgroute.py <state-in> <state-out> <phase>` walk from the player's house to the
starter scene and the first rival battle; `black.py` plays Black's intro. `peek.py <rom> <state>
<png>` screenshots a state.

`edit_save.mjs <save> [out] [box] [money=N] [candies]` reads a save the way the page's save tools
do and writes an edited copy, for loading into an emulator.
