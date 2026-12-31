//! Reads the desktop app's list of Code sessions (what its sidebar shows).
//! Read-only: files are opened for reading and never written.

use serde::Deserialize;
use std::path::{Path, PathBuf};

/// The few fields we use from each `local_*.json` record. Everything else
/// in the file is ignored.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawRecord {
    session_id: Option<String>,
    cli_session_id: Option<String>,
    cwd: Option<String>,
    title: Option<String>,
    last_activity_at: Option<i64>,
    created_at: Option<i64>,
    is_archived: Option<bool>,
    scheduled_task_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DesktopSession {
    pub desktop_id: String,
    pub cli_id: Option<String>,
    pub folder: String,
    pub title: String,
    pub last_active_ms: i64,
    pub archived: bool,
    pub scheduled_task: Option<String>,
}

/// Finds every `local_*.json` under the given `claude-code-sessions` folders.
fn record_files(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in roots {
        // Layout: claude-code-sessions/<account>/<org>/local_<id>.json
        for account in read_dirs(root) {
            for org in read_dirs(&account) {
                if let Ok(rd) = std::fs::read_dir(&org) {
                    for e in rd.flatten() {
                        let name = e.file_name().to_string_lossy().to_string();
                        if name.starts_with("local_") && name.ends_with(".json") {
                            out.push(e.path());
                        }
                    }
                }
            }
        }
    }
    out
}

pub(super) fn read_dirs(p: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(p)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect())
        .unwrap_or_default()
}

pub fn read(roots: &[PathBuf], warnings: &mut Vec<String>) -> Vec<DesktopSession> {
    let mut out = Vec::new();
    let mut failed = 0;
    for file in record_files(roots) {
        let parsed = std::fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str::<RawRecord>(&text).ok());
        let Some(r) = parsed else {
            failed += 1;
            continue;
        };
        let stem = file.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let Some(folder) = r.cwd.filter(|c| !c.is_empty()) else { continue };
        let title = r
            .title
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| super::folder_name(&folder));
        out.push(DesktopSession {
            desktop_id: r.session_id.unwrap_or(stem),
            cli_id: r.cli_session_id,
            folder,
            title,
            last_active_ms: r.last_activity_at.or(r.created_at).unwrap_or(0),
            archived: r.is_archived.unwrap_or(false),
            scheduled_task: r.scheduled_task_id,
        });
    }
    if failed > 0 {
        warnings.push(format!(
            "{failed} desktop session file(s) could not be read; they may be mid-save and should show next refresh."
        ));
    }
    out
}

// ---------- which session is on screen in Claude ----------

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::SystemTime;

/// Per file: when it was last saved, and the session id and focus time read from it.
type FocusCache = HashMap<PathBuf, (SystemTime, String, i64)>;
static FOCUS_CACHE: Mutex<Option<FocusCache>> = Mutex::new(None);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FocusRecord {
    session_id: Option<String>,
    last_focused_at: Option<i64>,
}

/// The desktop session you looked at most recently in Claude, which is the
/// one on screen now. Cheap to call often: a file is only re-read when it
/// has been saved since the last call.
pub fn current_session(roots: &[PathBuf]) -> Option<String> {
    let mut guard = FOCUS_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let cache = guard.get_or_insert_with(HashMap::new);
    let files = record_files(roots);
    cache.retain(|path, _| files.contains(path));
    for file in files {
        let Ok(modified) = std::fs::metadata(&file).and_then(|m| m.modified()) else { continue };
        if cache.get(&file).is_some_and(|(seen, _, _)| *seen == modified) {
            continue;
        }
        let parsed = std::fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str::<FocusRecord>(&text).ok());
        // A file caught mid-save is tried again next time.
        let Some(r) = parsed else { continue };
        let stem = file.file_stem().unwrap_or_default().to_string_lossy().to_string();
        cache.insert(file, (modified, r.session_id.unwrap_or(stem), r.last_focused_at.unwrap_or(0)));
    }
    cache
        .values()
        .filter(|(_, _, focused)| *focused > 0)
        .max_by_key(|(_, _, focused)| *focused)
        .map(|(_, id, _)| id.clone())
}
