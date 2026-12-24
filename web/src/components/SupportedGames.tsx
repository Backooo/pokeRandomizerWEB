import "./SupportedGames.css";

const GENERATIONS = [
  { gen: "Gen III", games: "Ruby · Sapphire · Emerald · FireRed · LeafGreen", ready: true },
  { gen: "Gen IV", games: "soon", ready: false },
  { gen: "Gen V", games: "soon", ready: false },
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
