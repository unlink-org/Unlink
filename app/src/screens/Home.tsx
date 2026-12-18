import { AnimatePresence, motion } from "motion/react";
import { useState } from "react";
import { useNavigate } from "react-router";
import { Button } from "../components/Button";
import { GameGrid } from "../components/GameGrid";
import { Hero } from "../components/Hero";
import type { IconName } from "../components/Icon";
import { timing } from "../motion/presets";
import { useGameArt } from "../hooks/useGameArt";
import type { Snapshot } from "../services/types";

const SLIDES: { eyebrow: string; title: string; action: string; icon: IconName; to: string }[] = [
  { eyebrow: "Open Source", title: "Welcome to Unlink", action: "Pair headset", icon: "wifi", to: "/setup" },
  { eyebrow: "Headsets", title: "Your headset, wirelessly.", action: "Manage headsets", icon: "headset", to: "/headsets" },
  { eyebrow: "Steam", title: "Your PC games. One library.", action: "Open library", icon: "library", to: "/library" },
  { eyebrow: "About Unlink", title: "PC VR, without the extra app.", action: "Open settings", icon: "settings", to: "/settings" },
];

function helpCopy(snapshot: Snapshot) {
  const connected = snapshot.headsets.paired.find((h) => h.connected);
  if (connected)
    return { title: `${connected.name} is connected`, body: "Pick a game from your library to start playing.", note: "Keep your headset on the same local network.", action: "Open library", to: "/library" };
  const paired = snapshot.headsets.paired[0];
  if (paired)
    return { title: `${paired.name} is paired`, body: "Connect your headset to start playing.", note: "Open Air Link on your Quest to start a session.", action: "Manage headsets", to: "/headsets" };
  return { title: "Ready to connect?", body: "Pair your Quest to get started with Unlink.", note: "Keep your headset nearby and compare the pairing code.", action: "Pair headset", to: "/setup" };
}

export function Home({ snapshot }: { snapshot: Snapshot }) {
  const navigate = useNavigate();
  const [index, setIndex] = useState(0);
  const slide = SLIDES[index] ?? SLIDES[0]!;
  const help = helpCopy(snapshot);
  const featured = snapshot.library.games[0];
  const art = useGameArt(featured?.id, true);

  return (
    <div className="page">
      <Hero
        art={art}
        eyebrow={slide.eyebrow}
        title={slide.title}
        actions={
          <AnimatePresence mode="wait" initial={false}>
            <motion.div key={index} initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={timing.fast}>
              <Button variant="dark" icon={slide.icon} onClick={() => navigate(slide.to)}>
                {slide.action}
              </Button>
            </motion.div>
          </AnimatePresence>
        }
        aside={
          <div className="dots">
            {SLIDES.map((s, i) => (
              <button
                key={s.title}
                type="button"
                className={i === index ? "dot active" : "dot"}
                aria-label={`Show slide ${i + 1}`}
                aria-current={i === index}
                onClick={() => setIndex(i)}
              />
            ))}
          </div>
        }
      />

      <section className="section">
        <div className="section-head">
          <h2 className="h2">Your library</h2>
          {snapshot.library.games.length > 4 && (
            <Button variant="secondary" size="sm" onClick={() => navigate("/library")}>View all</Button>
          )}
        </div>
        {snapshot.library.games.length ? (
          <GameGrid games={snapshot.library.games.slice(0, 4)} staggerKey="home" />
        ) : (
          <div className="panel empty">
            <h3 className="h2">No games found</h3>
            <p className="body">{snapshot.library.note ?? "Install a PC VR game in Steam and it will show up here."}</p>
          </div>
        )}
      </section>

      <section className="panel help">
        <h2 className="h2">{help.title}</h2>
        <p className="body">{help.body}</p>
        <p className="muted">{help.note}</p>
        <div className="help-actions">
          <Button variant="dark" icon="category" width="fixed" onClick={() => navigate(help.to)}>
            {help.action}
          </Button>
        </div>
      </section>
    </div>
  );
}
