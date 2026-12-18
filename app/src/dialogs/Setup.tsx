import { AnimatePresence, motion } from "motion/react";
import { useCallback, useEffect, useRef, useState } from "react";
import { useNavigate } from "react-router";
import { Button } from "../components/Button";
import { Dialog, DialogInfo } from "../components/Dialog";
import { useToast } from "../components/Toasts";
import { step as stepVariants } from "../motion/presets";
import { api } from "../services/api";
import { useStore } from "../services/store";
import type { SetupStep, SetupView, Snapshot } from "../services/types";

const TITLES = ["Setting up your PC", "Get your network ready", "Open Air Link"] as const;

type Task = "driver" | "firewall";
type TaskState = "idle" | "running" | "done" | "failed";
type Look = "done" | "working" | "attention" | "idle";

function Row({ look, label, note, action }: { look: Look; label: string; note?: string; action?: React.ReactNode }) {
  const mark = look === "done" ? "✓" : look === "attention" ? "!" : look === "working" ? "…" : "";
  return (
    <div className={`check-row ${look}`}>
      <span className="check-mark" aria-hidden>{mark}</span>
      <div className="check-text">
        <p className="check-label">{label}</p>
        {note && <p className="check-note">{note}</p>}
      </div>
      {action && <div className="check-action">{action}</div>}
    </div>
  );
}

export function Setup({ snapshot, from, onClose }: { snapshot: Snapshot; from: string; onClose: () => void }) {
  const navigate = useNavigate();
  const toast = useToast();
  const { run } = useStore();
  const [dir, setDir] = useState(1);
  const [view, setView] = useState<SetupView | null>(null);
  const [tasks, setTasks] = useState<Record<Task, TaskState>>({ driver: "idle", firewall: "idle" });
  const [errors, setErrors] = useState<Partial<Record<Task, string>>>({});
  const tried = useRef<Set<Task>>(new Set());
  const n = snapshot.setupStep;
  const anyRunning = tasks.driver === "running" || tasks.firewall === "running";

  const recheck = useCallback(async () => {
    try {
      setView(await api.setup.check());
    } catch (e) {
      toast(String(e), "error");
    }
  }, [toast]);

  // The first run shows this once by itself; after that it opens from Settings or Headsets.
  useEffect(() => {
    if (!snapshot.settings.onboarded) void run(() => api.settings.update({ onboarded: true }));
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    void recheck();
  }, [recheck]);

  // While this PC is being set up, look again every few seconds (the user may be installing
  // SteamVR in Steam at the same time).
  useEffect(() => {
    if (n !== 1 || anyRunning) return;
    const t = window.setInterval(() => void recheck(), 3000);
    return () => window.clearInterval(t);
  }, [n, anyRunning, recheck]);

  const runTask = useCallback(
    async (task: Task) => {
      setTasks((t) => ({ ...t, [task]: "running" }));
      setErrors((e) => ({ ...e, [task]: undefined }));
      try {
        if (task === "driver") await api.setup.installDriver();
        else await api.setup.addFirewallRule();
        setTasks((t) => ({ ...t, [task]: "done" }));
      } catch (e) {
        setTasks((t) => ({ ...t, [task]: "failed" }));
        setErrors((x) => ({ ...x, [task]: String(e) }));
      }
      await recheck();
    },
    [recheck],
  );

  // Everything that can be done without the user is done by itself, once each.
  useEffect(() => {
    if (n !== 1 || !view || anyRunning) return;
    const driverNeeded = view.driverSupported && !view.driverRegistered;
    if (driverNeeded && view.steamvrFound && view.driverBundled && !tried.current.has("driver")) {
      tried.current.add("driver");
      void runTask("driver");
      return;
    }
    const driverOk = !view.driverSupported || view.driverRegistered;
    if (driverOk && view.platform === "windows" && !view.firewall && !tried.current.has("firewall")) {
      tried.current.add("firewall");
      void runTask("firewall");
    }
  }, [n, view, anyRunning, runTask]);

  async function go(to: number) {
    setDir(to > n ? 1 : -1);
    if (!(await run(() => api.setup.setStep(to as SetupStep)))) toast("Couldn’t change the setup step.", "error");
  }

  const driverOk = !view || !view.driverSupported || view.driverRegistered;
  const canContinue = n !== 1 || (view !== null && driverOk && !anyRunning);

  async function next() {
    if (n < 3) return go(n + 1);
    const ok = await run(() => api.headsets.startPairing());
    if (ok) navigate("/pairing", { replace: true, state: { from } });
    else toast("Couldn’t start pairing.", "error");
  }

  const retry = (task: Task) => () => {
    tried.current.add(task);
    void runTask(task);
  };

  let body: React.ReactNode = null;
  if (n === 1) {
    if (!view) {
      body = <p className="dialog-text">Checking this PC…</p>;
    } else {
      const driverLook: Look = view.driverRegistered ? "done" : tasks.driver === "running" ? "working" : view.driverSupported ? "attention" : "idle";
      const driverNote = !view.driverSupported
        ? "The SteamVR driver is Windows-only for now, so streaming isn’t available on this system yet."
        : view.driverRegistered
          ? "Installed."
          : tasks.driver === "running"
            ? "Installing…"
            : errors.driver
              ? `${errors.driver} Close SteamVR if it is open, then try again.`
              : !view.steamvrFound
                ? "Waiting for SteamVR."
                : !view.driverBundled
                  ? "The driver files are missing from this installation. Reinstall Unlink."
                  : "Installing…";
      const fwLook: Look = view.firewall ? "done" : tasks.firewall === "running" ? "working" : tasks.firewall === "failed" ? "attention" : "idle";
      body = (
        <>
          <p className="dialog-text">Unlink installs what it needs by itself. If something needs you, it says so here.</p>
          <div className="checks-list">
            <Row
              look={view.steamvrFound ? "done" : "attention"}
              label="SteamVR"
              note={view.steamvrFound ? "Found." : "SteamVR runs your VR games. Choose Install, then confirm in Steam. This page updates by itself when it’s done."}
              action={
                !view.steamvrFound && view.driverSupported ? (
                  <Button variant="secondary" size="sm" onClick={() => api.setup.openSteamVrInstall().catch((e) => toast(String(e), "error"))}>Install</Button>
                ) : undefined
              }
            />
            <Row
              look={driverLook}
              label="Unlink driver for SteamVR"
              note={driverNote}
              action={
                view.driverSupported && !view.driverRegistered && tasks.driver === "failed" ? (
                  <Button variant="secondary" size="sm" onClick={retry("driver")}>Try again</Button>
                ) : undefined
              }
            />
            {view.platform === "windows" && (
              <Row
                look={fwLook}
                label="Network access"
                note={
                  view.firewall
                    ? "Allowed."
                    : tasks.firewall === "failed"
                      ? "Windows asked for permission and it wasn’t given. Without it your Quest may not find this PC."
                      : "Windows will ask for permission: choose Yes."
                }
                action={
                  !view.firewall && tasks.firewall === "failed" ? (
                    <Button variant="secondary" size="sm" onClick={retry("firewall")}>Try again</Button>
                  ) : undefined
                }
              />
            )}
            <Row
              look={view.audio === "ready" ? "done" : "idle"}
              label="Headset audio (optional)"
              note={
                view.audio === "ready"
                  ? "Ready."
                  : view.audio === "unsupported"
                    ? "Not available on this system yet."
                    : "To hear games and use the microphone, install the free usbip-win2 driver: open the page, download the installer and run it. Unlink never installs drivers behind your back."
              }
              action={
                view.audio !== "ready" && view.audio !== "unsupported" ? (
                  <Button variant="secondary" size="sm" onClick={() => api.setup.openAudioDriverPage().catch((e) => toast(String(e), "error"))}>Open page</Button>
                ) : undefined
              }
            />
          </div>
          {view.problem && <DialogInfo>{view.problem}</DialogInfo>}
          {!canContinue && !anyRunning && view.driverSupported && !view.steamvrFound && (
            <DialogInfo>Install SteamVR to continue. You can leave this window open.</DialogInfo>
          )}
        </>
      );
    }
  } else if (n === 2) {
    body = (
      <>
        <p className="dialog-text">Put your Quest and this PC on the same local network. For the best picture, connect the PC to your router with Ethernet and use a 5 or 6 GHz Wi-Fi network for the headset.</p>
        <DialogInfo>Keep the headset in the same room as the router while you pair.</DialogInfo>
      </>
    );
  } else {
    body = (
      <>
        <p className="dialog-text">Press Start pairing. Then, on your Quest, open Quick Settings → Quest Link (Air Link), choose this PC and select Pair. A code appears on both screens.</p>
        <DialogInfo>This PC only shows up in the headset’s list while Unlink is waiting.</DialogInfo>
      </>
    );
  }

  return (
    <Dialog label="Set up Unlink" onDismiss={onClose}>
      <div className="dialog-content" style={{ paddingBottom: 0 }}>
        <div className="steps" role="progressbar" aria-valuemin={1} aria-valuemax={3} aria-valuenow={n}>
          {TITLES.map((s, i) => (
            <span key={s} className="step-track">
              <span className="step-fill" style={{ transform: `scaleX(${i < n ? 1 : 0})` }} />
            </span>
          ))}
        </div>
      </div>
      <AnimatePresence mode="wait" initial={false} custom={dir}>
        <motion.div key={n} custom={dir} variants={stepVariants} initial="initial" animate="animate" exit="exit">
          <div className="dialog-content" style={{ paddingTop: 16 }}>
            <h2 className="dialog-title">{TITLES[n - 1]}</h2>
            {body}
          </div>
          <div className="dialog-buttons">
            <Button variant="light" width="block" disabled={!canContinue} onClick={next}>
              {n === 3 ? "Start pairing" : anyRunning ? "Working…" : "Continue"}
            </Button>
            <Button variant="ghost" onClick={n === 1 ? onClose : () => go(n - 1)}>
              {n === 1 ? "Skip for now" : "Back"}
            </Button>
          </div>
        </motion.div>
      </AnimatePresence>
    </Dialog>
  );
}
