import { motion } from "motion/react";
import { useEffect, useState } from "react";
import { useNavigate } from "react-router";
import { stagger, staggerItem } from "../motion/presets";
import { useGameArt } from "../hooks/useGameArt";
import type { Game } from "../services/types";

function Tile({ game }: { game: Game }) {
  const art = useGameArt(game.id);
  return (
    <div className={art ? "tile has-art" : "tile"} style={art ? { backgroundImage: `url("${art}")` } : undefined}>
      <span className="badge">{game.vr ? "VR" : sourceLabel[game.source]}</span>
    </div>
  );
}

export const sourceLabel = { steam: "Steam" } as const;

// Grids stagger in the first time they appear in a session, never again.
const seen = new Set<string>();

export function GameGrid({ games, staggerKey }: { games: Game[]; staggerKey: string }) {
  const navigate = useNavigate();
  const [first] = useState(() => !seen.has(staggerKey));
  useEffect(() => {
    seen.add(staggerKey);
  }, [staggerKey]);

  return (
    <motion.div className="grid" variants={stagger} initial={first ? "initial" : false} animate="animate">
      {games.map((game) => (
        <motion.div key={game.id} variants={staggerItem}>
          <button type="button" className="card" onClick={() => navigate(`/games/${game.id}`)}>
            <Tile game={game} />
            <div className="card-title">{game.title}</div>
          </button>
        </motion.div>
      ))}
    </motion.div>
  );
}
