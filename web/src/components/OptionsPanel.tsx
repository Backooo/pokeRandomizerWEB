import type { RandomizeOptions } from "../lib/wasm";
import "./OptionsPanel.css";

interface OptionsPanelProps {
  value: RandomizeOptions;
  onChange: (value: RandomizeOptions) => void;
  disabled?: boolean;
}

const CATEGORIES: { key: keyof RandomizeOptions; title: string; description: string }[] = [
  { key: "wildPokemon", title: "Wild Pokémon", description: "Grass, surfing, fishing & Rock Smash" },
  { key: "starters", title: "Starters", description: "The three Pokémon you choose from" },
  { key: "staticEncounters", title: "Static encounters", description: "Legendaries, gifts & overworld Pokémon" },
  { key: "trainers", title: "Trainer teams", description: "Every trainer's party, levels unchanged" },
];

export function OptionsPanel({ value, onChange, disabled }: OptionsPanelProps) {
  const allOn = CATEGORIES.every(({ key }) => value[key]);

  const setAll = (on: boolean) => {
    const next = { ...value };
    for (const { key } of CATEGORIES) next[key] = on;
    onChange(next);
  };

  return (
    <div className={`options${disabled ? " options--disabled" : ""}`} role="group" aria-labelledby="options-label">
      <div className="options__header">
        <span id="options-label" className="options__label">
          Randomize
        </span>
        <button type="button" className="options__all" onClick={() => setAll(!allOn)} disabled={disabled}>
          {allOn ? "Clear all" : "Select all"}
        </button>
      </div>

      <div className="options__grid">
        {CATEGORIES.map(({ key, title, description }) => (
          <label key={key} className="options__tile">
            <input
              type="checkbox"
              className="options__input"
              checked={value[key]}
              disabled={disabled}
              onChange={(event) => onChange({ ...value, [key]: event.target.checked })}
            />
            <span className="options__check" aria-hidden="true" />
            <span className="options__text">
              <span className="options__title">{title}</span>
              <span className="options__description">{description}</span>
            </span>
          </label>
        ))}
      </div>
    </div>
  );
}
