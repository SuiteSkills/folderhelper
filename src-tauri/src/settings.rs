//! The person's settings, saved as `settings.json` in this app's own folder
//! (on Windows: %APPDATA%\com.folderhelper.desktop\). Never in Claude's folders.

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Sessions idle longer than this many days go to Archive.
    pub cutoff_days: u32,
    /// How often the list refreshes on its own.
    pub refresh_minutes: u32,
    /// A reminder counts as "due soon" this many days ahead.
    pub reminder_days: u32,
    /// Also list sessions you archived in Claude's own sidebar.
    pub show_archived_in_claude: bool,
    /// List scheduled-task runs (only the newest run of each task is shown).
    pub show_scheduled_runs: bool,
    /// The window is docked to the left edge of the screen (Windows side bar).
    pub docked: bool,
    /// Width of the docked window in screen pixels; 0 = use the window's width when docking.
    pub docked_width: u32,
    /// When docking, maximize Claude's window so it fills the rest of the screen.
    pub maximize_claude_on_dock: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            cutoff_days: 3,
            refresh_minutes: 5,
            reminder_days: 3,
            show_archived_in_claude: false,
            show_scheduled_runs: true,
            docked: false,
            docked_width: 0,
            maximize_claude_on_dock: true,
        }
    }
}

impl Settings {
    /// Keeps every number in a sensible range.
    pub fn clamped(mut self) -> Self {
        self.cutoff_days = self.cutoff_days.clamp(1, 365);
        self.refresh_minutes = self.refresh_minutes.clamp(1, 120);
        self.reminder_days = self.reminder_days.clamp(0, 60);
        if self.docked_width != 0 {
            self.docked_width = self.docked_width.clamp(200, 1200);
        }
        self
    }

    pub fn load(path: &Path) -> Settings {
        std::fs::read_to_string(path)
            .ok()
            // Some editors (and Windows PowerShell) start the file with an
            // invisible "byte order mark"; skip it so the file still reads.
            .and_then(|t| serde_json::from_str::<Settings>(t.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default()
            .clamped()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| format!("Could not save settings: {e}"))
    }
}
