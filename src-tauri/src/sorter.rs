//! Turns the raw session list into what the window shows: filtered,
//! sorted into Active / Recent / Archive, with reminders attached.

use crate::model::{Overview, Reminder, SessionEntry};
use crate::overrides::{self, Moves};
use crate::reminders;
use crate::settings::Settings;
use chrono::{DateTime, Local, NaiveDate, TimeZone};
use std::collections::HashMap;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// Active = open now or used today; Recent = used within the cutoff; else Archive.
pub fn group_for(s: &SessionEntry, now_ms: i64, today: NaiveDate, cutoff_days: u32) -> &'static str {
    let used_today = Local
        .timestamp_millis_opt(s.last_active_ms)
        .single()
        .map(|t: DateTime<Local>| t.date_naive() == today)
        .unwrap_or(false);
    if s.open_now || used_today {
        "active"
    } else if now_ms - s.last_active_ms <= cutoff_days as i64 * DAY_MS {
        "recent"
    } else {
        "archive"
    }
}

/// Scheduled tasks start a new session on every run. Keep only the newest
/// run of each task, and remember how many older ones were folded in.
fn fold_scheduled_runs(sessions: Vec<SessionEntry>) -> Vec<SessionEntry> {
    let mut newest: HashMap<String, SessionEntry> = HashMap::new();
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut out = Vec::new();
    for s in sessions {
        let Some(task) = s.scheduled_task.clone() else {
            out.push(s);
            continue;
        };
        *counts.entry(task.clone()).or_default() += 1;
        match newest.get(&task) {
            Some(prev) if prev.last_active_ms >= s.last_active_ms && !s.open_now => {}
            _ => {
                newest.insert(task, s);
            }
        }
    }
    for (task, mut s) in newest {
        s.older_runs = counts.get(&task).copied().unwrap_or(1) - 1;
        out.push(s);
    }
    out
}

pub fn build(
    sessions: Vec<SessionEntry>,
    settings: &Settings,
    now_ms: i64,
    today: NaiveDate,
    warnings: Vec<String>,
    moves: &mut Moves,
) -> Overview {
    let mut list: Vec<SessionEntry> = sessions
        .into_iter()
        .filter(|s| settings.show_archived_in_claude || !s.archived_in_claude)
        .filter(|s| settings.show_scheduled_runs || s.scheduled_task.is_none())
        .collect();
    list = fold_scheduled_runs(list);

    for s in list.iter_mut() {
        // Removed from the list by hand: stays removed until "Show again".
        if overrides::is_removed(moves, &s.key, s.scheduled_task.as_deref()) {
            s.group = overrides::REMOVED.to_string();
            s.moved_by_hand = true;
            continue;
        }
        let natural = group_for(s, now_ms, today, settings.cutoff_days);
        let (group, applied) = overrides::apply(natural, s.last_active_ms, moves.get(&s.key));
        s.group = group;
        match applied {
            Some(true) => s.moved_by_hand = true,
            Some(false) => {
                moves.remove(&s.key); // used again since the move: back to automatic
            }
            None => {}
        }
    }
    list.sort_by(|a, b| b.last_active_ms.cmp(&a.last_active_ms));

    // Reminders belong to a folder. Show them beside the folder's most
    // recently used session, so a busy folder doesn't repeat them on every row.
    let mut due: Vec<Reminder> = Vec::new();
    let mut seen_folders: HashMap<String, ()> = HashMap::new();
    for s in list.iter_mut() {
        if s.group == overrides::REMOVED {
            continue; // reminders go on a row you can still see
        }
        let key = s.folder.to_lowercase();
        if seen_folders.insert(key, ()).is_some() {
            continue;
        }
        let all = reminders::read_folder(&s.folder, today, settings.reminder_days);
        due.extend(all.iter().filter(|r| r.status != "later").cloned());
        s.reminders = all;
    }
    due.sort_by_key(|r| r.days_until);

    Overview { generated_at_ms: now_ms, sessions: list, due_reminders: due, scheduled_tasks: vec![], warnings }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(last: i64, open: bool) -> SessionEntry {
        SessionEntry {
            key: "k".into(),
            title: "t".into(),
            folder: "f".into(),
            last_active_ms: last,
            open_now: open,
            busy: false,
            source: "desktop".into(),
            desktop_id: None,
            cli_id: None,
            scheduled_task: None,
            older_runs: 0,
            archived_in_claude: false,
            moved_by_hand: false,
            group: String::new(),
            reminders: vec![],
        }
    }

    #[test]
    fn groups_by_age() {
        let now = Local::now();
        let now_ms = now.timestamp_millis();
        let today = now.date_naive();
        assert_eq!(group_for(&entry(now_ms, false), now_ms, today, 3), "active");
        assert_eq!(group_for(&entry(now_ms - 10 * DAY_MS, true), now_ms, today, 3), "active");
        assert_eq!(group_for(&entry(now_ms - 2 * DAY_MS, false), now_ms, today, 3), "recent");
        assert_eq!(group_for(&entry(now_ms - 4 * DAY_MS, false), now_ms, today, 3), "archive");
        assert_eq!(group_for(&entry(now_ms - 4 * DAY_MS, false), now_ms, today, 7), "recent");
    }

    #[test]
    fn folds_scheduled_runs_to_newest() {
        let mut a = entry(100, false);
        a.scheduled_task = Some("nightly".into());
        a.key = "old".into();
        let mut b = entry(200, false);
        b.scheduled_task = Some("nightly".into());
        b.key = "new".into();
        let out = fold_scheduled_runs(vec![a, b, entry(50, false)]);
        assert_eq!(out.len(), 2);
        let run = out.iter().find(|s| s.scheduled_task.is_some()).unwrap();
        assert_eq!(run.key, "new");
        assert_eq!(run.older_runs, 1);
    }
}

/// Prints what the organizer would show for this computer's real data.
/// Run with: cargo test real_data -- --ignored --nocapture
#[cfg(test)]
#[test]
#[ignore]
fn real_data() {
    let mut warnings = Vec::new();
    let sessions = crate::sources::collect(&mut warnings);
    let now = Local::now();
    let o = build(sessions, &Settings::default(), now.timestamp_millis(), now.date_naive(), warnings, &mut Moves::new());
    for s in &o.sessions {
        let when = Local.timestamp_millis_opt(s.last_active_ms).single().map(|t| t.format("%m-%d %H:%M").to_string()).unwrap_or_default();
        println!("{:8} {:5} {} {:<45.45} {} {}", s.group, if s.open_now { "OPEN" } else { "" }, when, s.title, s.source, s.folder);
    }
    println!("due reminders: {}  warnings: {:?}", o.due_reminders.len(), o.warnings);
    if let Ok(path) = std::env::var("OVERVIEW_JSON") {
        std::fs::write(path, serde_json::to_string(&o).unwrap()).unwrap();
    }
}
