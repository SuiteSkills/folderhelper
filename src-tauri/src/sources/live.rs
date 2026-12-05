//! Finds Claude Code sessions that are running right now, from
//! `~/.claude/sessions/<process number>.json`. A file only counts if its
//! process is still running (old files can be left behind after a crash).
//! Read-only: files are opened for reading and never written.

use serde::Deserialize;
use std::path::Path;
use sysinfo::{Pid, ProcessesToUpdate, System};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawLive {
    pid: Option<u32>,
    session_id: Option<String>,
    host_session_id: Option<String>,
    cwd: Option<String>,
    status: Option<String>,
    proc_start: Option<String>,
    updated_at: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct LiveSession {
    pub cli_id: Option<String>,
    pub desktop_id: Option<String>,
    pub folder: Option<String>,
    pub busy: bool,
    pub updated_ms: Option<i64>,
}

pub fn read(claude_home: &Path) -> Vec<LiveSession> {
    let Ok(rd) = std::fs::read_dir(claude_home.join("sessions")) else { return Vec::new() };

    let mut raws = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        // Only `<pid>.json`; the `.key` files beside them hold tokens and are never opened.
        if p.extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        if let Ok(text) = std::fs::read_to_string(&p) {
            if let Ok(r) = serde_json::from_str::<RawLive>(&text) {
                raws.push(r);
            }
        }
    }

    let pids: Vec<Pid> = raws.iter().filter_map(|r| r.pid).map(Pid::from_u32).collect();
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::Some(&pids), true);

    raws.into_iter()
        .filter(|r| {
            let Some(pid) = r.pid else { return false };
            let Some(proc_) = sys.process(Pid::from_u32(pid)) else { return false };
            // Guard against Windows re-using the process number for something else.
            match r.proc_start.as_deref().and_then(crate::platform::proc_start_to_unix_secs) {
                Some(expected) => proc_.start_time().abs_diff(expected) <= 5,
                None => true,
            }
        })
        .map(|r| LiveSession {
            cli_id: r.session_id,
            desktop_id: r.host_session_id,
            folder: r.cwd,
            busy: r.status.as_deref() == Some("busy"),
            updated_ms: r.updated_at,
        })
        .collect()
}
