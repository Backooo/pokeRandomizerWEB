import { useRandomizerApp } from "./hooks/useRandomizerApp";
import { Header } from "./components/Header";
import { ScanlineOverlay } from "./components/ScanlineOverlay";
import { UploadZone } from "./components/UploadZone";
import { RomBadge } from "./components/RomBadge";
import { SeedControl } from "./components/SeedControl";
import { RandomizeButton } from "./components/RandomizeButton";
import { ResultPanel } from "./components/ResultPanel";
import { ErrorBanner } from "./components/ErrorBanner";
import { Footer } from "./components/Footer";
import "./App.css";

function App() {
  const { state, loadFile, setSeed, shuffleSeed, runRandomize, randomizeWithNewSeed, reset } =
    useRandomizerApp();

  const hasFile = state.phase !== "idle";
  const isDone = state.phase === "done";
  const isBusy = state.phase === "reading" || state.phase === "randomizing";

  return (
    <div className="page">
      <ScanlineOverlay />
      <div className="page__glow" aria-hidden="true" />

      <div className="shell">
        <Header />

        <main className="hero">
          <p className="hero__eyebrow">GEN III · GBA</p>
          <h1 className="hero__title">Randomize your ROM.</h1>
          <p className="hero__subtitle">
            Wild encounters, starters &amp; static encounters — shuffled entirely on your device.
          </p>

          <section className="card" aria-live="polite">
            {!hasFile && <UploadZone onFile={loadFile} />}

            {hasFile && !isDone && (
              <div className="card__stack">
                <RomBadge
                  fileName={state.fileName}
                  romName={state.romName}
                  supported={state.romSupported}
                  loading={state.phase === "reading"}
                  onClear={reset}
                />

                {state.errorMessage && <ErrorBanner message={state.errorMessage} />}

                <SeedControl value={state.seed} onChange={setSeed} onShuffle={shuffleSeed} disabled={isBusy} />

                <RandomizeButton
                  onClick={() => void runRandomize()}
                  disabled={!state.romSupported || isBusy}
                  loading={state.phase === "randomizing"}
                />
              </div>
            )}

            {isDone && (
              <ResultPanel
                romName={state.romName}
                seed={state.seed}
                downloadUrl={state.downloadUrl}
                downloadFileName={state.downloadFileName}
                onRandomizeAgain={randomizeWithNewSeed}
                onLoadAnother={reset}
              />
            )}
          </section>
        </main>

        <Footer />
      </div>
    </div>
  );
}

export default App;
