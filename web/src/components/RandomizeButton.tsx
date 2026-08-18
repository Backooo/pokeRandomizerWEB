import { PokeballIcon } from "./icons";
import "./RandomizeButton.css";

interface RandomizeButtonProps {
  onClick: () => void;
  disabled?: boolean;
  loading?: boolean;
}

export function RandomizeButton({ onClick, disabled, loading }: RandomizeButtonProps) {
  return (
    <button
      type="button"
      className={`randomize-btn${loading ? " randomize-btn--loading" : ""}`}
      onClick={onClick}
      disabled={disabled}
    >
      <PokeballIcon className="randomize-btn__ball" aria-hidden="true" />
      <span>{loading ? "Randomizing…" : "Randomize"}</span>
    </button>
  );
}
