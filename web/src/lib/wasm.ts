import init, { Options, randomize_rom, randomize_rom_batch, rom_info } from "../pkg/core";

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
  rareCandies: boolean;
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
  wasmOptions.rare_candies_in_pc = options.rareCandies;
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

/** A ZIP with `count` ROMs (seeds `firstSeed`, `firstSeed + 1`, …), each with a copy of `save` if given. */
export async function randomizeBatch(
  bytes: Uint8Array,
  firstSeed: bigint,
  count: number,
  options: RandomizeOptions,
  baseName: string,
  save: Uint8Array | null,
): Promise<Uint8Array> {
  await ensureInit();
  return randomize_rom_batch(bytes, firstSeed, count, toWasmOptions(options), baseName, save ?? undefined);
}
