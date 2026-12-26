import { useRef, useState } from "react";
import { editSave, inspectSave } from "../lib/wasm";
import type { SaveInfo } from "../lib/wasm";
import { ErrorBanner } from "./ErrorBanner";
import "./SaveTools.css";

const MAX_SAVE_BYTES = 1024 * 1024; // Game Boy saves are 32 KB, Gen 3 saves 128 KB, plus emulator extras
const MAX_MONEY = 999_999;

interface LoadedSave {
  name: string;
  bytes: Uint8Array;
  info: SaveInfo;
}

function describeError(err: unknown): string {
  if (err instanceof Error) return err.message;
  if (typeof err === "string") return err;
  return "Something went wrong while reading the save.";
}

function download(bytes: Uint8Array, fileName: string) {
  const url = URL.createObjectURL(new Blob([bytes as BlobPart], { type: "application/octet-stream" }));
  const link = document.createElement("a");
  link.href = url;
  link.download = fileName;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

/** Edits a Gen 1, 2 or 3 save from a run in progress, or a start save before it is used. */
export function SaveTools() {
  const inputRef = useRef<HTMLInputElement>(null);
  const [save, setSave] = useState<LoadedSave | null>(null);
  const [boxFainted, setBoxFainted] = useState(true);
  const [money, setMoney] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [done, setDone] = useState<string | null>(null);

  const load = async (file: File) => {
    setDone(null);
    try {
      if (file.size > MAX_SAVE_BYTES) throw new Error("This file is too big to be a Gen 1, 2 or 3 save.");
      const bytes = new Uint8Array(await file.arrayBuffer());
      setSave({ name: file.name, bytes, info: await inspectSave(bytes) });
      setMoney("");
      setError(null);
    } catch (err) {
      setSave(null);
      setError(describeError(err));
    }
  };

  const moneyValue = money === "" ? null : Math.min(Math.max(Math.trunc(Number(money)), 0), MAX_MONEY);
  const willBox = boxFainted && (save?.info.fainted ?? 0) > 0;
  const nothingToDo = !willBox && moneyValue === null;

  const apply = async () => {
    if (!save) return;
    try {
      const bytes = await editSave(save.bytes, willBox, moneyValue);
      // same file name, so the emulator picks the edited save up next to its ROM
      download(bytes, save.name);
      const info = await inspectSave(bytes);
      setSave({ ...save, bytes, info });
      setMoney("");
      setError(null);
      setDone(
        [willBox && `${save.info.fainted} moved to the PC`, moneyValue !== null && `money set to ${moneyValue.toLocaleString()}`]
          .filter(Boolean)
          .join(", "),
      );
    } catch (err) {
      setError(describeError(err));
    }
  };

  return (
    <section className="card savetools" aria-labelledby="savetools-title">
      <h2 id="savetools-title" className="savetools__title">
        Save tools
      </h2>
      <p className="savetools__intro">
        Drop the .sav of a Gen I, II or III run to move fainted Pokémon into the PC or to change the money. Gen I and II
        put them into the box that is active in the game. Edit your start save here to begin every run with more
        money. You get the edited save back under the same name; keep a backup.
      </p>

      <div className="savetools__row">
        <button type="button" className="savetools__button" onClick={() => inputRef.current?.click()}>
          {save ? "Choose another .sav" : "Choose a .sav file"}
        </button>
        <input
          ref={inputRef}
          type="file"
          accept=".sav"
          className="savetools__input"
          tabIndex={-1}
          aria-hidden="true"
          onChange={(event) => {
            const file = event.target.files?.[0];
            if (file) void load(file);
            event.target.value = "";
          }}
        />
        {save && (
          <span className="savetools__summary">
            {save.info.game} · {save.info.money.toLocaleString()} money · {save.info.party} in the party,{" "}
            {save.info.fainted} fainted
          </span>
        )}
      </div>

      {error && <ErrorBanner message={error} />}

      {save && (
        <div className="savetools__edit">
          <label className="savetools__check">
            <input
              type="checkbox"
              checked={boxFainted}
              disabled={save.info.fainted === 0}
              onChange={(event) => setBoxFainted(event.target.checked)}
            />
            Move fainted Pokémon to the PC
          </label>
          <label className="savetools__money">
            Money
            <input
              type="number"
              inputMode="numeric"
              min={0}
              max={MAX_MONEY}
              placeholder={String(save.info.money)}
              value={money}
              onChange={(event) => setMoney(event.target.value)}
            />
          </label>
          <button
            type="button"
            className="savetools__button savetools__button--primary"
            onClick={() => void apply()}
            disabled={nothingToDo}
          >
            Download edited save
          </button>
        </div>
      )}

      {done && <p className="savetools__done">Done: {done}.</p>}
    </section>
  );
}
