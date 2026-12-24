import { PokeballIcon } from "./icons";
import "./RandomizeButton.css";

interface RandomizeButtonProps {
  onClick: () => void;
  disabled?: boolean;
  loading?: boolean;
  /** e.g. "3 / 25" while a batch is being built */
  progress?: string;
}

export function RandomizeButton({ onClick, disabled, loading, progress }: RandomizeButtonProps) {
  return (
    <button
      type="button"
      className={`randomize-btn${loading ? " randomize-btn--loading" : ""}`}
      onClick={onClick}
      disabled={disabled}
    >
      <PokeballIcon className="randomize-btn__ball" aria-hidden="true" />
      <span>{loading ? `Randomizing${progress ? ` ${progress}` : ""}…` : "Randomize"}</span>
    </button>
  );
}
