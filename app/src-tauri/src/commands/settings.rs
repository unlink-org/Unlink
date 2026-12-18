use super::poisoned;
use crate::state::{settings, AppState, Settings, SettingsPatch};
use tauri::State;

fn persist(state: &AppState, s: &Settings) -> Result<(), String> {
    let dir = crate::paths::config_dir().ok_or("cannot locate the settings folder")?;
    settings::save(&dir, s)?;
    *state.settings_problem.lock().map_err(poisoned)? = None;
    Ok(())
}

#[tauri::command]
pub fn update_settings(
    state: State<'_, AppState>,
    patch: SettingsPatch,
) -> Result<Settings, String> {
    let mut current = state.settings.write().map_err(poisoned)?;
    let before = current.launch_at_startup;
    let mut next = current.clone();
    next.apply(patch)?;
    if next.launch_at_startup != before {
        crate::startup::set(next.launch_at_startup)?;
    }
    persist(&state, &next)?;
    *current = next.clone();
    Ok(next)
}

#[tauri::command]
pub fn reset_settings(state: State<'_, AppState>) -> Result<Settings, String> {
    let mut current = state.settings.write().map_err(poisoned)?;
    let next = Settings::default();
    if current.launch_at_startup {
        crate::startup::set(false)?;
    }
    persist(&state, &next)?;
    *current = next.clone();
    Ok(next)
}
