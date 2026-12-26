import { useRef, useState } from "react";
import "./DownloadControl.css";

interface DownloadControlProps {
  count: number;
  maxCount: number;
  onCountChange: (count: number) => void;
  saveFileName: string | null;
  onSaveChange: (file: File | null) => void;
  disabled?: boolean;
}

export function DownloadControl({
  count,
  maxCount,
  onCountChange,
  saveFileName,
  onSaveChange,
  disabled,
}: DownloadControlProps) {
  const inputRef = useRef<HTMLInputElement>(null);
  // the field may be empty or out of range while typing; the count only follows valid numbers
  const [countText, setCountText] = useState(String(count));
  const [lastCount, setLastCount] = useState(count);
  if (count !== lastCount) {
    setLastCount(count);
    setCountText(String(count));
  }

  return (
    <div className="download">
      <div className="download__row">
        <div className="download__field">
          <label className="download__label" htmlFor="rom-count">
            ROMs
          </label>
          <input
            id="rom-count"
            className="download__control download__count"
            type="number"
            inputMode="numeric"
            min={1}
            max={maxCount}
            value={countText}
            onChange={(event) => {
              setCountText(event.target.value);
              const n = Number(event.target.value);
              if (Number.isInteger(n) && n >= 1) onCountChange(Math.min(n, maxCount));
            }}
            onBlur={() => setCountText(String(count))}
            disabled={disabled}
          />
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
                Choose save file
              </button>
            )}
            <input
              ref={inputRef}
              type="file"
              accept=".sav,.dsv"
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
        Up to {maxCount} ROMs for this game; each extra ROM uses the next seed. Several ROMs or a start save
        download as one ZIP.
      </p>
      <p className="download__hint">
        Save right before you pick your starter: every ROM gets its own copy, so Continue puts you back at the
        starter choice. With Rare Candies on, they go into that save (PC in Gen I to III, Bag in Gen IV and V).
      </p>
    </div>
  );
}
