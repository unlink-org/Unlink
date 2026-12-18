//! Start with the user's session (per-user, no administrator rights).

pub fn set(enabled: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if cfg!(windows) {
        use std::process::Command;
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        let status = if enabled {
            Command::new("reg")
                .args(["add", key, "/v", "Unlink", "/t", "REG_SZ", "/f", "/d"])
                .arg(format!("\"{}\"", exe.display()))
                .status()
        } else {
            Command::new("reg")
                .args(["delete", key, "/v", "Unlink", "/f"])
                .status()
        }
        .map_err(|e| e.to_string())?;
        // Deleting a value that is not there is fine.
        if status.success() || !enabled {
            Ok(())
        } else {
            Err("could not change the start-with-Windows setting".into())
        }
    } else {
        let home = std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))
            })
            .ok_or("cannot locate the autostart folder")?;
        let file = home.join("autostart").join("unlink.desktop");
        if enabled {
            std::fs::create_dir_all(file.parent().unwrap_or(&home)).map_err(|e| e.to_string())?;
            let text = format!(
                "[Desktop Entry]\nType=Application\nName=Unlink\nExec=\"{}\"\nX-GNOME-Autostart-enabled=true\n",
                exe.display()
            );
            std::fs::write(&file, text).map_err(|e| e.to_string())
        } else {
            match std::fs::remove_file(&file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                _ => Ok(()),
            }
        }
    }
}
