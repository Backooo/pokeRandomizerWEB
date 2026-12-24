import "./SupportedGames.css";

const GENERATIONS = [
  { gen: "Gen I", games: "Red · Blue · Green · Yellow (untested)", ready: true },
  { gen: "Gen II", games: "Gold · Silver · Crystal (untested)", ready: true },
  { gen: "Gen III", games: "Ruby · Sapphire · Emerald · FireRed · LeafGreen", ready: true },
  { gen: "Gen IV", games: "Diamond · Pearl · Platinum · HeartGold · SoulSilver (untested)", ready: true },
  { gen: "Gen V", games: "Black · White · Black 2 · White 2 (untested)", ready: true },
];

export function SupportedGames() {
  return (
    <ul className="gens" aria-label="Supported games">
      {GENERATIONS.map(({ gen, games, ready }) => (
        <li key={gen} className={`gens__item${ready ? "" : " gens__item--soon"}`}>
          <span className="gens__dot" aria-hidden="true" />
          <span className="gens__gen">{gen}</span>
          <span className="gens__games">{games}</span>
        </li>
      ))}
    </ul>
  );
}
