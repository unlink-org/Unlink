import { useLocation, useNavigate } from "react-router";
import { Button } from "../components/Button";
import { Hero } from "../components/Hero";
import { useToast } from "../components/Toasts";
import { api } from "../services/api";
import { useStore } from "../services/store";
import type { Headset, Phase, Snapshot } from "../services/types";

const CHECKS = [
  ["01  Network", "Use the same local network"],
  ["02  PC connection", "Ethernet is recommended"],
  ["03  Quest", "Open Quick Settings → Quest Link"],
] as const;

const PHASE: Record<Phase, string> = {
  stopped: "Not listening",
  starting: "Starting…",
  waiting: "Waiting for your Quest",
  awaitingConfirmation: "Comparing the pairing code",
  connecting: "Connecting…",
  streaming: "Connected",
  reconnecting: "Reconnecting…",
};

export function Headsets({ snapshot }: { snapshot: Snapshot }) {
  const navigate = useNavigate();
  const location = useLocation();
  const toast = useToast();
  const { run } = useStore();
  const { paired } = snapshot.headsets;
  const from = { from: location.pathname };
  const pair = () => navigate("/setup", { state: from });

  const { engine } = snapshot;
  const listening = engine.phase !== "stopped";

  async function toggle(h: Headset) {
    const stopping = listening;
    const ok = await run(() => (stopping ? api.headsets.disconnect() : api.headsets.connect()));
    if (ok) toast(stopping ? `Stopped waiting for ${h.name}.` : `Waiting for ${h.name}. Open Air Link on it.`, "success");
    else toast(`Couldn’t start. ${snapshot.engine.error ?? "Try again."}`, "error");
  }

  return (
    <div className="page">
      <Hero
        eyebrow="Headsets"
        title={paired.length ? "Ready when you are." : "Your headset, wirelessly."}
        actions={
          <Button variant="dark" icon="wifi" onClick={pair}>
            Pair headset
          </Button>
        }
      />

      <section className="section">
        <h2 className="h2">Your headsets</h2>
        {paired.length === 0 ? (
          <div className="panel headset-card">
            <div className="stack">
              <h3 className="h2">No headset paired yet</h3>
              <p className="body">Use your Quest’s built-in Air Link to connect to this PC. No Meta PC software is needed.</p>
              <p className="muted">Nothing to install on your headset.</p>
            </div>
            <Button variant="dark" icon="category" width="fixed" onClick={pair}>
              Pair headset
            </Button>
          </div>
        ) : (
          paired.map((h) => (
            <div key={h.id} className="panel headset-card">
              <div className="stack">
                <h3 className="h2">{h.name}</h3>
                <p className="body">
                  Paired with this PC · {PHASE[engine.phase]}
                </p>
                <p className="muted">
                  {engine.error
                    ? engine.error
                    : h.connected
                      ? "Choose a game from your library to start playing."
                      : listening
                        ? "Open Air Link on your Quest and choose this PC."
                        : "Unlink is not waiting for the headset."}
                </p>
              </div>
              <Button variant="secondary" onClick={() => navigate(`/forget/${h.id}`, { state: from })}>
                Forget
              </Button>
              <Button variant="dark" icon={h.connected ? "wifi" : "category"} width="fixed" onClick={() => toggle(h)}>
                {listening ? (h.connected ? "Disconnect" : "Stop waiting") : "Start waiting"}
              </Button>
            </div>
          ))
        )}
        <div className="checks">
          {CHECKS.map(([title, note]) => (
            <div key={title}>
              <p className="body" style={{ whiteSpace: "pre" }}>{title}</p>
              <p className="muted">{note}</p>
            </div>
          ))}
        </div>
      </section>

      <section className="panel help tight">
        <h2 className="h2">Connect from your Quest</h2>
        <p className="body">Quick Settings → Quest Link → Use Air Link → Select this PC.</p>
        <p className="muted">Compare the pairing code on both devices before you allow the connection.</p>
        <div className="help-actions">
          <Button variant="dark" icon="category" width="fixed" onClick={pair}>
            Pair headset
          </Button>
        </div>
      </section>
    </div>
  );
}
