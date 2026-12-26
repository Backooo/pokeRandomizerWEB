// node edit_save.mjs <save> [out] [box] [money=N] [candies]: prints what the save tools read and,
// with out, writes the save edited the way the page's save tools would.
import { readFileSync, writeFileSync } from "node:fs";

const pkg = new URL("../../web/src/pkg/", import.meta.url);
const core = await import(new URL("core.js", pkg).href);
core.initSync({ module: readFileSync(new URL("core_bg.wasm", pkg)) });

const [save, out, ...edits] = process.argv.slice(2);
const show = (bytes) => {
  const s = core.read_save(bytes);
  console.log(`${s.game}: money ${s.money}, party ${s.party}, fainted ${s.fainted}`);
};
const bytes = new Uint8Array(readFileSync(save));
show(bytes);
if (out) {
  const money = edits.find((e) => e.startsWith("money="))?.slice(6);
  const edited = core.edit_save(bytes, edits.includes("box"), money === undefined ? undefined : Number(money), edits.includes("candies"));
  writeFileSync(out, edited);
  show(edited);
}
