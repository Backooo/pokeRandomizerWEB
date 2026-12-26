import { PokeballIcon } from "./icons";
import "./Header.css";

export function Header() {
  return (
    <header className="header">
      <div className="header__brand">
        <PokeballIcon className="header__ball" aria-hidden="true" />
        <span className="header__wordmark">PKMN RANDOMIZER</span>
      </div>
      <span className="header__tag">v{__APP_VERSION__} · beta</span>
    </header>
  );
}
