mod commands;
mod paths;
mod startup;
mod state;

use tauri::{image::Image, Manager, Theme, WebviewWindow};

const ICON_LIGHT: &[u8] = include_bytes!("../icons/app-light.png");
const ICON_DARK: &[u8] = include_bytes!("../icons/app-dark.png");

/// Window and taskbar icon that matches the OS theme.
fn apply_icon(window: &WebviewWindow, theme: Theme) {
    let bytes = if theme == Theme::Dark {
        ICON_DARK
    } else {
        ICON_LIGHT
    };
    if let Ok(icon) = Image::from_bytes(bytes) {
        let _ = window.set_icon(icon);
    }
}

/// `--register-driver` and `--unregister-driver`: used by the installer and uninstaller, no window.
fn installer_command() -> Option<i32> {
    let flag = std::env::args().nth(1)?;
    let result = match flag.as_str() {
        "--register-driver" => state::machine::install_driver(None),
        "--unregister-driver" => match state::machine::bundled_driver(None) {
            Some(dir) => unlink_server::setup::remove_driver(&dir),
            None => Ok("no driver folder next to the program".into()),
        },
        _ => return None,
    };
    // Never fail the installer over SteamVR: the exit code is only informational.
    Some(i32::from(result.is_err()))
}

pub fn run() {
    if let Some(code) = installer_command() {
        std::process::exit(code);
    }
    // One copy at a time: a second one would fight the first over the network ports. The port
    // is only a lock; nothing is ever sent to it.
    let _single = match std::net::TcpListener::bind(("127.0.0.1", 47653)) {
        Ok(l) => l,
        Err(_) => return,
    };
    tauri::Builder::default()
        .manage(state::AppState::default())
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                apply_icon(&window, window.theme().unwrap_or(Theme::Dark));
            }
            let handle = app.handle().clone();
            let state = app.state::<state::AppState>();
            if let Ok(dir) = app.path().resource_dir() {
                *state.resource_dir.lock().unwrap_or_else(|p| p.into_inner()) = Some(dir);
            }
            if let Some(dir) = paths::config_dir() {
                let (settings, problem) = state::settings::load(&dir);
                *state.settings.write().unwrap_or_else(|p| p.into_inner()) = settings;
                *state
                    .settings_problem
                    .lock()
                    .unwrap_or_else(|p| p.into_inner()) = problem;
            }
            state
                .library
                .write()
                .unwrap_or_else(|p| p.into_inner())
                .refresh();
            // After a first pairing the engine serves that one connection and ends; go back to
            // waiting for the paired headset.
            let after = handle.clone();
            state.engine.set_on_ended(move |mode, paired, _error| {
                if mode == unlink_server::pair_cmd::Mode::Pair && paired {
                    commands::headsets::restart_listening(&after);
                }
            });
            // Wait for the paired headset from the moment the app opens.
            let wanted = state
                .settings
                .read()
                .map(|s| s.auto_listen)
                .unwrap_or(false);
            if wanted && state::headsets::paired().ok().flatten().is_some() {
                std::thread::spawn(move || {
                    let state = handle.state::<state::AppState>();
                    let _ = commands::headsets::start_run(&state);
                });
            }
            Ok(())
        })
        .on_window_event(|window, event| match event {
            tauri::WindowEvent::ThemeChanged(theme) => {
                if let Some(w) = window.app_handle().get_webview_window(window.label()) {
                    apply_icon(&w, *theme);
                }
            }
            tauri::WindowEvent::Destroyed => {
                // Let go of the ports and the SteamVR link when the window closes.
                window.app_handle().state::<state::AppState>().engine.stop();
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            commands::app::get_snapshot,
            commands::app::is_window_maximized,
            commands::library::refresh_library,
            commands::library::game_art,
            commands::headsets::start_pairing,
            commands::headsets::confirm_pairing,
            commands::headsets::cancel_pairing,
            commands::headsets::connect_headset,
            commands::headsets::disconnect_headset,
            commands::headsets::forget_headset,
            commands::setup::set_setup_step,
            commands::setup::check_setup,
            commands::setup::install_driver,
            commands::setup::add_firewall_rule,
            commands::setup::open_audio_driver_page,
            commands::setup::open_steamvr,
            commands::setup::open_steamvr_install,
            commands::settings::update_settings,
            commands::settings::reset_settings,
            commands::launch::start_launch,
            commands::launch::get_launch,
            commands::launch::cancel_launch,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start Unlink");
}
