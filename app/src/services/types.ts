// Mirrors the serialized types in src-tauri/src/state/ and commands/.

export type GameSource = "steam";

export interface Game {
  id: string;
  title: string;
  source: GameSource;
  /** The install folder ships an OpenVR or OpenXR library. */
  vr: boolean;
}

export interface Library {
  games: Game[];
  refreshedAtMs: number;
  revision: number;
  note: string | null;
}

export interface Headset {
  id: string;
  name: string;
  pairedAtMs: number;
  connected: boolean;
}

export type Pairing =
  | { stage: "idle" }
  | { stage: "waiting" }
  | { stage: "awaitingConfirmation"; code: string };

export interface Headsets {
  paired: Headset[];
  pairing: Pairing;
}

export type Phase =
  | "stopped"
  | "starting"
  | "waiting"
  | "awaitingConfirmation"
  | "connecting"
  | "streaming"
  | "reconnecting";

export interface Engine {
  phase: Phase;
  pairing: boolean;
  code: string | null;
  error: string | null;
  log: string[];
}

export type Quality = "efficient" | "balanced" | "sharp";

export interface Settings {
  launchAtStartup: boolean;
  autoListen: boolean;
  bitrateMbps: number;
  refreshRateHz: 72 | 80 | 90 | 120;
  quality: Quality;
  audio: boolean;
  microphone: boolean;
  sharpCentre: number;
  onboarded: boolean;
}

export type SetupStep = 1 | 2 | 3;

export type Launch = { stage: "idle" } | { stage: "running"; gameId: string };

export interface Snapshot {
  library: Library;
  headsets: Headsets;
  engine: Engine;
  settings: Settings;
  settingsProblem: string | null;
  setupStep: SetupStep;
  launch: Launch;
}

export type AudioState = "ready" | "missing" | "broken" | "unsupported";

export interface SetupView {
  platform: "windows" | "linux" | "macos";
  driverSupported: boolean;
  steamvrFound: boolean;
  driverBundled: boolean;
  driverRegistered: boolean;
  firewall: boolean;
  audio: AudioState;
  problem: string | null;
}
