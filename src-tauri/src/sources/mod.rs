//! Gathers sessions from Claude's own files and merges them into one list.
//!
//! Three sources, all read-only:
//! - `desktop`: the desktop app's sidebar list (titles, folders, last activity)
//! - `terminal`: Claude Code's history files (covers terminal-only sessions,
//!   and shows activity the desktop list has not caught up with)
//! - `live`: which sessions have a Claude process running right now
//!
//! `scheduled` reads Claude's scheduled tasks, for their own section.

pub mod desktop;
pub mod live;
pub mod scheduled;
pub mod terminal;

use crate::model::SessionEntry;
use crate::platform;
use std::collections::{HashMap, HashSet};

pub fn folder_name(folder: &str) -> String {
    std::path::Path::new(folder)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| folder.to_string())
}

/// Collects every session, merged and de-duplicated. Grouping and reminders
/// are added later by `sorter` and `reminders`.
pub fn collect(warnings: &mut Vec<String>) -> Vec<SessionEntry> {
    let Some(home) = platform::claude_home() else {
        warnings.push("Could not find your home folder.".into());
        return Vec::new();
    };
    if !home.is_dir() {
        warnings.push(format!("Claude Code's folder was not found at {}", home.display()));
    }

    let desktop_roots = platform::desktop_data_dirs();
    let desktop = desktop::read(&desktop_roots, warnings);
    let mut history = terminal::read(&home);
    let live = live::read(&home);

    let live_by_desktop: HashMap<&str, &live::LiveSession> = live
        .iter()
        .filter_map(|l| l.desktop_id.as_deref().map(|id| (id, l)))
        .collect();
    let live_by_cli: HashMap<&str, &live::LiveSession> = live
        .iter()
        .filter_map(|l| l.cli_id.as_deref().map(|id| (id, l)))
        .collect();

    let mut out = Vec::new();
    let mut claimed_cli: HashSet<String> = HashSet::new();

    for d in desktop {
        let mut last = d.last_active_ms;
        if let Some(cli) = &d.cli_id {
            claimed_cli.insert(cli.clone());
            // Only open the history file if it changed after the desktop's own
            // record, and then trust the time of its last message, not the file date.
            if let Some(h) = history.get(cli) {
                if h.modified_ms > last {
                    if let Some(t) = terminal::last_message_ms(h) {
                        last = last.max(t);
                    }
                }
            }
        }
        let live = live_by_desktop
            .get(d.desktop_id.as_str())
            .or_else(|| d.cli_id.as_deref().and_then(|c| live_by_cli.get(c)));
        if let Some(l) = live {
            if let Some(cli) = &l.cli_id {
                claimed_cli.insert(cli.clone());
            }
        }
        out.push(SessionEntry {
            key: d.desktop_id.clone(),
            title: d.title,
            folder: d.folder,
            last_active_ms: last,
            open_now: live.is_some(),
            busy: live.map(|l| l.busy).unwrap_or(false),
            source: "desktop".into(),
            desktop_id: Some(d.desktop_id),
            cli_id: d.cli_id,
            scheduled_task: d.scheduled_task,
            older_runs: 0,
            archived_in_claude: d.archived,
            moved_by_hand: false,
            group: String::new(),
            reminders: Vec::new(),
        });
    }

    // Terminal-only sessions: history files no desktop record points to.
    let unclaimed: Vec<String> =
        history.keys().filter(|k| !claimed_cli.contains(*k)).cloned().collect();
    for cli_id in unclaimed {
        let Some(h) = history.get_mut(&cli_id) else { continue };
        terminal::fill_details(h);
        let live = live_by_cli.get(cli_id.as_str());
        let folder = h
            .folder
            .clone()
            .or_else(|| live.and_then(|l| l.folder.clone()));
        let Some(folder) = folder else { continue };
        let last = terminal::last_message_ms(h)
            .unwrap_or(h.modified_ms)
            .max(live.and_then(|l| l.updated_ms).unwrap_or(0));
        out.push(SessionEntry {
            key: cli_id.clone(),
            title: h.title.clone().unwrap_or_else(|| format!("{} (terminal)", folder_name(&folder))),
            folder,
            last_active_ms: last,
            open_now: live.is_some(),
            busy: live.map(|l| l.busy).unwrap_or(false),
            source: "terminal".into(),
            desktop_id: None,
            cli_id: Some(cli_id),
            scheduled_task: None,
            older_runs: 0,
            archived_in_claude: false,
            moved_by_hand: false,
            group: String::new(),
            reminders: Vec::new(),
        });
    }

    out
}
