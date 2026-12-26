import { useCallback, useRef, useState } from "react";
import type { ChangeEvent, DragEvent } from "react";
import { UploadIcon } from "./icons";
import "./UploadZone.css";

interface UploadZoneProps {
  onFile: (file: File) => void;
}

export function UploadZone({ onFile }: UploadZoneProps) {
  const [isDragging, setIsDragging] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);

  const handleDragOver = useCallback((event: DragEvent<HTMLDivElement>) => {
    event.preventDefault();
    setIsDragging(true);
  }, []);

  const handleDragLeave = useCallback(() => setIsDragging(false), []);

  const handleDrop = useCallback(
    (event: DragEvent<HTMLDivElement>) => {
      event.preventDefault();
      setIsDragging(false);
      const file = event.dataTransfer.files?.[0];
      if (file) onFile(file);
    },
    [onFile],
  );

  const handlePick = useCallback(() => inputRef.current?.click(), []);

  const handleChange = useCallback(
    (event: ChangeEvent<HTMLInputElement>) => {
      const file = event.target.files?.[0];
      if (file) onFile(file);
      event.target.value = "";
    },
    [onFile],
  );

  return (
    <div
      className={`upload${isDragging ? " upload--dragging" : ""}`}
      onDragOver={handleDragOver}
      onDragEnter={handleDragOver}
      onDragLeave={handleDragLeave}
      onDrop={handleDrop}
      onClick={handlePick}
      role="button"
      tabIndex={0}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") handlePick();
      }}
    >
      <span className="upload__corner upload__corner--tl" aria-hidden="true" />
      <span className="upload__corner upload__corner--tr" aria-hidden="true" />
      <span className="upload__corner upload__corner--bl" aria-hidden="true" />
      <span className="upload__corner upload__corner--br" aria-hidden="true" />

      <UploadIcon className="upload__icon" aria-hidden="true" />
      <p className="upload__title">Drop your ROM here</p>
      <p className="upload__hint">or click to browse · .gb, .gbc, .gba or .nds file, stays on your device</p>

      <input
        ref={inputRef}
        type="file"
        accept=".gba,.nds,.gb,.gbc"
        className="upload__input"
        onChange={handleChange}
        aria-label="Choose a ROM file"
      />
    </div>
  );
}
