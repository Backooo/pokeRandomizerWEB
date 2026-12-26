import { DiceIcon } from "./icons";
import "./SeedControl.css";

interface SeedControlProps {
  value: string;
  onChange: (value: string) => void;
  onShuffle: () => void;
  disabled?: boolean;
}

export function SeedControl({ value, onChange, onShuffle, disabled }: SeedControlProps) {
  return (
    <div className="seed">
      <label className="seed__label" htmlFor="seed-input">
        Seed
      </label>
      <div className="seed__row">
        <input
          id="seed-input"
          className="seed__input"
          type="text"
          inputMode="numeric"
          value={value}
          onChange={(event) => onChange(event.target.value)}
          disabled={disabled}
          spellCheck={false}
          autoComplete="off"
        />
        <button
          type="button"
          className="seed__shuffle"
          onClick={onShuffle}
          disabled={disabled}
          title="Random seed"
          aria-label="Generate a random seed"
        >
          <DiceIcon aria-hidden="true" />
        </button>
      </div>
      <p className="seed__hint">The same ROM, seed and options always give the same result.</p>
    </div>
  );
}
