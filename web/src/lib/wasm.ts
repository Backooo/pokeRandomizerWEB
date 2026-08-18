import init, { randomize_rom, rom_hash, rom_info } from "../pkg/core";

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

export async function randomizeRom(bytes: Uint8Array, seed: bigint): Promise<Uint8Array> {
  await ensureInit();
  return randomize_rom(bytes, seed);
}
