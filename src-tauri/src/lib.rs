//! App wiring: the commands the window can call, the tray icon, docking,
//! and "close hides to tray". The real work lives in the other files:
//! - `sources/`   reads Claude's files (read-only)
//! - `sorter`     Active / Recent / Archive and reminders
//! - `overrides`  sessions moved to Recent / Archive by hand
//! - `reminders`  REMINDERS.md parsing
//! - `settings`   the person's settings
//! - `platform/`  everything that differs between Windows, Mac and Linux

mod model;
mod overrides;
mod platform;
mod reminders;
mod settings;
mod sorter;
mod sources;

use chrono::Local;
use overrides::Moves;
use settings::Settings;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, RunEvent, State, WebviewWindow, WindowEvent};

struct AppState {
    settings: Mutex<Settings>,
    settings_path: PathBuf,
    moves: Mutex<Moves>,
    moves_path: PathBuf,
}

/// Runs in the background (async) so the window never freezes while files are read.
#[tauri::command]
async fn get_overview(app: AppHandle, state: State<'_, AppState>) -> Result<model::Overview, String> {
    let settings = state.settings.lock().unwrap().clone();
    if settings.docked {
        // Re-claim the screen strip in case Windows dropped it (e.g. Explorer restarted).
        let h = app.clone();
        let _ = app.run_on_main_thread(move || {
            let visible = h.get_webview_window("main").map(|w| w.is_visible().unwrap_or(false));
            if is_docked(&h) && visible == Some(true) {
                if let Some(hwnd) = h.get_webview_window("main").and_then(|w| hwnd_of(&w)) {
                    let _ = platform::dock_left(hwnd, settings.docked_width.max(200) as i32);
                }
            }
        });
    }
    let mut warnings = Vec::new();
    let sessions = sources::collect(&mut warnings);
    let now = Local::now();
    let scheduled = sources::scheduled::read(&platform::desktop_data_dirs(), &sessions, now, &mut warnings);
    let mut moves = state.moves.lock().unwrap();
    let before = moves.len();
    let mut overview =
        sorter::build(sessions, &settings, now.timestamp_millis(), now.date_naive(), warnings, &mut moves);
    overview.scheduled_tasks = scheduled;
    if moves.len() != before {
        // Some moves expired because those sessions were used again.
        let _ = overrides::save(&state.moves_path, &moves);
    }
    Ok(overview)
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
fn save_settings(state: State<AppState>, settings: Settings) -> Result<Settings, String> {
    let mut current = state.settings.lock().unwrap();
    // The settings form doesn't own the dock state; keep it as it is.
    let settings = Settings { docked: current.docked, docked_width: current.docked_width, ..settings }.clamped();
    settings.save(&state.settings_path)?;
    *current = settings.clone();
    Ok(settings)
}

/// Moves a session to "recent" or "archive" by hand; `None` hands it back to the automatic rules.
#[tauri::command]
fn move_session(state: State<AppState>, key: String, group: Option<String>) -> Result<(), String> {
    let mut moves = state.moves.lock().unwrap();
    match group.as_deref() {
        Some("recent") | Some("archive") | Some(overrides::REMOVED) => {
            moves.insert(
                key,
                overrides::Move { group: group.unwrap(), set_at_ms: Local::now().timestamp_millis() },
            );
        }
        None => {
            moves.remove(&key);
        }
        Some(other) => return Err(format!("Unknown group: {other}")),
    }
    overrides::save(&state.moves_path, &moves)
}

/// Accepts only ids made of letters, digits, `-` and `_`, so nothing
/// unexpected can be slipped into the link.
fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() < 200 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Opens a session in Claude: the desktop session itself if it has one,
/// otherwise resumes a terminal session, otherwise starts a new session in
/// the folder. Falls back to File Explorer if no link can be made.
/// The desktop session on screen in Claude right now (the one looked at last).
#[tauri::command]
async fn current_session() -> Option<String> {
    sources::desktop::current_session(&platform::desktop_data_dirs())
}

#[tauri::command]
fn open_session(desktop_id: Option<String>, cli_id: Option<String>, folder: String) -> Result<String, String> {
    if let Some(id) = desktop_id.filter(|i| safe_id(i)) {
        // The desktop app shows a Code session at the in-app address
        // /epitaxy/<session id> ("epitaxy" is the Code tab's internal name).
        // (`claude://code/<id>` only works for cloud sessions; Claude logs
        // "unrecognized code path" for local ones.)
        platform::open_url(&format!("claude://claude.ai/epitaxy/{id}"))?;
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

// ---------- docking ----------

/// Until this time (ms since 1970) resize events are ignored: docking itself
/// resizes the window a few times while it settles.
static DOCK_SETTLING_UNTIL: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

fn now_ms() -> i64 {
    Local::now().timestamp_millis()
}

#[cfg(target_os = "windows")]
fn hwnd_of(w: &WebviewWindow) -> Option<isize> {
    w.hwnd().ok().map(|h| h.0 as isize)
}
#[cfg(not(target_os = "windows"))]
fn hwnd_of(_w: &WebviewWindow) -> Option<isize> {
    None
}

/// Docks the window to the left screen edge, using the saved width or,
/// the first time, the width it has now. With `fit_claude`, Claude's window
/// is then maximized so it fills the rest of the screen (if that setting is on).
fn dock_window(app: &AppHandle, fit_claude: bool) -> Result<(), String> {
    let w = app.get_webview_window("main").ok_or("No window")?;
    let hwnd = hwnd_of(&w).ok_or("Docking isn't available on this system yet.")?;
    let state = app.state::<AppState>();
    // Read the saved width, then let go of the settings lock before moving the
    // window: moving it sends a resize event, whose handler needs the lock too.
    let saved_width = state.settings.lock().unwrap().docked_width;
    DOCK_SETTLING_UNTIL.store(now_ms() + 2000, std::sync::atomic::Ordering::Relaxed);
    let _ = w.unmaximize();
    let width = match saved_width {
        0 => platform::visible_width(hwnd).unwrap_or(360).clamp(200, 1200),
        saved => saved as i32,
    };
    let _ = w.set_decorations(false);
    platform::dock_left(hwnd, width)?;
    // Removing the title bar finishes a moment later and nudges the window, and
    // Windows may re-arrange snapped windows when the strip is reserved. So put
    // the window back in its strip again shortly afterwards.
    let handle = app.clone();
    std::thread::spawn(move || {
        for (i, delay_ms) in [150u64, 800].into_iter().enumerate() {
            std::thread::sleep(std::time::Duration::from_millis(delay_ms));
            let h = handle.clone();
            let last = i == 1;
            let _ = handle.run_on_main_thread(move || {
                if !is_docked(&h) {
                    return;
                }
                let _ = platform::dock_left(hwnd, width);
                // Once the strip is settled, let Claude fill the rest of the screen.
                let wanted = h.state::<AppState>().settings.lock().unwrap().maximize_claude_on_dock;
                if last && fit_claude && wanted {
                    platform::maximize_claude_beside(hwnd);
                }
            });
        }
    });
    let mut settings = state.settings.lock().unwrap();
    settings.docked = true;
    settings.docked_width = width as u32;
    settings.save(&state.settings_path)
}

/// Gives the screen strip back. `remember` = false keeps "docked" switched on
/// (used when hiding to the tray, so showing the window docks it again).
fn undock_window(app: &AppHandle, remember: bool) -> Result<(), String> {
    let w = app.get_webview_window("main").ok_or("No window")?;
    if let Some(hwnd) = hwnd_of(&w) {
        platform::undock(hwnd);
    }
    if remember {
        let state = app.state::<AppState>();
        let mut settings = state.settings.lock().unwrap();
        if settings.docked {
            settings.docked = false;
            settings.save(&state.settings_path)?;
            let _ = w.set_decorations(true);
            // Resize once the title bar is back, or the change can be lost.
            let w2 = w.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(200));
                let _ = w2.set_size(LogicalSize::new(380.0, 820.0));
            });
        }
    }
    Ok(())
}

#[tauri::command]
fn set_docked(app: AppHandle, docked: bool) -> Result<bool, String> {
    if docked {
        dock_window(&app, true)?;
    } else {
        undock_window(&app, true)?;
    }
    let _ = app.emit("dock-changed", docked);
    Ok(docked)
}

#[tauri::command]
fn hide_window(app: AppHandle) {
    hide_main(&app);
}

fn is_docked(app: &AppHandle) -> bool {
    app.state::<AppState>().settings.lock().unwrap().docked
}

/// If the window should be docked but Windows has pushed it out of its strip
/// (or changed its size), dock it again at the saved width.
fn back_into_strip(app: &AppHandle) {
    if now_ms() < DOCK_SETTLING_UNTIL.load(std::sync::atomic::Ordering::Relaxed) || !is_docked(app) {
        return;
    }
    let Some(w) = app.get_webview_window("main") else { return };
    if !w.is_visible().unwrap_or(false) || w.is_minimized().unwrap_or(false) {
        return;
    }
    let Some(hwnd) = hwnd_of(&w) else { return };
    let width = app.state::<AppState>().settings.lock().unwrap().docked_width.max(200) as i32;
    if !platform::in_strip(hwnd, width) {
        let _ = dock_window(app, false);
    }
}

/// Every half minute, checks the docked window is still in its strip, in case
/// Windows moved it without telling (e.g. while the screen was asleep).
fn watch_dock(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(30));
        let h = app.clone();
        let _ = app.run_on_main_thread(move || back_into_strip(&h));
    });
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_skip_taskbar(true); // the tray icon stands in for a taskbar button
        if is_docked(app) {
            let _ = dock_window(app, true);
        }
        let _ = w.set_focus();
    }
}

fn hide_main(app: &AppHandle) {
    if is_docked(app) {
        let _ = undock_window(app, false); // free the screen strip while hidden
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
}

/// The app used to be called "Claude Folder Organizer" and kept its files in
/// a folder of that name. Copies them over once, so settings and moves survive
/// the rename. The old folder is left as it was.
fn bring_over_old_files(config_dir: &std::path::Path) {
    let Some(old_dir) = config_dir.parent().map(|p| p.join("com.claudefolderorganizer.organizer")) else {
        return;
    };
    if !old_dir.is_dir() || config_dir.join("settings.json").exists() {
        return;
    }
    let _ = std::fs::create_dir_all(config_dir);
    for name in ["settings.json", "moves.json"] {
        let from = old_dir.join(name);
        if from.is_file() {
            let _ = std::fs::copy(&from, config_dir.join(name));
        }
    }
}

pub fn run() {
    let app = tauri::Builder::default()
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            bring_over_old_files(&config_dir);
            let settings_path = config_dir.join("settings.json");
            let moves_path = config_dir.join("moves.json");
            app.manage(AppState {
                settings: Mutex::new(Settings::load(&settings_path)),
                settings_path,
                moves: Mutex::new(overrides::load(&moves_path)),
                moves_path,
            });

            let show = MenuItem::with_id(app, "show", "Show FolderHelper", true, None::<&str>)?;
            let dock = MenuItem::with_id(app, "dock", "Dock to left edge", true, None::<&str>)?;
            let undock = MenuItem::with_id(app, "undock", "Undock", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &dock, &undock, &quit])?;
            TrayIconBuilder::with_id("main-tray")
                .icon(app.default_window_icon().cloned().expect("app icon"))
                .tooltip("FolderHelper")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_main(app),
                    "dock" => {
                        show_main(app);
                        let _ = set_docked(app.clone(), true);
                    }
                    "undock" => {
                        let _ = set_docked(app.clone(), false);
                    }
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
                            Some(w) if w.is_visible().unwrap_or(false) => hide_main(app),
                            _ => show_main(app),
                        }
                    }
                })
                .build(app)?;

            // Docked last time: dock again on start.
            if is_docked(app.handle()) {
                let _ = dock_window(app.handle(), true);
            }
            watch_dock(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| match event {
            // Closing the window hides it to the tray; "Quit" in the tray menu exits.
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                hide_main(window.app_handle());
            }
            // Windows moved the docked window (screen woke up, display added
            // or removed): put it back in its strip.
            WindowEvent::Moved(_) => {
                back_into_strip(window.app_handle());
            }
            // Dragging the edge of the docked window changes the docked width.
            WindowEvent::Resized(_) => {
                if now_ms() < DOCK_SETTLING_UNTIL.load(std::sync::atomic::Ordering::Relaxed) {
                    return;
                }
                let app = window.app_handle();
                let Some(hwnd) = app.get_webview_window("main").and_then(|w| hwnd_of(&w)) else { return };
                // Compare the width you see (not counting Windows' invisible
                // border) with the saved width, so the dock doesn't feed itself.
                let seen = platform::visible_width(hwnd).unwrap_or(0).max(0) as u32;
                // Only the width changed while you hold the mouse button (you
                // dragged the right edge): keep the new width. Anything else
                // was Windows (for example at start-up): back into the strip.
                if !platform::mouse_button_down() || !platform::in_strip(hwnd, seen as i32) {
                    back_into_strip(app);
                    return;
                }
                let new_width = {
                    let state = app.state::<AppState>();
                    let s = state.settings.lock().unwrap();
                    let changed = s.docked && seen > 0 && seen.abs_diff(s.docked_width) > 2;
                    changed.then_some(seen.clamp(200, 1200))
                };
                if let Some(width) = new_width {
                    let state = app.state::<AppState>();
                    state.settings.lock().unwrap().docked_width = width;
                    let _ = dock_window(app, false);
                }
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            get_overview,
            current_session,
            get_settings,
            save_settings,
            move_session,
            open_session,
            open_folder,
            new_session_in,
            set_docked,
            hide_window
        ])
        .build(tauri::generate_context!())
        .expect("error while starting FolderHelper");

    app.run(|app, event| {
        // Always give the screen strip back when the app exits.
        if let RunEvent::Exit = event {
            let _ = undock_window(app, false);
        }
    });
}
