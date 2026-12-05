//! App wiring: the commands the window can call, the tray icon, and
//! "close hides to tray". The real work lives in the other files:
//! - `sources/`   reads Claude's files (read-only)
//! - `sorter`     Active / Recent / Archive and reminders
//! - `reminders`  REMINDERS.md parsing
//! - `settings`   the person's settings
//! - `platform`   everything that differs between Windows, Mac and Linux

mod model;
mod platform;
mod reminders;
mod settings;
mod sorter;
mod sources;

use chrono::Local;
use settings::Settings;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, State, WindowEvent};

struct AppState {
    settings: Mutex<Settings>,
    settings_path: PathBuf,
}

/// Runs in the background (async) so the window never freezes while files are read.
#[tauri::command]
async fn get_overview(state: State<'_, AppState>) -> Result<model::Overview, String> {
    let settings = state.settings.lock().unwrap().clone();
    let mut warnings = Vec::new();
    let sessions = sources::collect(&mut warnings);
    let now = Local::now();
    Ok(sorter::build(sessions, &settings, now.timestamp_millis(), now.date_naive(), warnings))
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
fn save_settings(state: State<AppState>, settings: Settings) -> Result<Settings, String> {
    let settings = settings.clamped();
    settings.save(&state.settings_path)?;
    *state.settings.lock().unwrap() = settings.clone();
    Ok(settings)
}

/// Accepts only ids made of letters, digits, `-` and `_`, so nothing
/// unexpected can be slipped into the link.
fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() < 200 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Opens a session in Claude: the desktop session itself if it has one,
/// otherwise resumes a terminal session, otherwise starts a new session in
/// the folder. Falls back to File Explorer if no link can be made.
#[tauri::command]
fn open_session(desktop_id: Option<String>, cli_id: Option<String>, folder: String) -> Result<String, String> {
    if let Some(id) = desktop_id.filter(|i| safe_id(i)) {
        platform::open_url(&format!("claude://code/{id}"))?;
        return Ok("claude".into());
    }
    if let Some(id) = cli_id.filter(|i| safe_id(i)) {
        platform::open_url(&format!("claude://resume?session={id}"))?;
        return Ok("claude".into());
    }
    if std::path::Path::new(&folder).is_dir() {
        let url = format!("claude://code/new?folder={}", urlencoding::encode(&folder));
        if platform::open_url(&url).is_ok() {
            return Ok("claude".into());
        }
    }
    platform::open_folder(&folder)?;
    Ok("explorer".into())
}

#[tauri::command]
fn open_folder(folder: String) -> Result<(), String> {
    platform::open_folder(&folder)
}

/// Starts a fresh Claude Code session in the folder.
#[tauri::command]
fn new_session_in(folder: String) -> Result<(), String> {
    if !std::path::Path::new(&folder).is_dir() {
        return Err(format!("The folder no longer exists: {folder}"));
    }
    platform::open_url(&format!("claude://code/new?folder={}", urlencoding::encode(&folder)))
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            let settings_path = config_dir.join("settings.json");
            app.manage(AppState {
                settings: Mutex::new(Settings::load(&settings_path)),
                settings_path,
            });

            let show = MenuItem::with_id(app, "show", "Show organizer", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &quit])?;
            TrayIconBuilder::with_id("main-tray")
                .icon(app.default_window_icon().cloned().expect("app icon"))
                .tooltip("Claude Folder Organizer")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_main(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        match app.get_webview_window("main") {
                            Some(w) if w.is_visible().unwrap_or(false) => {
                                let _ = w.hide();
                            }
                            _ => show_main(app),
                        }
                    }
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window hides it to the tray; "Quit" in the tray menu exits.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_overview,
            get_settings,
            save_settings,
            open_session,
            open_folder,
            new_session_in
        ])
        .run(tauri::generate_context!())
        .expect("error while running the organizer");
}
