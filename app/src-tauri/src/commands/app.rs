use super::poisoned;
use crate::state::engine::{EngineView, Phase};
use crate::state::{headsets, AppState, Library, Settings};
use serde::Serialize;
use tauri::{State, WebviewWindow};

use crate::state::launch::LaunchView;

#[derive(Serialize)]
#[serde(tag = "stage", rename_all = "camelCase")]
pub enum Pairing {
    Idle,
    /// Advertising; the user picks this PC in the headset's Air Link list.
    Waiting,
    AwaitingConfirmation {
        code: String,
    },
}

#[derive(Serialize)]
pub struct Headsets {
    paired: Vec<headsets::Headset>,
    pairing: Pairing,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    library: Library,
    headsets: Headsets,
    engine: EngineView,
    settings: Settings,
    settings_problem: Option<String>,
    setup_step: u8,
    launch: LaunchView,
}

pub fn headsets_view(state: &AppState) -> Result<(Headsets, EngineView), String> {
    let engine = state.engine.view();
    let mut paired: Vec<_> = headsets::paired()?.into_iter().collect();
    for h in &mut paired {
        h.connected = engine.phase == Phase::Streaming;
    }
    let pairing = match (engine.pairing, engine.phase, &engine.code) {
        (true, Phase::AwaitingConfirmation, Some(code)) => {
            Pairing::AwaitingConfirmation { code: code.clone() }
        }
        (true, Phase::Starting | Phase::Waiting, _) => Pairing::Waiting,
        _ => Pairing::Idle,
    };
    Ok((Headsets { paired, pairing }, engine))
}

#[tauri::command]
pub fn get_snapshot(state: State<'_, AppState>) -> Result<Snapshot, String> {
    let (headsets, engine) = headsets_view(&state)?;
    Ok(Snapshot {
        library: state.library.read().map_err(poisoned)?.clone(),
        headsets,
        engine,
        settings: state.settings.read().map_err(poisoned)?.clone(),
        settings_problem: state.settings_problem.lock().map_err(poisoned)?.clone(),
        setup_step: state.setup_step.lock().map_err(poisoned)?.get(),
        launch: state.launch.lock().map_err(poisoned)?.view(),
    })
}

/// Read through a command so the webview needs no extra window permission.
#[tauri::command]
pub fn is_window_maximized(window: WebviewWindow) -> Result<bool, String> {
    window.is_maximized().map_err(|e| e.to_string())
}
