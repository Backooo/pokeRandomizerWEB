import { useCallback, useEffect, useReducer, useRef } from "react";
import { detectRom, randomizeRom } from "../lib/wasm";
import type { RandomizeOptions } from "../lib/wasm";

export type Phase = "idle" | "reading" | "ready" | "randomizing" | "done" | "error";

interface State {
  phase: Phase;
  fileName: string | null;
  romName: string | null;
  romSupported: boolean;
  seed: string;
  options: RandomizeOptions;
  downloadUrl: string | null;
  downloadFileName: string | null;
  errorMessage: string | null;
}

type Action =
  | { type: "FILE_READ_START"; fileName: string }
  | { type: "ROM_DETECTED"; romName: string; supported: boolean }
  | { type: "FILE_FAILED"; message: string }
  | { type: "SEED_CHANGED"; seed: string }
  | { type: "OPTIONS_CHANGED"; options: RandomizeOptions }
  | { type: "RANDOMIZE_START" }
  | { type: "RANDOMIZE_SUCCESS"; downloadUrl: string; downloadFileName: string }
  | { type: "RANDOMIZE_FAILED"; message: string }
  | { type: "RESET" };

const MAX_SEED_DIGITS = 19; // safely inside u64::MAX (20 digits) for any 19-digit value
const MAX_ROM_BYTES = 32 * 1024 * 1024; // the largest GBA cartridge

// mirrors Options::new() on the Rust side
export const ALL_OPTIONS: RandomizeOptions = {
  wildPokemon: true,
  starters: true,
  staticEncounters: true,
  trainers: true,
  banLegendaries: false,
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
    downloadUrl: null,
    downloadFileName: null,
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
    case "RANDOMIZE_START":
      return { ...state, phase: "randomizing", errorMessage: null };
    case "RANDOMIZE_SUCCESS":
      return {
        ...state,
        phase: "done",
        downloadUrl: action.downloadUrl,
        downloadFileName: action.downloadFileName,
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
    async (seedStr: string, options: RandomizeOptions) => {
      const bytes = romBytesRef.current;
      if (!bytes) return;

      dispatch({ type: "RANDOMIZE_START" });
      try {
        const result = await randomizeRom(bytes, BigInt(seedStr), options);
        const blob = new Blob([result.buffer as ArrayBuffer], { type: "application/octet-stream" });

        revokeLastUrl();
        const url = URL.createObjectURL(blob);
        lastUrlRef.current = url;

        dispatch({
          type: "RANDOMIZE_SUCCESS",
          downloadUrl: url,
          downloadFileName: `${baseFileNameRef.current}-seed${seedStr}.gba`,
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
    return performRandomize(seed, state.options);
  }, [performRandomize, state.options]);

  // an empty seed field gets a fresh, visible seed, so the result can always be reproduced
  const runRandomize = useCallback(
    () => (state.seed ? performRandomize(state.seed, state.options) : randomizeWithNewSeed()),
    [performRandomize, randomizeWithNewSeed, state.seed, state.options],
  );

  const setOptions = useCallback((options: RandomizeOptions) => {
    dispatch({ type: "OPTIONS_CHANGED", options });
  }, []);

  const reset = useCallback(() => {
    revokeLastUrl();
    romBytesRef.current = null;
    dispatch({ type: "RESET" });
  }, [revokeLastUrl]);

  return {
    state,
    loadFile,
    setSeed,
    shuffleSeed,
    setOptions,
    runRandomize,
    randomizeWithNewSeed,
    reset,
  };
}
