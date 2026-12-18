//! What this PC has, and the install actions the app can perform.

use serde::Serialize;
use std::path::{Path, PathBuf};
use unlink_server::{doctor::USBIP_URL, setup};

#[derive(Clone, Copy, Serialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Audio {
    /// usbip-win2 is installed.
    Ready,
    Missing,
    /// Installed but too old or incomplete.
    Broken,
    /// Not available on this system yet.
    Unsupported,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupView {
    pub platform: &'static str,
    /// The SteamVR driver can be installed on this system.
    pub driver_supported: bool,
    pub steamvr_found: bool,
    pub driver_bundled: bool,
    pub driver_registered: bool,
    pub firewall: bool,
    pub audio: Audio,
    pub problem: Option<String>,
}

fn platform() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

/// The driver folder shipped with the app: in its resources, or next to the executable.
pub fn bundled_driver(resource_dir: Option<&Path>) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok();
    if let Some(r) = resource_dir {
        for d in [r.join("driver").join("unlink"), r.join("unlink")] {
            if setup::find_driver_dir(Some(&d), None).is_ok_and(|f| f.is_some()) {
                return Some(d);
            }
        }
    }
    setup::find_driver_dir(None, exe.as_deref()).ok().flatten()
}

pub fn inspect(resource_dir: Option<&Path>) -> SetupView {
    let bundled = bundled_driver(resource_dir).is_some();
    let supported = cfg!(windows);
    let (facts, problem) = match setup::machine_facts() {
        Ok(f) => (f, None),
        Err(e) => (
            Default::default(),
            Some(format!("could not check this PC: {e}")),
        ),
    };
    let audio = if !supported {
        Audio::Unsupported
    } else if facts.usbip_exe && facts.usbip_driver {
        Audio::Ready
    } else if facts.usbip_exe || facts.usbip_driver {
        Audio::Broken
    } else {
        Audio::Missing
    };
    SetupView {
        platform: platform(),
        driver_supported: supported,
        steamvr_found: !facts.steamvr.is_empty(),
        driver_bundled: bundled,
        driver_registered: !facts.unlink_drivers.is_empty(),
        firewall: setup::firewall_rule_exists(),
        audio,
        problem,
    }
}

pub fn install_driver(resource_dir: Option<&Path>) -> Result<String, String> {
    let dir = bundled_driver(resource_dir)
        .ok_or("the driver files are missing from this installation")?;
    setup::install_driver(&dir)
}

pub fn add_firewall_rule() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    setup::add_firewall_rule(&exe)
}

pub const USBIP_PAGE: &str = USBIP_URL;
