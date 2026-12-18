import { Button } from "../components/Button";
import { GameGrid, sourceLabel } from "../components/GameGrid";
import type { Snapshot } from "../services/types";

/** Not in the design file; composed from its heading, card grid and panel. */
export function Search({ snapshot, query, onClear }: { snapshot: Snapshot; query: string; onClear: () => void }) {
  const q = query.trim().toLocaleLowerCase();
  const games = snapshot.library.games.filter(
    (g) => g.title.toLocaleLowerCase().includes(q) || sourceLabel[g.source].toLocaleLowerCase().includes(q),
  );
  return (
    <div className="page">
      <section className="section" style={{ marginTop: 0 }}>
        <div className="section-head">
          <h2 className="h2">
            {games.length} {games.length === 1 ? "result" : "results"} for “{query.trim()}”
          </h2>
        </div>
        {games.length ? (
          <GameGrid games={games} staggerKey="search" />
        ) : (
          <div className="panel empty">
            <h3 className="h2">No games found</h3>
            <p className="body">Try another title.</p>
            <Button variant="dark" onClick={onClear}>Clear search</Button>
          </div>
        )}
      </section>
    </div>
  );
}
