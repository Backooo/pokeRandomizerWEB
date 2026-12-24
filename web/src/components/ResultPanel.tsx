import { useEffect, useRef } from "react";
import { DownloadIcon, SparkleIcon } from "./icons";
import "./ResultPanel.css";

interface ResultPanelProps {
  romName: string | null;
  seeds: string;
  romCount: number;
  downloadUrl: string | null;
  downloadFileName: string | null;
  onRandomizeAgain: () => void | Promise<void>;
  onLoadAnother: () => void;
}

export function ResultPanel({
  romName,
  seeds,
  romCount,
  downloadUrl,
  downloadFileName,
  onRandomizeAgain,
  onLoadAnother,
}: ResultPanelProps) {
  const autoDownloadRef = useRef<string | null>(null);

  // Kick off the download automatically once, the first time a fresh result appears.
  useEffect(() => {
    if (downloadUrl && autoDownloadRef.current !== downloadUrl) {
      autoDownloadRef.current = downloadUrl;
      const link = document.createElement("a");
      link.href = downloadUrl;
      link.download = downloadFileName ?? "randomized.gba";
      link.click();
    }
  }, [downloadUrl, downloadFileName]);

  return (
    <div className="result">
      <div className="result__icon">
        <SparkleIcon aria-hidden="true" />
      </div>
      <p className="result__title">{romCount > 1 ? `Your ${romCount} ROMs are ready` : "Your ROM is ready"}</p>
      <p className="result__subtitle">
        {romName} · {romCount > 1 ? "seeds" : "seed"} <span className="result__seed">{seeds}</span>
      </p>

      <a
        className="result__download"
        href={downloadUrl ?? undefined}
        download={downloadFileName ?? "randomized.gba"}
      >
        <DownloadIcon aria-hidden="true" />
        <span>Download again</span>
      </a>

      <div className="result__actions">
        <button type="button" className="result__secondary" onClick={() => void onRandomizeAgain()}>
          Try a new seed
        </button>
        <button type="button" className="result__secondary" onClick={onLoadAnother}>
          Load another ROM
        </button>
      </div>
    </div>
  );
}
