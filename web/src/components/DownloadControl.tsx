import { useRef } from "react";
import { MAX_ROM_COUNT } from "../hooks/useRandomizerApp";
import "./DownloadControl.css";

interface DownloadControlProps {
  count: number;
  onCountChange: (count: number) => void;
  saveFileName: string | null;
  onSaveChange: (file: File | null) => void;
  disabled?: boolean;
}

const COUNTS = Array.from({ length: MAX_ROM_COUNT }, (_, i) => i + 1);

export function DownloadControl({ count, onCountChange, saveFileName, onSaveChange, disabled }: DownloadControlProps) {
  const inputRef = useRef<HTMLInputElement>(null);

  return (
    <div className="download">
      <div className="download__row">
        <div className="download__field">
          <label className="download__label" htmlFor="rom-count">
            ROMs
          </label>
          <select
            id="rom-count"
            className="download__control"
            value={count}
            onChange={(event) => onCountChange(Number(event.target.value))}
            disabled={disabled}
          >
            {COUNTS.map((n) => (
              <option key={n} value={n}>
                {n}
              </option>
            ))}
          </select>
        </div>

        <div className="download__field download__field--grow">
          <span className="download__label" id="save-label">
            Start save <span className="download__optional">optional</span>
          </span>
          <div className="download__save">
            {saveFileName ? (
              <>
                <span className="download__control download__file" title={saveFileName}>
                  {saveFileName}
                </span>
                <button
                  type="button"
                  className="download__button"
                  onClick={() => onSaveChange(null)}
                  disabled={disabled}
                  aria-label="Remove start save"
                >
                  Remove
                </button>
              </>
            ) : (
              <button
                type="button"
                className="download__control download__button download__button--pick"
                onClick={() => inputRef.current?.click()}
                disabled={disabled}
                aria-describedby="save-label"
              >
                Choose .sav file
              </button>
            )}
            <input
              ref={inputRef}
              type="file"
              accept=".sav"
              className="download__input"
              tabIndex={-1}
              aria-hidden="true"
              onChange={(event) => {
                const file = event.target.files?.[0];
                if (file) onSaveChange(file);
                event.target.value = "";
              }}
            />
          </div>
        </div>
      </div>

      <p className="download__hint">
        Each extra ROM uses the next seed. Several ROMs or a start save download as one ZIP.
      </p>
      <p className="download__hint">
        Save right before you pick your starter: every ROM gets its own copy, so Continue puts you back at the
        starter choice. The PC keeps the items from that save.
      </p>
    </div>
  );
}
