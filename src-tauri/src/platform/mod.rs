//! Everything that differs between Windows, Mac and Linux lives here:
//! where Claude keeps its files, and how to open a link or a folder.
//! Adding a new platform means filling in this file, nothing else.

use std::path::PathBuf;
use std::process::Command;

/// Claude Code's own folder (`~/.claude`), shared by the terminal and the desktop app.
/// Honours `CLAUDE_CONFIG_DIR` if the person set it.
pub fn claude_home() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("CLAUDE_CONFIG_DIR") {
        return Some(PathBuf::from(dir));
    }
    dirs::home_dir().map(|h| h.join(".claude"))
}

/// Folders where the desktop app keeps its list of Code sessions
/// (each holds `claude-code-sessions/<account>/<org>/local_*.json`).
pub fn desktop_data_dirs() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();

    #[cfg(target_os = "windows")]
    {
        // Confirmed on Windows 11: %LOCALAPPDATA%\Claude-Data\claude_<id>\
        if let Some(local) = dirs::data_local_dir() {
            let base = local.join("Claude-Data");
            if let Ok(rd) = std::fs::read_dir(&base) {
                for e in rd.flatten() {
                    let p = e.path();
                    let name = e.file_name().to_string_lossy().to_string();
                    if p.is_dir() && name.starts_with("claude") {
                        roots.push(p);
                    }
                }
            }
        }
        // Older installs kept data in %APPDATA%\Claude.
        if let Some(roaming) = dirs::config_dir() {
            roots.push(roaming.join("Claude"));
        }
    }

    #[cfg(target_os = "macos")]
    {
        // Not yet confirmed on a Mac: check before the Mac release.
        if let Some(home) = dirs::home_dir() {
            roots.push(home.join("Library/Application Support/Claude"));
        }
    }

    #[cfg(target_os = "linux")]
    {
        // Not yet confirmed on Linux: check before the Linux release.
        if let Some(cfg) = dirs::config_dir() {
            roots.push(cfg.join("Claude"));
        }
    }

    roots
        .into_iter()
        .map(|r| r.join("claude-code-sessions"))
        .filter(|p| p.is_dir())
        .collect()
}

/// Opens a `claude://` link with whatever the system registered for it.
pub fn open_url(url: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let result = Command::new("explorer.exe").arg(url).spawn();
    #[cfg(target_os = "macos")]
    let result = Command::new("open").arg(url).spawn();
    #[cfg(target_os = "linux")]
    let result = Command::new("xdg-open").arg(url).spawn();

    result.map(|_| ()).map_err(|e| format!("Could not open the link: {e}"))
}

/// Opens a folder in the file manager (File Explorer on Windows).
pub fn open_folder(path: &str) -> Result<(), String> {
    if !std::path::Path::new(path).is_dir() {
        return Err(format!("The folder no longer exists: {path}"));
    }
    #[cfg(target_os = "windows")]
    let result = Command::new("explorer.exe").arg(path).spawn();
    #[cfg(target_os = "macos")]
    let result = Command::new("open").arg(path).spawn();
    #[cfg(target_os = "linux")]
    let result = Command::new("xdg-open").arg(path).spawn();

    result.map(|_| ()).map_err(|e| format!("Could not open the folder: {e}"))
}

/// Turns a process start time as Claude records it (`procStart`) into
/// seconds since 1970, so a re-used process number can be told apart.
/// On Windows Claude records a FILETIME (100 ns steps since 1601).
pub fn proc_start_to_unix_secs(proc_start: &str) -> Option<u64> {
    let raw: u64 = proc_start.parse().ok()?;
    #[cfg(target_os = "windows")]
    {
        (raw / 10_000_000).checked_sub(11_644_473_600)
    }
    #[cfg(not(target_os = "windows"))]
    {
        // Format on other systems not yet checked: skip this extra test there.
        let _ = raw;
        None
    }
}

// ---------- docking to the screen edge ----------

#[cfg(target_os = "windows")]
mod dock_windows;
#[cfg(target_os = "windows")]
pub use dock_windows::{dock_left, in_strip, maximize_claude_beside, mouse_button_down, undock, visible_width};

// Not built yet for Mac and Linux: the dock button reports this.
#[cfg(not(target_os = "windows"))]
pub fn dock_left(_hwnd: isize, _width: i32) -> Result<(), String> {
    Err("Docking isn't available on this system yet.".into())
}
#[cfg(not(target_os = "windows"))]
pub fn undock(_hwnd: isize) {}
#[cfg(not(target_os = "windows"))]
pub fn visible_width(_hwnd: isize) -> Option<i32> {
    None
}
#[cfg(not(target_os = "windows"))]
pub fn mouse_button_down() -> bool {
    false
}
#[cfg(not(target_os = "windows"))]
pub fn in_strip(_hwnd: isize, _width: i32) -> bool {
    true
}
#[cfg(not(target_os = "windows"))]
pub fn maximize_claude_beside(_own: isize) -> usize {
    0
}
