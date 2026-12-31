//! The shapes of data passed around the app and sent to the window.

use serde::Serialize;

/// One Claude Code session, as the organizer shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionEntry {
    /// Stable id for the window to use (desktop id, else terminal id).
    pub key: String,
    pub title: String,
    /// Project folder the session ran in.
    pub folder: String,
    /// Last time anything happened in the session (milliseconds since 1970).
    pub last_active_ms: i64,
    /// A Claude process for this session is running right now.
    pub open_now: bool,
    /// Claude is working on a reply right now.
    pub busy: bool,
    /// "desktop" (listed in the desktop app) or "terminal" (terminal only).
    pub source: String,
    /// Desktop app session id, like `local_…`.
    pub desktop_id: Option<String>,
    /// Claude Code session id (the history file's name).
    pub cli_id: Option<String>,
    /// Set when this session is a scheduled task's run.
    pub scheduled_task: Option<String>,
    /// How many earlier runs of the same scheduled task were folded into this row.
    pub older_runs: usize,
    /// Archived by hand in the desktop app's sidebar.
    pub archived_in_claude: bool,
    /// Put in its group by the person ("Move to Recent/Archive"), not by the rules.
    pub moved_by_hand: bool,
    /// "active", "recent", "archive" or "removed" (hidden by hand). Filled in by the sorter.
    pub group: String,
    /// Reminders shown beside this row (only on the newest session of a folder).
    pub reminders: Vec<Reminder>,
}

/// One dated line from a REMINDERS.md file.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    /// "YYYY-MM-DD"
    pub date: String,
    pub text: String,
    pub folder: String,
    /// Negative when overdue.
    pub days_until: i64,
    /// "overdue", "today", "soon" or "later".
    pub status: String,
}

/// One of Claude's scheduled tasks.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledTask {
    pub id: String,
    pub title: String,
    pub folder: String,
    /// How often, in words: "Every day", "Every Monday", "Once".
    pub repeats: String,
    /// `None` when paused, or when the schedule couldn't be understood.
    pub next_run_ms: Option<i64>,
    pub last_run_ms: Option<i64>,
    pub paused: bool,
    /// Its newest run is working right now.
    pub running: bool,
    /// The newest run's session, for opening it.
    pub desktop_id: Option<String>,
    pub cli_id: Option<String>,
}

/// Everything the window needs for one refresh.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub generated_at_ms: i64,
    pub sessions: Vec<SessionEntry>,
    /// All reminders that are overdue, due today or due soon, soonest first.
    pub due_reminders: Vec<Reminder>,
    /// Claude's scheduled tasks, soonest first.
    pub scheduled_tasks: Vec<ScheduledTask>,
    /// Problems worth showing (a file that could not be read, etc.).
    pub warnings: Vec<String>,
}
