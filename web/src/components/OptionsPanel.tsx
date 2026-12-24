import type { RandomizeOptions } from "../lib/wasm";
import "./OptionsPanel.css";

interface OptionsPanelProps {
  value: RandomizeOptions;
  onChange: (value: RandomizeOptions) => void;
  disabled?: boolean;
}

interface Choice {
  key: keyof RandomizeOptions;
  title: string;
  description: string;
}

// what gets randomized
const CATEGORIES: Choice[] = [
  { key: "wildPokemon", title: "Wild Pokémon", description: "Grass, surfing, fishing & Rock Smash" },
  { key: "starters", title: "Starters", description: "The three Pokémon you choose from" },
  { key: "staticEncounters", title: "Static encounters", description: "Legendaries, gifts & overworld Pokémon" },
  { key: "trainers", title: "Trainer teams", description: "Every trainer's party, levels unchanged" },
];

// how it gets randomized — applies to every category above
const RULES: Choice[] = [
  { key: "banLegendaries", title: "No legendaries", description: "Keeps all 21 legendaries & mythicals out" },
  { key: "similarStrength", title: "Similar strength", description: "Replacements have about the same base stats" },
  { key: "uniqueWild", title: "Unique wild Pokémon", description: "No species shows up on two routes while there are enough" },
  { key: "legendarySwaps", title: "Legendary swaps", description: "Legendaries become other legendaries, the rest never do" },
];

// changes to the game itself, nothing random
const EXTRAS: Choice[] = [
  { key: "rareCandies", title: "Rare Candies", description: "Gen I (99) & III (999): in your starting PC instead of a Potion" },
  { key: "spoilerLog", title: "Spoiler log", description: "Gen III for now: a .txt per ROM with every route & team" },
  { key: "bpsPatches", title: "BPS patches", description: "A small .bps per seed instead of the ROM, to share runs" },
];

export function OptionsPanel({ value, onChange, disabled }: OptionsPanelProps) {
  const allOn = CATEGORIES.every(({ key }) => value[key]);

  const setAll = (on: boolean) => {
    const next = { ...value };
    for (const { key } of CATEGORIES) next[key] = on;
    onChange(next);
  };

  const tiles = (choices: Choice[]) => (
    <div className="options__grid">
      {choices.map(({ key, title, description }) => (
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
  );

  return (
    <div className={`options${disabled ? " options--disabled" : ""}`}>
      <div className="options__group" role="group" aria-labelledby="options-label">
        <div className="options__header">
          <span id="options-label" className="options__label">
            Randomize
          </span>
          <button type="button" className="options__all" onClick={() => setAll(!allOn)} disabled={disabled}>
            {allOn ? "Clear all" : "Select all"}
          </button>
        </div>
        {tiles(CATEGORIES)}
      </div>

      <div className="options__group" role="group" aria-labelledby="rules-label">
        <div className="options__header">
          <span id="rules-label" className="options__label">
            Rules
          </span>
        </div>
        {tiles(RULES)}
      </div>

      <div className="options__group" role="group" aria-labelledby="extras-label">
        <div className="options__header">
          <span id="extras-label" className="options__label">
            Extras
          </span>
        </div>
        {tiles(EXTRAS)}
      </div>
    </div>
  );
}
