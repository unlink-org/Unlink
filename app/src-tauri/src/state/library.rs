//! The Steam library: installed games, with the ones that look like VR games marked.

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Serialize, PartialEq, Eq, Debug)]
pub struct Game {
    /// The Steam app id (digits only).
    pub id: String,
    pub title: String,
    pub source: &'static str,
    /// The install folder ships an OpenVR or OpenXR runtime library.
    pub vr: bool,
}

#[derive(Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    pub games: Vec<Game>,
    pub refreshed_at_ms: u64,
    pub revision: u32,
    /// Why the library is empty, when it is.
    pub note: Option<String>,
}

const STEAMVR_APP: &str = "250820";

impl Library {
    pub fn refresh(&mut self) {
        let (games, note) = scan(&steam_roots());
        self.games = games;
        self.note = note;
        self.refreshed_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
        self.revision = self.revision.wrapping_add(1);
    }
}

pub fn steam_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if cfg!(windows) {
        for var in ["ProgramFiles(x86)", "ProgramFiles"] {
            if let Some(p) = std::env::var_os(var) {
                roots.push(PathBuf::from(p).join("Steam"));
            }
        }
        if let Some(p) = steam_path_from_registry() {
            roots.insert(0, p);
        }
    } else if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        roots.push(home.join(".local/share/Steam"));
        roots.push(home.join(".steam/steam"));
        roots.push(home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
    }
    roots
}

fn steam_path_from_registry() -> Option<PathBuf> {
    let out = std::process::Command::new("reg")
        .args(["query", r"HKCU\Software\Valve\Steam", "/v", "SteamPath"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().find(|l| l.contains("SteamPath"))?;
    let value = line.split("REG_SZ").nth(1)?.trim();
    (!value.is_empty()).then(|| PathBuf::from(value))
}

/// Every `"key" "value"` pair on a line of a Valve text file.
fn pairs(text: &str) -> impl Iterator<Item = (String, String)> + '_ {
    text.lines().filter_map(|line| {
        let mut parts = line.split('"').skip(1).step_by(2);
        let key = parts.next()?;
        let value = parts.next()?;
        Some((key.to_string(), value.replace("\\\\", "\\")))
    })
}

fn library_folders(root: &Path) -> Vec<PathBuf> {
    let mut folders = vec![root.to_path_buf()];
    if let Ok(text) = std::fs::read_to_string(root.join("steamapps").join("libraryfolders.vdf")) {
        for (k, v) in pairs(&text) {
            if k == "path" {
                let p = PathBuf::from(v);
                if !folders.contains(&p) {
                    folders.push(p);
                }
            }
        }
    }
    folders
}

fn ships_vr_runtime(dir: &Path, depth: u8, budget: &mut u32) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        if *budget == 0 {
            return false;
        }
        *budget -= 1;
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if matches!(
            name.as_str(),
            "openvr_api.dll" | "libopenvr_api.so" | "openxr_loader.dll" | "libopenxr_loader.so"
        ) {
            return true;
        }
        if depth > 0
            && entry.file_type().is_ok_and(|t| t.is_dir())
            && ships_vr_runtime(&entry.path(), depth - 1, budget)
        {
            return true;
        }
    }
    false
}

/// Installed Steam games. Games that look like VR games come first.
pub fn scan(roots: &[PathBuf]) -> (Vec<Game>, Option<String>) {
    let Some(root) = roots.iter().find(|r| r.join("steamapps").is_dir()) else {
        return (Vec::new(), Some("Steam was not found on this PC.".into()));
    };
    let mut games: Vec<Game> = Vec::new();
    for folder in library_folders(root) {
        let apps = folder.join("steamapps");
        let Ok(entries) = std::fs::read_dir(&apps) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(entry.path()) else {
                continue;
            };
            let (mut id, mut title, mut dir) = (None, None, None);
            for (k, v) in pairs(&text) {
                match k.as_str() {
                    "appid" => id = Some(v),
                    "name" => title = Some(v),
                    "installdir" => dir = Some(v),
                    _ => {}
                }
            }
            let (Some(id), Some(title)) = (id, title) else {
                continue;
            };
            let tool = id == STEAMVR_APP
                || title.starts_with("Steamworks Common")
                || title.starts_with("Proton")
                || title.starts_with("Steam Linux Runtime");
            if tool || !id.chars().all(|c| c.is_ascii_digit()) || games.iter().any(|g| g.id == id) {
                continue;
            }
            let install = dir.map(|d| apps.join("common").join(d));
            if install.as_ref().is_none_or(|p| !p.is_dir()) {
                continue; // not fully installed
            }
            let mut budget = 3000;
            let vr = install.is_some_and(|p| ships_vr_runtime(&p, 3, &mut budget));
            games.push(Game {
                id,
                title,
                source: "steam",
                vr,
            });
        }
    }
    games.sort_by(|a, b| {
        b.vr.cmp(&a.vr)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    (games, None)
}

/// Cover art Steam keeps on this PC for an installed game, as a `data:` address for the page.
/// `hero` asks for the wide banner, otherwise the 16:9 header. `None` when Steam has no file.
pub fn art(roots: &[PathBuf], id: &str, hero: bool) -> Option<String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let wanted: &[&str] = if hero {
        &["library_hero.jpg", "library_header.jpg", "header.jpg"]
    } else {
        &["header.jpg", "library_header.jpg", "library_hero.jpg"]
    };
    let root = roots
        .iter()
        .find(|r| r.join("appcache").join("librarycache").is_dir())?;
    let base = root.join("appcache").join("librarycache").join(id);
    for name in wanted {
        // Newer Steam clients keep each file in a folder named by a hash.
        let mut candidates = vec![base.join(name)];
        if let Ok(entries) = std::fs::read_dir(&base) {
            candidates.extend(
                entries
                    .flatten()
                    .filter(|e| e.path().is_dir())
                    .map(|e| e.path().join(name)),
            );
        }
        for file in candidates {
            if let Ok(meta) = std::fs::metadata(&file) {
                if meta.is_file() && meta.len() < 3_000_000 {
                    if let Ok(bytes) = std::fs::read(&file) {
                        return Some(format!("data:image/jpeg;base64,{}", base64(&bytes)));
                    }
                }
            }
        }
    }
    None
}

fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= chunk.len() {
                char::from(T[(n >> (18 - 6 * i) & 63) as usize])
            } else {
                '='
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("unlink-lib-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn finds_installed_games_and_marks_vr() {
        let root = temp("scan");
        let apps = root.join("steamapps");
        std::fs::create_dir_all(apps.join("common/VrGame/Game_Data/Plugins")).unwrap();
        std::fs::create_dir_all(apps.join("common/FlatGame")).unwrap();
        std::fs::write(
            apps.join("common/VrGame/Game_Data/Plugins/openvr_api.dll"),
            b"",
        )
        .unwrap();
        std::fs::write(
            apps.join("appmanifest_10.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"10\"\n\t\"name\"\t\t\"Vr Game\"\n\t\"installdir\"\t\t\"VrGame\"\n}\n",
        )
        .unwrap();
        std::fs::write(
            apps.join("appmanifest_20.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"20\"\n\t\"name\"\t\t\"Alpha Flat\"\n\t\"installdir\"\t\t\"FlatGame\"\n}\n",
        )
        .unwrap();
        std::fs::write(
            apps.join("appmanifest_250820.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"250820\"\n\t\"name\"\t\t\"SteamVR\"\n\t\"installdir\"\t\t\"SteamVR\"\n}\n",
        )
        .unwrap();
        let (games, note) = scan(std::slice::from_ref(&root));
        assert!(note.is_none());
        let names: Vec<_> = games.iter().map(|g| (g.title.as_str(), g.vr)).collect();
        assert_eq!(names, vec![("Vr Game", true), ("Alpha Flat", false)]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn art_is_read_from_the_library_cache_and_ids_are_checked() {
        let root = temp("art");
        let dir = root.join("appcache/librarycache/10/abcdef");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("header.jpg"), [1u8, 2, 3, 4]).unwrap();
        let roots = [root.clone()];
        assert_eq!(
            art(&roots, "10", false).as_deref(),
            Some("data:image/jpeg;base64,AQIDBA==")
        );
        assert_eq!(
            art(&roots, "10", true).as_deref(),
            Some("data:image/jpeg;base64,AQIDBA==")
        );
        assert_eq!(art(&roots, "../10", false), None);
        assert_eq!(art(&roots, "11", false), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_missing_steam_is_explained() {
        let (games, note) = scan(&[std::env::temp_dir().join("unlink-no-such-steam")]);
        assert!(games.is_empty());
        assert!(note.unwrap().contains("Steam was not found"));
    }
}
