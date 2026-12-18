use super::poisoned;
use crate::state::{AppState, Library};
use tauri::State;

#[tauri::command]
pub async fn refresh_library(state: State<'_, AppState>) -> Result<Library, String> {
    // Scanning reads many folders: do it off the main thread, on a copy.
    let mut fresh = state.library.read().map_err(poisoned)?.clone();
    let fresh = tauri::async_runtime::spawn_blocking(move || {
        fresh.refresh();
        fresh
    })
    .await
    .map_err(|e| e.to_string())?;
    *state.library.write().map_err(poisoned)? = fresh.clone();
    Ok(fresh)
}

/// Cover art for one game, if Steam has it on this PC.
#[tauri::command]
pub async fn game_art(id: String, hero: bool) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::state::library::art(&crate::state::library::steam_roots(), &id, hero)
    })
    .await
    .map_err(|e| e.to_string())
}
