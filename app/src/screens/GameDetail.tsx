import { useLocation, useNavigate } from "react-router";
import { Button } from "../components/Button";
import { GameGrid } from "../components/GameGrid";
import { Hero } from "../components/Hero";
import { useGameArt } from "../hooks/useGameArt";
import type { Snapshot } from "../services/types";

/** Shared layout of the Beat Saber, Gorilla Tag, VRChat, SUPERHOT and Rec Room frames. */
export function GameDetail({ snapshot, path }: { snapshot: Snapshot; path: string }) {
  const navigate = useNavigate();
  const location = useLocation();
  const id = path.split("/")[2];
  const game = snapshot.library.games.find((g) => g.id === id);
  const art = useGameArt(game?.id, true);

  if (!game) {
    return (
      <div className="page">
        <div className="panel empty">
          <h2 className="h2">Game not found</h2>
          <p className="body">This title is no longer in your library.</p>
          <Button variant="dark" onClick={() => navigate("/library")}>Back to library</Button>
        </div>
      </div>
    );
  }

  const meta = game.vr ? "Steam · VR" : "Steam";
  const connected = snapshot.headsets.paired.some((h) => h.connected);
  const running = snapshot.launch.stage === "running" && snapshot.launch.gameId === game.id;

  return (
    <div className="page">
      <Hero
        art={art}
        eyebrow={meta}
        title={game.title}
        actions={
          <>
            <Button variant="dark" onClick={() => navigate(`/launch/${game.id}`, { state: { from: location.pathname } })}>
              {running ? "View session" : "Start game"}
            </Button>
            <Button variant="secondary" onClick={() => navigate("/library")}>
              Back to library
            </Button>
          </>
        }
      />

      <section className="panel help" style={{ marginTop: 44 }}>
        <h2 className="h2">About this game</h2>
        <p className="body">Start {game.title} through Steam; SteamVR opens with it and streams to your Quest.</p>
        <p className="muted">
          {meta}&ensp; / &ensp;{connected ? "Headset connected. Ready to start." : "Your headset isn’t connected yet."}
        </p>
      </section>

      <section className="section" style={{ marginTop: 56 }}>
        <div className="section-head">
          <h2 className="h2">More from your library</h2>
        </div>
        <GameGrid games={snapshot.library.games.filter((g) => g.id !== game.id)} staggerKey="detail" />
      </section>
    </div>
  );
}
