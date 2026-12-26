import init, { Options, RomBatch, edit_save, randomize_rom, read_save, rom_info } from "../pkg/core";

const UNKNOWN_ROM_NAME = "Unknown ROM";

let readyPromise: Promise<void> | null = null;

function ensureInit(): Promise<void> {
  if (!readyPromise) {
    readyPromise = init().then(() => undefined);
  }
  return readyPromise;
}

export interface RomDetection {
  name: string;
  supported: boolean;
}

export async function detectRom(bytes: Uint8Array): Promise<RomDetection> {
  await ensureInit();
  const name = rom_info(bytes);
  return { name, supported: name !== UNKNOWN_ROM_NAME };
}

export interface RandomizeOptions {
  wildPokemon: boolean;
  starters: boolean;
  staticEncounters: boolean;
  trainers: boolean;
  banLegendaries: boolean;
  similarStrength: boolean;
  uniqueWild: boolean;
  legendarySwaps: boolean;
  rareCandies: boolean;
  spoilerLog: boolean;
  bpsPatches: boolean;
}

// the wasm side takes ownership of Options, so every call needs a fresh one
function toWasmOptions(options: RandomizeOptions): Options {
  const wasmOptions = new Options();
  wasmOptions.randomize_wild_pokemon = options.wildPokemon;
  wasmOptions.randomize_starter = options.starters;
  wasmOptions.randomize_static_encounters = options.staticEncounters;
  wasmOptions.randomize_trainer_battles = options.trainers;
  wasmOptions.ban_legendaries = options.banLegendaries;
  wasmOptions.similar_strength = options.similarStrength;
  wasmOptions.unique_wild_pokemon = options.uniqueWild;
  wasmOptions.legendaries_stay_legendary = options.legendarySwaps;
  wasmOptions.rare_candies_in_pc = options.rareCandies;
  wasmOptions.spoiler_log = options.spoilerLog;
  wasmOptions.bps_patches = options.bpsPatches;
  return wasmOptions;
}

export async function randomizeRom(
  bytes: Uint8Array,
  seed: bigint,
  options: RandomizeOptions,
): Promise<Uint8Array> {
  await ensureInit();
  return randomize_rom(bytes, seed, toWasmOptions(options));
}

/** A save made before the starter choice, copied next to every ROM of a batch. */
export interface StartSave {
  bytes: Uint8Array;
  extension: string;
}

/**
 * A ZIP with `count` ROMs named `<baseName>-seed<seed>.<extension>` (seeds `firstSeed`, `firstSeed + 1`,
 * …), each with a copy of `save` named like it if given. Every piece goes straight into a Blob,
 * which the browser may keep on disk, so a big batch never sits in memory twice.
 */
export async function randomizeBatch(
  bytes: Uint8Array,
  firstSeed: bigint,
  count: number,
  options: RandomizeOptions,
  baseName: string,
  extension: string,
  save: StartSave | null,
  onProgress: (done: number) => void,
): Promise<Blob> {
  await ensureInit();
  const batch = new RomBatch(bytes, toWasmOptions(options));
  let zip = new Blob([]);
  try {
    for (let i = 0; i < count; i++) {
      const seed = firstSeed + BigInt(i);
      const name = `${baseName}-seed${seed}`;
      zip = new Blob([zip, batch.add_rom(`${name}.${extension}`, seed) as BlobPart]);
      if (save) zip = new Blob([zip, batch.add_file(`${name}.${save.extension}`, save.bytes) as BlobPart]);
      onProgress(i + 1);
      await new Promise((resolve) => setTimeout(resolve, 0)); // let the page show the progress
    }
  } catch (err) {
    batch.free();
    throw err;
  }
  return new Blob([zip, batch.finish() as BlobPart], { type: "application/zip" });
}

export interface SaveInfo {
  game: string;
  money: number;
  party: number;
  fainted: number;
}

/** Throws with a readable message if the file isn't a save the save tools can read. */
export async function inspectSave(bytes: Uint8Array): Promise<SaveInfo> {
  await ensureInit();
  const summary = read_save(bytes);
  const info = { game: summary.game, money: summary.money, party: summary.party, fainted: summary.fainted };
  summary.free();
  return info;
}

/**
 * The save with fainted party Pokémon moved to the PC, the money set (`null` keeps it) and/or
 * a stack of Rare Candies added (PC in Gen 1-3, the Bag's Medicine pocket in Gen 4-5).
 */
export async function editSave(
  bytes: Uint8Array,
  boxFainted: boolean,
  money: number | null,
  rareCandies: boolean,
): Promise<Uint8Array> {
  await ensureInit();
  return edit_save(bytes, boxFainted, money ?? undefined, rareCandies);
}

/** Largest batch for a ROM of this size: the ZIP stays under 1 GiB, and never more than 50 ROMs. */
export function maxRomCount(romBytes: number): number {
  return Math.max(1, Math.min(50, Math.floor(1024 ** 3 / Math.max(romBytes, 1))));
}
