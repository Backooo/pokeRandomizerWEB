import { CheckIcon, CloseIcon, WarningIcon } from "./icons";
import "./RomBadge.css";

const ISSUES_URL = "https://github.com/Backooo/pokeRandomizerWEB/issues";

/**
 * Releases whose randomized ROMs were played in an emulator: Gen I-III and Diamond, Platinum,
 * HeartGold, Black and Black 2 to the starter; Pearl, SoulSilver, White and White 2 run the same
 * code and were booted.
 */
const TESTED_ROMS = new Set([
  "Pokemon - Red Version (USA, Europe)",
  "Pokemon - Blue Version (USA, Europe)",
  "Pokemon - Yellow Version (USA, Europe)",
  "Pokemon - Gold Version (USA, Europe)",
  "Pokemon - Silver Version (USA, Europe)",
  "Pokemon - Crystal Version (USA, Europe)",
  "Pokemon - Ruby Version (USA, Europe)",
  "Pokemon - Sapphire Version (USA, Europe)",
  "Pokemon - Emerald Version (USA, Europe)",
  "Pokemon - FireRed Version (USA)",
  "Pokemon - LeafGreen Version (USA)",
  "Pokemon - Diamond Version (USA)",
  "Pokemon - Pearl Version (USA)",
  "Pokemon - Platinum Version (USA)",
  "Pokemon - HeartGold Version (USA)",
  "Pokemon - SoulSilver Version (USA)",
  "Pokemon - Black Version (USA)",
  "Pokemon - White Version (USA)",
  "Pokemon - Black Version 2 (USA)",
  "Pokemon - White Version 2 (USA)",
]);

/** What a release can't do that the others of its game can. */
const VERSION_GAPS: [RegExp, string][] = [
  // UPR-FVX's roamer patches exist for the US FireRed/LeafGreen ROMs only
  [/(FireRed|LeafGreen) Version \((?!USA)/, "Raikou, Entei and Suicune keep their species in this release."],
];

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
          {loading ? "Reading ROM…" : supported ? romName : "Unrecognized ROM, not supported yet"}
        </p>
        {!loading &&
          supported &&
          romName &&
          VERSION_GAPS.filter(([pattern]) => pattern.test(romName)).map(([, gap]) => (
            <p key={gap} className="rom-badge__note">
              {gap}
            </p>
          ))}
        {!loading && supported && romName && !TESTED_ROMS.has(romName) && (
          <p className="rom-badge__note">
            Not tested in an emulator yet.{" "}
            <a href={ISSUES_URL} target="_blank" rel="noreferrer">
              Please report problems
            </a>
            .
          </p>
        )}
      </div>

      <button type="button" className="rom-badge__clear" onClick={onClear} aria-label="Remove ROM">
        <CloseIcon aria-hidden="true" />
      </button>
    </div>
  );
}
