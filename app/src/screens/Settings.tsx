import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { useLocation, useNavigate } from "react-router";
import { Button } from "../components/Button";
import { Icon } from "../components/Icon";
import { useToast } from "../components/Toasts";
import { timing } from "../motion/presets";
import { api } from "../services/api";
import { useStore } from "../services/store";
import type { Quality, Settings as SettingsData, Snapshot } from "../services/types";

const RATES = [72, 90, 120] as const;
const QUALITIES: { value: Quality; label: string }[] = [
  { value: "efficient", label: "Efficient" },
  { value: "balanced", label: "Balanced" },
  { value: "sharp", label: "Sharp" },
];
const BITRATE = { min: 10, max: 200, presets: [50, 100, 150, 200] };

function Toggle({ label, note, checked, onChange }: { label: string; note: string; checked: boolean; onChange: (v: boolean) => void }) {
  return (
    <div className="pref">
      <div className="pref-label">
        <p>{label}</p>
        <p className="muted">{note}</p>
      </div>
      <button type="button" className="toggle" role="switch" aria-checked={checked} aria-label={label} onClick={() => onChange(!checked)}>
        <span className="toggle-track">
          <span className="toggle-handle" />
        </span>
      </button>
    </div>
  );
}

function QualitySelect({ value, onChange }: { value: Quality; onChange: (v: Quality) => void }) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const onDown = (e: PointerEvent) => {
      if (!ref.current?.contains(e.target as Node)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    document.addEventListener("pointerdown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("pointerdown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  return (
    <div className="select" ref={ref}>
      <Button variant="secondary" size="sm" aria-haspopup="listbox" aria-expanded={open} onClick={() => setOpen(!open)}>
        {QUALITIES.find((c) => c.value === value)?.label}
      </Button>
      <AnimatePresence>
        {open && (
          <motion.div
            className="menu"
            role="listbox"
            initial={{ opacity: 0, scale: 0.96, y: -4 }}
            animate={{ opacity: 1, scale: 1, y: 0, transition: timing.fast }}
            exit={{ opacity: 0, scale: 0.97, y: -3, transition: timing.fast }}
          >
            {QUALITIES.map((c) => (
              <button
                key={c.value}
                type="button"
                role="option"
                aria-selected={c.value === value}
                onClick={() => {
                  onChange(c.value);
                  setOpen(false);
                }}
              >
                {c.label}
                {c.value === value && <Icon name="check" />}
              </button>
            ))}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

function Bitrate({ value, onCommit }: { value: number; onCommit: (v: number) => void }) {
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);
  const commit = () => draft !== value && onCommit(draft);
  const cycle = () => onCommit(BITRATE.presets.find((p) => p > value) ?? BITRATE.presets[0]!);
  const fraction = (draft - BITRATE.min) / (BITRATE.max - BITRATE.min);

  return (
    <div className="slider">
      <div className="slider-touch">
        <div className="slider-track">
          {/* Translate rather than resize, so the fill keeps its round end. */}
          <div className="slider-fill" style={{ transform: `translateX(calc(${(fraction - 1) * 100}% + ${(1 - fraction) * 12}px))` }} />
        </div>
        <input
          type="range"
          aria-label="Bitrate in Mbps"
          min={BITRATE.min}
          max={BITRATE.max}
          step={5}
          value={draft}
          onChange={(e) => setDraft(Number(e.target.value))}
          onPointerUp={commit}
          onKeyUp={commit}
          onBlur={commit}
        />
      </div>
      <div className="slider-labels">
        <button type="button" onClick={cycle}>Bitrate (Mbps) · Click to cycle</button>
        <span>{draft}</span>
      </div>
    </div>
  );
}

export function Settings({ snapshot }: { snapshot: Snapshot }) {
  const navigate = useNavigate();
  const location = useLocation();
  const toast = useToast();
  const { run } = useStore();
  const s = snapshot.settings;
  const rate = Math.max(0, RATES.indexOf(s.refreshRateHz as (typeof RATES)[number]));

  async function save(patch: Partial<SettingsData>) {
    if (!(await run(() => api.settings.update(patch)))) toast("Couldn’t save that setting.", "error");
  }
  async function runSetup() {
    if (await run(() => api.setup.setStep(1))) navigate("/setup", { state: { from: location.pathname } });
  }

  return (
    <div className="page settings">
      <h1 className="h1">Settings</h1>
      <p className="muted">Make Unlink feel right for your PC and your headset.</p>
      <div className="settings-cols">
        <div className="settings-col main">
          <h2 className="h2">General</h2>
          <div className="panel prefs general">
            <Toggle label="Start with your PC" note="Keep Unlink ready when you sign in." checked={s.launchAtStartup} onChange={(v) => save({ launchAtStartup: v })} />
            <Toggle label="Wait for my headset" note="Listen for the paired Quest whenever Unlink is open." checked={s.autoListen} onChange={(v) => save({ autoListen: v })} />
            <Toggle label="Headset audio" note="Play PC sound on the headset (needs the optional USB audio driver)." checked={s.audio} onChange={(v) => save({ audio: v })} />
            <Toggle label="Headset microphone" note="Use the headset microphone on this PC." checked={s.microphone} onChange={(v) => save({ microphone: v })} />
          </div>

          <h2 className="h2">Streaming</h2>
          <div className="panel prefs stream">
            <div className="pref">
              <div className="pref-label">
                <p>Refresh rate</p>
                <p className="muted">Choose a target supported by your headset.</p>
              </div>
              <div className="segmented" role="radiogroup" aria-label="Refresh rate">
                {RATES.map((hz) => (
                  <i key={hz} className="segment-back" style={{ inset: "8px auto", left: RATES.indexOf(hz) * 88, width: 80, height: 32 }} />
                ))}
                <span className="segment-pill" style={{ transform: `translateX(${rate * 88}px)` }} />
                {RATES.map((hz) => (
                  <button
                    key={hz}
                    type="button"
                    role="radio"
                    aria-checked={hz === s.refreshRateHz}
                    className={hz === s.refreshRateHz ? "segment active" : "segment"}
                    onClick={() => save({ refreshRateHz: hz })}
                  >
                    <span>{hz} Hz</span>
                  </button>
                ))}
              </div>
            </div>
            <div className="pref">
              <div className="pref-label">
                <p>Picture size</p>
                <p className="muted">Sharper pictures need a stronger network and GPU.</p>
              </div>
              <QualitySelect value={s.quality} onChange={(quality) => save({ quality })} />
            </div>
            <Bitrate value={s.bitrateMbps} onCommit={(bitrateMbps) => save({ bitrateMbps })} />
            <Toggle label="Sharper centre (experimental)" note="Gives the middle of the picture more detail than the edges. Untested on some headsets." checked={s.sharpCentre > 0} onChange={(v) => save({ sharpCentre: v ? 50 : 0 })} />
            <p className="muted">The stream lowers its bit rate by itself when your network can’t keep up. Changes apply the next time the headset connects.</p>
          </div>
        </div>

        <div className="settings-col side">
          <h2 className="h2">About Unlink</h2>
          <div className="panel about-card">
            <h3 className="h2">PC VR, without the extra app.</h3>
            <p className="body">An open-source PC VR server for Meta Quest that speaks the Air Link protocol.</p>
            <p className="muted">Uses the Air Link option already built into your Quest. Nothing to install on the headset and no Meta PC software needed.</p>
            <Button variant="secondary" size="sm" onClick={runSetup}>Run setup</Button>
          </div>
          <div className="panel about-card">
            <h3 className="h2">For a smoother connection</h3>
            <p className="body">Connect your PC to your router with Ethernet.</p>
            <p className="muted">Keep your Quest on the same local network, close to the router.</p>
            <Button variant="secondary" size="sm" onClick={() => navigate("/headsets")}>Manage headsets</Button>
          </div>
          {snapshot.settingsProblem && <p className="muted" role="alert">{snapshot.settingsProblem}</p>}
          <h2 className="h2">Diagnostics</h2>
          <div className="panel about-card">
            <p className="body">Status: {snapshot.engine.phase}</p>
            {snapshot.engine.error && <p className="muted" role="alert">{snapshot.engine.error}</p>}
            <pre className="muted" style={{ maxHeight: 160, overflow: "auto", whiteSpace: "pre-wrap", margin: 0 }}>
              {snapshot.engine.log.slice(-12).join("\n") || "Nothing yet."}
            </pre>
          </div>
        </div>
      </div>
    </div>
  );
}
