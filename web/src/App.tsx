import { useRandomizerApp } from "./hooks/useRandomizerApp";
import { Header } from "./components/Header";
import { ScanlineOverlay } from "./components/ScanlineOverlay";
import { UploadZone } from "./components/UploadZone";
import { RomBadge } from "./components/RomBadge";
import { SeedControl } from "./components/SeedControl";
import { DownloadControl } from "./components/DownloadControl";
import { OptionsPanel } from "./components/OptionsPanel";
import { SupportedGames } from "./components/SupportedGames";
import { RandomizeButton } from "./components/RandomizeButton";
import { ResultPanel } from "./components/ResultPanel";
import { ErrorBanner } from "./components/ErrorBanner";
import { SaveTools } from "./components/SaveTools";
import { Footer } from "./components/Footer";
import "./App.css";

function App() {
  const {
    state,
    loadFile,
    setSeed,
    shuffleSeed,
    setOptions,
    setRomCount,
    loadSave,
    runRandomize,
    randomizeWithNewSeed,
    reset,
  } = useRandomizerApp();

  const hasFile = state.phase !== "idle";
  const isDone = state.phase === "done";
  const isBusy = state.phase === "reading" || state.phase === "randomizing";
  // rules like banLegendaries don't randomize anything on their own
  const {
    banLegendaries: _ban,
    similarStrength: _strength,
    uniqueWild: _unique,
    legendarySwaps: _legendary,
    ...categories
  } = state.options;
  const nothingSelected = !Object.values(categories).some(Boolean);

  return (
    <div className="page">
      <ScanlineOverlay />
      <div className="page__glow" aria-hidden="true" />

      <div className="shell">
        <Header />

        <main className="hero">
          <p className="hero__eyebrow">NUZLOCKE RANDOMIZER</p>
          <h1 className="hero__title">Randomize your ROM.</h1>
          <p className="hero__subtitle">
            Wild Pokémon, starters, legendaries &amp; trainer teams — shuffled entirely on your device.
          </p>
          <SupportedGames />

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

                <OptionsPanel value={state.options} onChange={setOptions} disabled={isBusy} />

                <SeedControl value={state.seed} onChange={setSeed} onShuffle={shuffleSeed} disabled={isBusy} />

                <DownloadControl
                  count={state.romCount}
                  maxCount={state.maxRomCount}
                  onCountChange={setRomCount}
                  saveFileName={state.saveFileName}
                  onSaveChange={(file) => void loadSave(file)}
                  disabled={isBusy}
                />

                <RandomizeButton
                  onClick={() => void runRandomize()}
                  disabled={!state.romSupported || isBusy || nothingSelected}
                  loading={state.phase === "randomizing"}
                  progress={state.progress === null ? undefined : `${state.progress} / ${state.romCount}`}
                />
              </div>
            )}

            {isDone && (
              <ResultPanel
                romName={state.romName}
                seeds={state.resultSeeds ?? state.seed}
                romCount={state.romCount}
                downloadUrl={state.downloadUrl}
                downloadFileName={state.downloadFileName}
                onRandomizeAgain={randomizeWithNewSeed}
                onLoadAnother={reset}
              />
            )}
          </section>

          <SaveTools />
        </main>

        <Footer />
      </div>
    </div>
  );
}

export default App;
