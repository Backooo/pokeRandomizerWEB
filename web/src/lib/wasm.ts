import init, { Options, randomize_rom, rom_hash, rom_info } from "../pkg/core";

const UNKNOWN_ROM_NAME = "Unknown ROM";

let readyPromise: Promise<void> | null = null;

function ensureInit(): Promise<void> {
  if (!readyPromise) {
    readyPromise = init().then(() => undefined);
  }
  return readyPromise;
}

export interface RomDetection {
  hash: number;
  name: string;
  supported: boolean;
}

export async function detectRom(bytes: Uint8Array): Promise<RomDetection> {
  await ensureInit();
  const hash = rom_hash(bytes);
  const name = rom_info(bytes);
  return { hash, name, supported: name !== UNKNOWN_ROM_NAME };
}

export interface RandomizeOptions {
  wildPokemon: boolean;
  starters: boolean;
  staticEncounters: boolean;
  trainers: boolean;
  banLegendaries: boolean;
  rareCandies: boolean;
}

export async function randomizeRom(
  bytes: Uint8Array,
  seed: bigint,
  options: RandomizeOptions,
): Promise<Uint8Array> {
  await ensureInit();
  // randomize_rom takes ownership of the wasm-side Options, so build a fresh one per call
  const wasmOptions = new Options();
  wasmOptions.randomize_wild_pokemon = options.wildPokemon;
  wasmOptions.randomize_starter = options.starters;
  wasmOptions.randomize_static_encounters = options.staticEncounters;
  wasmOptions.randomize_trainer_battles = options.trainers;
  wasmOptions.ban_legendaries = options.banLegendaries;
  wasmOptions.rare_candies_in_pc = options.rareCandies;
  return randomize_rom(bytes, seed, wasmOptions);
}
