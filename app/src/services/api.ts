import { invoke } from "@tauri-apps/api/core";
import type { Launch, Library, Settings, SetupStep, SetupView, Snapshot } from "./types";

export const api = {
  snapshot: () => invoke<Snapshot>("get_snapshot"),
  library: {
    refresh: () => invoke<Library>("refresh_library"),
    art: (id: string, hero: boolean) => invoke<string | null>("game_art", { id, hero }),
  },
  headsets: {
    startPairing: () => invoke<void>("start_pairing"),
    confirmPairing: (code: string) => invoke<void>("confirm_pairing", { code }),
    cancelPairing: () => invoke<void>("cancel_pairing"),
    connect: () => invoke<void>("connect_headset"),
    disconnect: () => invoke<void>("disconnect_headset"),
    forget: () => invoke<void>("forget_headset"),
  },
  setup: {
    setStep: (step: SetupStep) => invoke<SetupStep>("set_setup_step", { step }),
    check: () => invoke<SetupView>("check_setup"),
    installDriver: () => invoke<string>("install_driver"),
    addFirewallRule: () => invoke<void>("add_firewall_rule"),
    openAudioDriverPage: () => invoke<void>("open_audio_driver_page"),
    openSteamVr: () => invoke<void>("open_steamvr"),
    openSteamVrInstall: () => invoke<void>("open_steamvr_install"),
  },
  settings: {
    update: (patch: Partial<Settings>) => invoke<Settings>("update_settings", { patch }),
    reset: () => invoke<Settings>("reset_settings"),
  },
  launch: {
    start: (gameId: string) => invoke<Launch>("start_launch", { gameId }),
    get: () => invoke<Launch>("get_launch"),
    cancel: () => invoke<Launch>("cancel_launch"),
  },
  window: {
    isMaximized: () => invoke<boolean>("is_window_maximized"),
  },
};
