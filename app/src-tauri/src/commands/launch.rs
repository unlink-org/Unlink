use super::poisoned;
use crate::state::launch::LaunchView;
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub fn start_launch(state: State<'_, AppState>, game_id: String) -> Result<LaunchView, String> {
    let known = state
        .library
        .read()
        .map_err(poisoned)?
        .games
        .iter()
        .any(|g| g.id == game_id);
    if !known {
        return Err("unknown game".into());
    }
    crate::paths::open_url(&format!("steam://rungameid/{game_id}"))?;
    let mut launch = state.launch.lock().map_err(poisoned)?;
    launch.start(game_id);
    Ok(launch.view())
}

#[tauri::command]
pub fn get_launch(state: State<'_, AppState>) -> Result<LaunchView, String> {
    Ok(state.launch.lock().map_err(poisoned)?.view())
}

#[tauri::command]
pub fn cancel_launch(state: State<'_, AppState>) -> Result<LaunchView, String> {
    let mut launch = state.launch.lock().map_err(poisoned)?;
    launch.clear();
    Ok(launch.view())
}
