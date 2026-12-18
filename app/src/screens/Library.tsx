import { motion } from "motion/react";
import { useState } from "react";
import { useLocation, useNavigate } from "react-router";
import { Button } from "../components/Button";
import { GameGrid } from "../components/GameGrid";
import { Hero } from "../components/Hero";
import { useToast } from "../components/Toasts";
import { pill } from "../motion/presets";
import { api } from "../services/api";
import { useStore } from "../services/store";
import type { Snapshot } from "../services/types";

const FILTERS: { label: string; path: string; vr: boolean; x: number; width: number }[] = [
  { label: "All games", path: "/library", vr: false, x: 0, width: 96 },
  { label: "VR games", path: "/library/vr", vr: true, x: 104, width: 96 },
];

export function Library({ snapshot, path }: { snapshot: Snapshot; path: string }) {
  const navigate = useNavigate();
  const location = useLocation();
  const toast = useToast();
  const { run, error } = useStore();
  const [refreshing, setRefreshing] = useState(false);

  const active = FILTERS.find((f) => f.path === path) ?? FILTERS[0]!;
  const all = snapshot.library.games;
  const games = active.vr ? all.filter((g) => g.vr) : all;
  const first = all[0];
  const scale = active.width / 80;

  async function refresh() {
    setRefreshing(true);
    // Keep the spinner up long enough to read as an action.
    const [ok] = await Promise.all([
      run(api.library.refresh),
      new Promise((r) => window.setTimeout(r, 650)),
    ]);
    setRefreshing(false);
    if (ok) navigate("/library-refreshed", { state: { from: location.pathname } });
    else toast(error ?? "Couldn’t refresh the library.", "error");
  }

  const refreshed = new Date(snapshot.library.refreshedAtMs).toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
  });

  return (
    <div className="page">
      <Hero
        eyebrow={`${all.length} ${all.length === 1 ? "game" : "games"} · Steam`}
        title="Your library"
        actions={
          first && (
            <Button variant="dark" icon="wifi" onClick={() => navigate(`/games/${first.id}`)}>
              View {first.title}
            </Button>
          )
        }
      />

      <section className="section">
        <div className="section-head">
          <h2 className="h2">{active.vr ? "VR games" : "All games"}</h2>
          <div className="filters" role="tablist">
            <div className="filter-backs">
              <i /><i />
            </div>
            <motion.span
              className="filter-pill"
              initial={false}
              animate={{ x: active.x, scaleX: scale }}
              // Counter the horizontal scale so the pill's ends stay round.
              style={{ borderRadius: `${16 / scale}px / 16px` }}
              transition={pill}
            />
            {FILTERS.map((f) => (
              <button
                key={f.path}
                type="button"
                role="tab"
                aria-selected={f === active}
                className={f === active ? "filter active" : "filter"}
                style={{ width: f.width }}
                onClick={() => navigate(f.path, { replace: true })}
              >
                <span>{f.label}</span>
              </button>
            ))}
          </div>
        </div>
        {games.length ? (
          <GameGrid games={games} staggerKey="library" />
        ) : (
          <div className="panel empty">
            <h3 className="h2">No games here yet</h3>
            <p className="body">{snapshot.library.note ?? "Install a PC VR game in Steam, then refresh your library."}</p>
          </div>
        )}
      </section>

      <section className="panel help">
        <h2 className="h2">Your Steam games.</h2>
        <p className="body">Start your installed Steam VR games from here. Games that ship an OpenVR or OpenXR library are marked VR.</p>
        <p className="muted">
          A title missing? Refresh your library after installing it on this PC.
          {snapshot.library.revision > 0 && ` Last refreshed at ${refreshed}.`}
        </p>
        <div className="help-actions">
          <Button
            variant="secondary"
            icon={refreshing ? "refresh" : undefined}
            spinning={refreshing}
            disabled={refreshing}
            onClick={refresh}
          >
            {refreshing ? "Refreshing…" : "Refresh library"}
          </Button>
        </div>
      </section>
    </div>
  );
}
