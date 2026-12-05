//! Reads Claude Code's history files in `~/.claude/projects/<folder>/<id>.jsonl`.
//! These exist for both terminal and desktop sessions. We only look at the
//! start of a file (for its folder and title) and the end (for the time of the
//! last message); the conversation itself is never shown.
//! Read-only: files are opened for reading and never written.

use chrono::DateTime;
use serde::Deserialize;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// How much of the start of each history file to scan for the folder and title.
const HEAD_BYTES: u64 = 256 * 1024;
/// How much of the end of each history file to scan for the last message time.
const TAIL_BYTES: u64 = 256 * 1024;

#[derive(Debug, Clone)]
pub struct HistoryFile {

    pub path: PathBuf,
    pub folder: Option<String>,
    pub title: Option<String>,
    /// When the file last changed on disk. Not trusted on its own: files can be
    /// touched without anyone using the session (e.g. by a clean-up pass).
    pub modified_ms: i64,
}

/// One line of a history file; only these fields are looked at.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    #[serde(rename = "type")]
    kind: Option<String>,
    cwd: Option<String>,
    custom_title: Option<String>,
    timestamp: Option<String>,
}

/// Lists every history file, keyed by session id. Cheap: no file is opened.
pub fn read(claude_home: &Path) -> HashMap<String, HistoryFile> {
    let mut out = HashMap::new();
    let Ok(dirs) = std::fs::read_dir(claude_home.join("projects")) else { return out };
    for dir in dirs.flatten() {
        let Ok(files) = std::fs::read_dir(dir.path()) else { continue };
        for f in files.flatten() {
            let path = f.path();
            if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                continue;
            }
            let cli_id = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
            let modified_ms = f
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            out.insert(cli_id, HistoryFile { path, folder: None, title: None, modified_ms });
        }
    }
    out
}

/// Fills in folder and title by scanning the start of the file.
/// Only needed for terminal-only sessions; desktop records already have both.
pub fn fill_details(h: &mut HistoryFile) {
    let Ok(file) = std::fs::File::open(&h.path) else { return };
    let mut buf = Vec::new();
    if file.take(HEAD_BYTES).read_to_end(&mut buf).is_err() {
        return;
    }
    for raw in String::from_utf8_lossy(&buf).lines() {
        let Ok(line) = serde_json::from_str::<Line>(raw) else { continue };
        if h.folder.is_none() {
            h.folder = line.cwd.filter(|c| !c.is_empty());
        }
        if line.kind.as_deref() == Some("custom-title") {
            if let Some(t) = line.custom_title.filter(|t| !t.trim().is_empty()) {
                h.title = Some(t);
            }
        }
    }
}

/// The time of the newest message in the file (milliseconds since 1970),
/// read from the end of the file. None if no dated line was found.
pub fn last_message_ms(h: &HistoryFile) -> Option<i64> {
    let mut file = std::fs::File::open(&h.path).ok()?;
    let len = file.metadata().ok()?.len();
    let start = len.saturating_sub(TAIL_BYTES);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut buf = Vec::new();
    file.read_to_end(&mut buf).ok()?;
    let text = String::from_utf8_lossy(&buf);
    let mut lines = text.lines();
    if start > 0 {
        lines.next(); // first line is probably cut in half
    }
    lines
        .filter_map(|raw| serde_json::from_str::<Line>(raw).ok())
        .filter_map(|l| l.timestamp)
        .filter_map(|t| DateTime::parse_from_rfc3339(&t).ok())
        .map(|t| t.timestamp_millis())
        .max()
}
