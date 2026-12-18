//! User settings, saved as JSON in the per-user config folder.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    Efficient,
    Balanced,
    Sharp,
}

impl Quality {
    /// Render and stream size of one eye. 1920x2080 and 2064x2208 were run in real SteamVR at
    /// 120 Hz; the sharp size has only been checked by the encoder probe.
    pub fn eye_size(self) -> (u32, u32) {
        match self {
            Quality::Efficient => (1920, 2080),
            Quality::Balanced => (2064, 2208),
            Quality::Sharp => (2304, 2464),
        }
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub launch_at_startup: bool,
    /// Wait for the paired headset whenever the app is open.
    pub auto_listen: bool,
    pub bitrate_mbps: u16,
    pub refresh_rate_hz: u16,
    pub quality: Quality,
    /// Headset audio as PC sound devices.
    pub audio: bool,
    pub microphone: bool,
    /// Extra pixels for the centre of the picture, percent (experimental).
    pub sharp_centre: u8,
    /// The first-run setup has been shown once.
    pub onboarded: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            launch_at_startup: false,
            auto_listen: true,
            bitrate_mbps: 150,
            refresh_rate_hz: 90,
            quality: Quality::Balanced,
            audio: true,
            microphone: true,
            sharp_centre: 0,
            onboarded: false,
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SettingsPatch {
    pub launch_at_startup: Option<bool>,
    pub auto_listen: Option<bool>,
    pub bitrate_mbps: Option<u16>,
    pub refresh_rate_hz: Option<u16>,
    pub quality: Option<Quality>,
    pub audio: Option<bool>,
    pub microphone: Option<bool>,
    pub sharp_centre: Option<u8>,
    pub onboarded: Option<bool>,
}

impl Settings {
    /// Validates the whole patch before changing anything.
    pub fn apply(&mut self, p: SettingsPatch) -> Result<(), String> {
        if p.bitrate_mbps.is_some_and(|v| !(10..=200).contains(&v)) {
            return Err("bit rate must be 10-200 Mb/s".into());
        }
        if p.refresh_rate_hz
            .is_some_and(|v| ![72, 80, 90, 120].contains(&v))
        {
            return Err("refresh rate must be 72, 80, 90 or 120 Hz".into());
        }
        if p.sharp_centre.is_some_and(|v| v > 100) {
            return Err("centre sharpness must be 0-100".into());
        }
        macro_rules! set {
            ($($f:ident),*) => { $(if let Some(v) = p.$f { self.$f = v; })* };
        }
        set!(
            launch_at_startup,
            auto_listen,
            bitrate_mbps,
            refresh_rate_hz,
            quality,
            audio,
            microphone,
            sharp_centre,
            onboarded
        );
        Ok(())
    }

    /// The options the server engine starts with.
    pub fn session_args(&self, audio_available: bool) -> unlink_server::cli::SessionArgs {
        let mut a = unlink_server::cli::SessionArgs::for_app();
        a.refresh_hz = u32::from(self.refresh_rate_hz);
        a.video_mbps = Some(u32::from(self.bitrate_mbps));
        a.eye_size = Some(self.quality.eye_size());
        a.audio = self.audio && audio_available;
        a.no_mic = !self.microphone;
        a.sharp_centre = (self.sharp_centre > 0).then_some(i32::from(self.sharp_centre));
        a
    }
}

fn file(dir: &Path) -> PathBuf {
    dir.join("settings.json")
}

/// Settings from `dir`; defaults when the file is missing, and also when it cannot be read
/// (the bad file is left alone and the problem is returned so the caller can say so).
pub fn load(dir: &Path) -> (Settings, Option<String>) {
    match std::fs::read_to_string(file(dir)) {
        Ok(text) => match serde_json::from_str::<Settings>(&text) {
            Ok(s) => (s, None),
            Err(e) => (
                Settings::default(),
                Some(format!(
                    "settings.json is not valid ({e}); defaults are used"
                )),
            ),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Settings::default(), None),
        Err(e) => (
            Settings::default(),
            Some(format!("cannot read settings.json: {e}")),
        ),
    }
}

/// Writes through a temporary file so a crash never leaves half a file.
pub fn save(dir: &Path, s: &Settings) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create the settings folder: {e}"))?;
    let tmp = dir.join("settings.json.tmp");
    let text = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, text).map_err(|e| format!("cannot save settings: {e}"))?;
    std::fs::rename(&tmp, file(dir)).map_err(|e| format!("cannot save settings: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_changes_only_given_fields() {
        let mut s = Settings::default();
        s.apply(SettingsPatch {
            audio: Some(false),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(
            s,
            Settings {
                audio: false,
                ..Settings::default()
            }
        );
    }

    #[test]
    fn invalid_patch_is_atomic() {
        let mut s = Settings::default();
        let patch = SettingsPatch {
            audio: Some(false),
            bitrate_mbps: Some(9999),
            ..Default::default()
        };
        assert!(s.apply(patch).is_err());
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn saved_settings_round_trip_and_missing_fields_default() {
        let dir = std::env::temp_dir().join(format!("unlink-settings-test-{}", std::process::id()));
        let s = Settings {
            bitrate_mbps: 120,
            quality: Quality::Sharp,
            ..Settings::default()
        };
        save(&dir, &s).unwrap();
        assert_eq!(load(&dir), (s, None));
        std::fs::write(file(&dir), r#"{"audio": false}"#).unwrap();
        assert_eq!(
            load(&dir).0,
            Settings {
                audio: false,
                ..Settings::default()
            }
        );
        std::fs::write(file(&dir), "not json").unwrap();
        assert!(load(&dir).1.is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn session_args_follow_the_settings() {
        let s = Settings {
            sharp_centre: 40,
            microphone: false,
            ..Settings::default()
        };
        let a = s.session_args(true);
        assert_eq!(a.eye_size, Some((2064, 2208)));
        assert_eq!(a.sharp_centre, Some(40));
        assert!(a.audio && a.no_mic && a.driver_link);
        assert!(!s.session_args(false).audio);
    }
}
