import { CheckIcon, CloseIcon, WarningIcon } from "./icons";
import "./RomBadge.css";

interface RomBadgeProps {
  fileName: string | null;
  romName: string | null;
  supported: boolean;
  loading: boolean;
  onClear: () => void;
}

export function RomBadge({ fileName, romName, supported, loading, onClear }: RomBadgeProps) {
  return (
    <div className={`rom-badge${supported ? "" : " rom-badge--warn"}`}>
      <div className={`rom-badge__status${loading ? " rom-badge__status--loading" : ""}`}>
        {loading ? null : supported ? (
          <CheckIcon className="rom-badge__status-icon" aria-hidden="true" />
        ) : (
          <WarningIcon className="rom-badge__status-icon" aria-hidden="true" />
        )}
      </div>

      <div className="rom-badge__text">
        <p className="rom-badge__file" title={fileName ?? undefined}>
          {fileName}
        </p>
        <p className="rom-badge__detail">
          {loading ? "Reading ROM…" : supported ? romName : "Unrecognized ROM — not supported yet"}
        </p>
      </div>

      <button type="button" className="rom-badge__clear" onClick={onClear} aria-label="Remove ROM">
        <CloseIcon aria-hidden="true" />
      </button>
    </div>
  );
}
