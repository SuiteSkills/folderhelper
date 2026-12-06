//! Sessions the person moved by hand ("Move to Recent", "Move to Archive").
//! Saved as `moves.json` in this app's own folder, never in Claude's files.
//!
//! A move only ever pushes a session further down (Active → Recent → Archive),
//! and it lasts until the session is used again: any activity after the move
//! puts the session back under the automatic rules.
//!
//! "Remove from list" is kept here too, as the group `removed`. It only hides
//! the row in this app (Claude's files are never touched) and it lasts until
//! you choose "Show again". For a scheduled task it covers every run, past and
//! future, so a nightly job doesn't come back each morning.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Move {
    /// "recent" or "archive"
    pub group: String,
    /// When the move was made (milliseconds since 1970).
    pub set_at_ms: i64,
}

/// Session key → the move made on it.
pub type Moves = HashMap<String, Move>;

/// The group for rows removed from the list.
pub const REMOVED: &str = "removed";

/// What a removal is saved under: the scheduled task (all its runs) if the
/// session is a scheduled run, otherwise the session itself.
pub fn removal_key(session_key: &str, scheduled_task: Option<&str>) -> String {
    match scheduled_task {
        Some(task) => format!("task:{task}"),
        None => session_key.to_string(),
    }
}

pub fn is_removed(moves: &Moves, session_key: &str, scheduled_task: Option<&str>) -> bool {
    moves
        .get(&removal_key(session_key, scheduled_task))
        .is_some_and(|m| m.group == REMOVED)
}

pub fn rank(group: &str) -> u8 {
    match group {
        "active" => 0,
        "recent" => 1,
        _ => 2,
    }
}

pub fn load(path: &Path) -> Moves {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save(path: &Path, moves: &Moves) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(moves).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| format!("Could not save the move: {e}"))
}

/// The group to show, given the automatic group and any move. Returns the
/// group and whether the move is what put it there.
/// `None` for the move means it no longer applies (the session was used since).
pub fn apply(natural: &str, last_active_ms: i64, m: Option<&Move>) -> (String, Option<bool>) {
    let Some(m) = m else { return (natural.to_string(), None) };
    if last_active_ms > m.set_at_ms {
        return (natural.to_string(), Some(false)); // stale: used again since the move
    }
    if rank(&m.group) > rank(natural) {
        (m.group.clone(), Some(true))
    } else {
        // The automatic rules already put it at least this far down.
        (natural.to_string(), Some(true))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mv(group: &str, at: i64) -> Move {
        Move { group: group.into(), set_at_ms: at }
    }

    #[test]
    fn move_pushes_down_until_used_again() {
        assert_eq!(apply("active", 100, Some(&mv("archive", 200))).0, "archive");
        assert_eq!(apply("active", 100, Some(&mv("recent", 200))).0, "recent");
        // Used again after the move: automatic again, and the move is stale.
        assert_eq!(apply("active", 300, Some(&mv("archive", 200))), ("active".into(), Some(false)));
    }

    #[test]
    fn removal_covers_every_run_of_a_scheduled_task() {
        let mut moves = Moves::new();
        moves.insert("task:nightly".into(), mv(REMOVED, 100));
        assert!(is_removed(&moves, "local_run1", Some("nightly")));
        assert!(is_removed(&moves, "local_run2_tomorrow", Some("nightly")));
        assert!(!is_removed(&moves, "local_other", None));
        moves.insert("local_once".into(), mv(REMOVED, 100));
        assert!(is_removed(&moves, "local_once", None));
    }

    #[test]
    fn move_never_pulls_up() {
        assert_eq!(apply("archive", 100, Some(&mv("recent", 200))).0, "archive");
    }
}
