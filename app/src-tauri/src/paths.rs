//! Per-user folders, from environment variables only.

use std::path::PathBuf;

/// The folder for the app's own settings.
pub fn config_dir() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    };
    base.map(|b| b.join("Unlink"))
}

/// Opens a `steam://` address or a web page with the system's handler. Only addresses this app
/// builds itself are passed in.
pub fn open_url(url: &str) -> Result<(), String> {
    use std::process::Command;
    let ok_scheme = url.starts_with("steam://") || url.starts_with("https://");
    if !ok_scheme
        || url
            .chars()
            .any(|c| c.is_whitespace() || c == '"' || c == '&' || c == '^')
    {
        return Err("that address cannot be opened".into());
    }
    let result = if cfg!(windows) {
        Command::new("explorer.exe").arg(url).spawn()
    } else if cfg!(target_os = "macos") {
        Command::new("open").arg(url).spawn()
    } else {
        Command::new("xdg-open").arg(url).spawn()
    };
    result
        .map(|_| ())
        .map_err(|e| format!("could not open {url}: {e}"))
}
