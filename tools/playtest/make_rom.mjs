// node make_rom.mjs <rom> <seed> <out>: randomizes with the WASM build the page uses (run
// `npm run build` in web/ first). Options: the defaults (wild, starters, statics, trainers) plus
// Rare Candies, as in the folder test.
import { readFileSync, writeFileSync } from "node:fs";

const pkg = new URL("../../web/src/pkg/", import.meta.url);
const core = await import(new URL("core.js", pkg).href);
core.initSync({ module: readFileSync(new URL("core_bg.wasm", pkg)) });

const [rom, seed, out] = process.argv.slice(2);
const bytes = new Uint8Array(readFileSync(rom));
console.log("detected:", core.rom_info(bytes));
const options = new core.Options();
options.rare_candies_in_pc = true;
writeFileSync(out, core.randomize_rom(bytes, BigInt(seed), options));
console.log("written:", out);
