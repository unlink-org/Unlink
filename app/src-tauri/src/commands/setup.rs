use super::poisoned;
use crate::state::machine::{self, SetupView};
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub fn set_setup_step(state: State<'_, AppState>, step: u8) -> Result<u8, String> {
    state.setup_step.lock().map_err(poisoned)?.set(step)
}

fn resources(state: &AppState) -> Result<Option<std::path::PathBuf>, String> {
    Ok(state.resource_dir.lock().map_err(poisoned)?.clone())
}

/// Checks this PC (runs a short read-only probe, so it is not part of the polled snapshot).
#[tauri::command]
pub async fn check_setup(state: State<'_, AppState>) -> Result<SetupView, String> {
    let dir = resources(&state)?;
    tauri::async_runtime::spawn_blocking(move || machine::inspect(dir.as_deref()))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn install_driver(state: State<'_, AppState>) -> Result<String, String> {
    let dir = resources(&state)?;
    tauri::async_runtime::spawn_blocking(move || machine::install_driver(dir.as_deref()))
        .await
        .map_err(|e| e.to_string())?
}

/// Windows shows its own permission prompt for the firewall rule.
#[tauri::command]
pub async fn add_firewall_rule() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(machine::add_firewall_rule)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn open_audio_driver_page() -> Result<(), String> {
    crate::paths::open_url(machine::USBIP_PAGE)
}

#[tauri::command]
pub fn open_steamvr() -> Result<(), String> {
    crate::paths::open_url("steam://rungameid/250820")
}

/// Opens Steam's own install page for SteamVR (Steam asks the user to confirm).
#[tauri::command]
pub fn open_steamvr_install() -> Result<(), String> {
    crate::paths::open_url("steam://install/250820")
}
