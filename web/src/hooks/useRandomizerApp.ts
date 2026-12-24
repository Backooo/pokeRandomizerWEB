import { useCallback, useEffect, useReducer, useRef } from "react";
import { detectRom, randomizeBatch, randomizeRom } from "../lib/wasm";
import type { RandomizeOptions } from "../lib/wasm";

export type Phase = "idle" | "reading" | "ready" | "randomizing" | "done" | "error";

interface State {
  phase: Phase;
  fileName: string | null;
  romName: string | null;
  romSupported: boolean;
  seed: string;
  options: RandomizeOptions;
  romCount: number;
  saveFileName: string | null;
  downloadUrl: string | null;
  downloadFileName: string | null;
  resultSeeds: string | null;
  errorMessage: string | null;
}

type Action =
  | { type: "FILE_READ_START"; fileName: string }
  | { type: "ROM_DETECTED"; romName: string; supported: boolean }
  | { type: "FILE_FAILED"; message: string }
  | { type: "SEED_CHANGED"; seed: string }
  | { type: "OPTIONS_CHANGED"; options: RandomizeOptions }
  | { type: "COUNT_CHANGED"; count: number }
  | { type: "SAVE_CHANGED"; fileName: string | null }
  | { type: "SAVE_FAILED"; message: string }
  | { type: "RANDOMIZE_START" }
  | { type: "RANDOMIZE_SUCCESS"; downloadUrl: string; downloadFileName: string; seeds: string }
  | { type: "RANDOMIZE_FAILED"; message: string }
  | { type: "RESET" };

const MAX_SEED_DIGITS = 19; // safely inside u64::MAX (20 digits) for any 19-digit value
const MAX_ROM_BYTES = 32 * 1024 * 1024; // the largest GBA cartridge
// Gen 3 saves are 128 KB; emulators such as mGBA append a few bytes of clock data
const MAX_SAVE_BYTES = 256 * 1024;
export const MAX_ROM_COUNT = 10; // mirrors MAX_BATCH_ROMS on the Rust side

// mirrors Options::new() on the Rust side
export const ALL_OPTIONS: RandomizeOptions = {
  wildPokemon: true,
  starters: true,
  staticEncounters: true,
  trainers: true,
  banLegendaries: false,
  similarStrength: false,
  rareCandies: false,
};

function randomSeed(): string {
  return Math.floor(Math.random() * 1_000_000_000).toString();
}

function freshState(): State {
  return {
    phase: "idle",
    fileName: null,
    romName: null,
    romSupported: false,
    seed: randomSeed(),
    options: ALL_OPTIONS,
    romCount: 1,
    saveFileName: null,
    downloadUrl: null,
    downloadFileName: null,
    resultSeeds: null,
    errorMessage: null,
  };
}

function reducer(state: State, action: Action): State {
  switch (action.type) {
    case "FILE_READ_START":
      return {
        ...freshState(),
        seed: state.seed,
        options: state.options,
        romCount: state.romCount,
        phase: "reading",
        fileName: action.fileName,
      };
    case "ROM_DETECTED":
      return { ...state, phase: "ready", romName: action.romName, romSupported: action.supported };
    case "FILE_FAILED":
      return { ...state, phase: "error", errorMessage: action.message };
    case "SEED_CHANGED":
      return { ...state, seed: action.seed };
    case "OPTIONS_CHANGED":
      return { ...state, options: action.options };
    case "COUNT_CHANGED":
      return { ...state, romCount: action.count };
    case "SAVE_CHANGED":
      return { ...state, saveFileName: action.fileName, errorMessage: null };
    case "SAVE_FAILED":
      return { ...state, saveFileName: null, errorMessage: action.message };
    case "RANDOMIZE_START":
      return { ...state, phase: "randomizing", errorMessage: null };
    case "RANDOMIZE_SUCCESS":
      return {
        ...state,
        phase: "done",
        downloadUrl: action.downloadUrl,
        downloadFileName: action.downloadFileName,
        resultSeeds: action.seeds,
      };
    case "RANDOMIZE_FAILED":
      return { ...state, phase: "ready", errorMessage: action.message };
    case "RESET":
      return freshState();
    default:
      return state;
  }
}

function describeError(err: unknown): string {
  if (err instanceof Error) return err.message;
  if (typeof err === "string") return err;
  return "Something went wrong while talking to the randomizer.";
}

export function useRandomizerApp() {
  const [state, dispatch] = useReducer(reducer, undefined, freshState);
  const romBytesRef = useRef<Uint8Array | null>(null);
  const saveBytesRef = useRef<Uint8Array | null>(null);
  const baseFileNameRef = useRef<string>("rom");
  const lastUrlRef = useRef<string | null>(null);

  const revokeLastUrl = useCallback(() => {
    if (lastUrlRef.current) {
      URL.revokeObjectURL(lastUrlRef.current);
      lastUrlRef.current = null;
    }
  }, []);

  useEffect(() => revokeLastUrl, [revokeLastUrl]);

  const loadFile = useCallback(
    async (file: File) => {
      revokeLastUrl();
      saveBytesRef.current = null; // a save belongs to one game version
      dispatch({ type: "FILE_READ_START", fileName: file.name });
      baseFileNameRef.current = file.name.replace(/\.[^./]+$/, "") || "rom";

      try {
        if (file.size > MAX_ROM_BYTES) throw new Error("This file is too big to be a GBA ROM (max 32 MB).");
        const buffer = await file.arrayBuffer();
        const bytes = new Uint8Array(buffer);
        romBytesRef.current = bytes;
        const detection = await detectRom(bytes);
        dispatch({ type: "ROM_DETECTED", romName: detection.name, supported: detection.supported });
      } catch (err) {
        dispatch({ type: "FILE_FAILED", message: describeError(err) });
      }
    },
    [revokeLastUrl],
  );

  const setSeed = useCallback((raw: string) => {
    const digitsOnly = raw.replace(/[^0-9]/g, "").slice(0, MAX_SEED_DIGITS);
    dispatch({ type: "SEED_CHANGED", seed: digitsOnly });
  }, []);

  const shuffleSeed = useCallback(() => {
    dispatch({ type: "SEED_CHANGED", seed: randomSeed() });
  }, []);

  // Shared by both "Randomize" (uses the visible seed) and "Try a new seed"
  // (generates + applies a seed and randomizes with it in one step) so neither
  // path risks reading a stale `state.seed` from a closure.
  const performRandomize = useCallback(
    async (seedStr: string, options: RandomizeOptions, count: number) => {
      const bytes = romBytesRef.current;
      if (!bytes) return;

      dispatch({ type: "RANDOMIZE_START" });
      try {
        const base = baseFileNameRef.current;
        const save = saveBytesRef.current;
        const firstSeed = BigInt(seedStr);
        const lastSeed = (firstSeed + BigInt(count - 1)).toString();
        // one ROM without a save stays a plain .gba; everything else needs a ZIP
        const zipped = count > 1 || save !== null;
        const result = zipped
          ? await randomizeBatch(bytes, firstSeed, count, options, base, save)
          : await randomizeRom(bytes, firstSeed, options);
        const blob = new Blob([result.buffer as ArrayBuffer], {
          type: zipped ? "application/zip" : "application/octet-stream",
        });

        revokeLastUrl();
        const url = URL.createObjectURL(blob);
        lastUrlRef.current = url;

        const seeds = count > 1 ? `${seedStr}–${lastSeed}` : seedStr;
        const fileName = count > 1 ? `${base}-seeds${seedStr}-${lastSeed}` : `${base}-seed${seedStr}`;
        dispatch({
          type: "RANDOMIZE_SUCCESS",
          downloadUrl: url,
          downloadFileName: `${fileName}.${zipped ? "zip" : "gba"}`,
          seeds,
        });
      } catch (err) {
        dispatch({ type: "RANDOMIZE_FAILED", message: describeError(err) });
      }
    },
    [revokeLastUrl],
  );

  const randomizeWithNewSeed = useCallback(() => {
    const seed = randomSeed();
    dispatch({ type: "SEED_CHANGED", seed });
    return performRandomize(seed, state.options, state.romCount);
  }, [performRandomize, state.options, state.romCount]);

  // an empty seed field gets a fresh, visible seed, so the result can always be reproduced
  const runRandomize = useCallback(
    () => (state.seed ? performRandomize(state.seed, state.options, state.romCount) : randomizeWithNewSeed()),
    [performRandomize, randomizeWithNewSeed, state.seed, state.options, state.romCount],
  );

  const setOptions = useCallback((options: RandomizeOptions) => {
    dispatch({ type: "OPTIONS_CHANGED", options });
  }, []);

  const setRomCount = useCallback((count: number) => {
    dispatch({ type: "COUNT_CHANGED", count: Math.min(Math.max(Math.trunc(count), 1), MAX_ROM_COUNT) });
  }, []);

  // `null` removes the start save
  const loadSave = useCallback(async (file: File | null) => {
    saveBytesRef.current = null;
    if (!file) {
      dispatch({ type: "SAVE_CHANGED", fileName: null });
      return;
    }
    if (file.size > MAX_SAVE_BYTES) {
      dispatch({ type: "SAVE_FAILED", message: "This file is too big to be a Gen 3 save (max 256 KB)." });
      return;
    }
    try {
      saveBytesRef.current = new Uint8Array(await file.arrayBuffer());
      dispatch({ type: "SAVE_CHANGED", fileName: file.name });
    } catch (err) {
      dispatch({ type: "SAVE_FAILED", message: describeError(err) });
    }
  }, []);

  const reset = useCallback(() => {
    revokeLastUrl();
    romBytesRef.current = null;
    saveBytesRef.current = null;
    dispatch({ type: "RESET" });
  }, [revokeLastUrl]);

  return {
    state,
    loadFile,
    setSeed,
    shuffleSeed,
    setOptions,
    setRomCount,
    loadSave,
    runRandomize,
    randomizeWithNewSeed,
    reset,
  };
}
