use super::poisoned;
use crate::state::{headsets, AppState};
use tauri::{AppHandle, Manager, State};
use unlink_server::pair_cmd::Mode;

/// Session options from the saved settings; headset audio only when its driver is present.
pub fn session_args(state: &AppState) -> Result<unlink_server::cli::SessionArgs, String> {
    let settings = state.settings.read().map_err(poisoned)?.clone();
    let wants_audio = settings.audio;
    // A quick file check, not the slow system probe: the engine reports a real attach failure.
    let audio_ready =
        wants_audio && (!cfg!(windows) || unlink_server::usb_audio::usbip_exe().is_some());
    Ok(settings.session_args(audio_ready))
}

/// Starts listening for the paired headset.
pub fn start_run(state: &AppState) -> Result<(), String> {
    if headsets::paired()?.is_none() {
        return Err("no headset is paired yet".into());
    }
    state.engine.start(Mode::Run, session_args(state)?)
}

#[tauri::command]
pub fn start_pairing(state: State<'_, AppState>) -> Result<(), String> {
    // A running listener holds the ports: stop it first.
    state.engine.stop();
    let args = session_args(&state)?;
    state.engine.start(Mode::Pair, args)
}

#[tauri::command]
pub fn confirm_pairing(state: State<'_, AppState>, code: String) -> Result<(), String> {
    state.engine.confirm(&code)
}

#[tauri::command]
pub fn cancel_pairing(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    state.engine.stop();
    restart_listening(&app);
    Ok(())
}

/// Listen again for the paired headset if the settings ask for it.
pub fn restart_listening(app: &AppHandle) {
    let state = app.state::<AppState>();
    let wanted = state
        .settings
        .read()
        .map(|s| s.auto_listen)
        .unwrap_or(false);
    if wanted && !state.engine.is_running() {
        let _ = start_run(&state);
    }
}

#[tauri::command]
pub fn connect_headset(state: State<'_, AppState>) -> Result<(), String> {
    if state.engine.is_running() {
        return Ok(());
    }
    start_run(&state)
}

#[tauri::command]
pub fn disconnect_headset(state: State<'_, AppState>) -> Result<(), String> {
    state.engine.stop();
    state.launch.lock().map_err(poisoned)?.clear();
    Ok(())
}

#[tauri::command]
pub fn forget_headset(state: State<'_, AppState>) -> Result<(), String> {
    state.engine.stop();
    state.launch.lock().map_err(poisoned)?.clear();
    if !headsets::forget()? {
        return Err("no headset is paired".into());
    }
    Ok(())
}
