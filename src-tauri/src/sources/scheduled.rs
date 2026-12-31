//! Reads the desktop app's scheduled tasks (`scheduled-tasks.json`, kept
//! beside its session list) and works out when each one runs next.
//! Read-only, like everything in `sources/`.

use crate::model::{ScheduledTask, SessionEntry};
use chrono::{DateTime, Datelike, Days, Local, NaiveDate, TimeZone};
use serde_json::Value;
use std::path::{Path, PathBuf};

const FILE_NAME: &str = "scheduled-tasks.json";
/// How far ahead to look for the next run (covers 29 February).
const MAX_DAYS_AHEAD: u64 = 366 * 5;

/// Every task that will run again, or is paused. Soonest first, paused last.
/// One-time tasks that are finished are left out.
pub fn read(
    roots: &[PathBuf],
    sessions: &[SessionEntry],
    now: DateTime<Local>,
    warnings: &mut Vec<String>,
) -> Vec<ScheduledTask> {
    let mut out = Vec::new();
    for root in roots {
        for account in super::desktop::read_dirs(root) {
            for org in super::desktop::read_dirs(&account) {
                let file = org.join(FILE_NAME);
                if !file.is_file() {
                    continue;
                }
                match read_file(&file) {
                    Some(text) => out.extend(parse(&text, now)),
                    None => warnings.push("Claude's scheduled tasks could not be read; trying again next refresh.".into()),
                }
            }
        }
    }
    for t in out.iter_mut() {
        let newest = sessions
            .iter()
            .filter(|s| s.scheduled_task.as_deref() == Some(t.id.as_str()))
            .max_by_key(|s| s.last_active_ms);
        if let Some(s) = newest {
            t.running = s.busy;
            t.desktop_id = s.desktop_id.clone();
            t.cli_id = s.cli_id.clone();
        }
    }
    out.sort_by_key(|t| (t.paused, t.next_run_ms.unwrap_or(i64::MAX), t.title.to_lowercase()));
    out
}

fn read_file(file: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()
}

/// A moment saved either as milliseconds or as text like "2026-12-30T07:09:43.010Z".
fn moment(v: Option<&Value>) -> Option<i64> {
    match v? {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => DateTime::parse_from_rfc3339(s).ok().map(|t| t.timestamp_millis()),
        _ => None,
    }
}

fn parse(file: &Value, now: DateTime<Local>) -> Vec<ScheduledTask> {
    let Some(tasks) = file.get("scheduledTasks").and_then(Value::as_array) else { return Vec::new() };
    tasks.iter().filter_map(|t| parse_task(t, now)).collect()
}

fn parse_task(t: &Value, now: DateTime<Local>) -> Option<ScheduledTask> {
    let text = |key: &str| t.get(key).and_then(Value::as_str).filter(|s| !s.trim().is_empty());
    let id = text("id")?.to_string();
    let enabled = t.get("enabled").and_then(Value::as_bool).unwrap_or(true);
    let last_run_ms = moment(t.get("lastRunAt"));
    let (repeats, next_run_ms) = if let Some(cron) = text("cronExpression") {
        let parsed = Cron::parse(cron);
        let repeats = parsed.as_ref().map_or_else(|| cron.to_string(), Cron::describe);
        (repeats, parsed.and_then(|c| c.next_after(now)))
    } else {
        let at = moment(t.get("fireAt"));
        let done = matches!((at, last_run_ms), (Some(at), Some(last)) if last >= at);
        if !enabled || done {
            return None;
        }
        ("Once".to_string(), at)
    };
    Some(ScheduledTask {
        title: text("displayName").unwrap_or(&id).to_string(),
        folder: text("cwd").unwrap_or_default().to_string(),
        repeats,
        next_run_ms: next_run_ms.filter(|_| enabled),
        last_run_ms,
        paused: !enabled,
        running: false,
        desktop_id: None,
        cli_id: None,
        id,
    })
}

/// The usual five-part schedule: minute, hour, day of month, month, weekday.
/// Each part is kept as the list of values it allows.
struct Cron {
    minutes: Vec<u32>,
    hours: Vec<u32>,
    days: Vec<u32>,
    months: Vec<u32>,
    /// 0 = Sunday.
    weekdays: Vec<u32>,
    any_day: bool,
    any_weekday: bool,
}

impl Cron {
    fn parse(text: &str) -> Option<Cron> {
        let parts: Vec<&str> = text.split_whitespace().collect();
        let [minute, hour, day, month, weekday] = parts[..] else { return None };
        let mut weekdays: Vec<u32> = values(weekday, 0, 7)?.into_iter().map(|d| d % 7).collect();
        weekdays.sort_unstable();
        weekdays.dedup();
        Some(Cron {
            minutes: values(minute, 0, 59)?,
            hours: values(hour, 0, 23)?,
            days: values(day, 1, 31)?,
            months: values(month, 1, 12)?,
            weekdays,
            any_day: day.starts_with('*'),
            any_weekday: weekday.starts_with('*'),
        })
    }

    fn runs_on(&self, d: NaiveDate) -> bool {
        let day = self.days.contains(&d.day());
        let weekday = self.weekdays.contains(&d.weekday().num_days_from_sunday());
        self.months.contains(&d.month())
            // Standard cron: with both a day and a weekday given, either one counts.
            && if self.any_day || self.any_weekday { day && weekday } else { day || weekday }
    }

    fn next_after(&self, now: DateTime<Local>) -> Option<i64> {
        let today = now.date_naive();
        for ahead in 0..=MAX_DAYS_AHEAD {
            let date = today.checked_add_days(Days::new(ahead))?;
            if !self.runs_on(date) {
                continue;
            }
            for &h in &self.hours {
                for &m in &self.minutes {
                    // `earliest` is None for a time skipped when the clocks change.
                    let at = date.and_hms_opt(h, m, 0).and_then(|t| Local.from_local_datetime(&t).earliest());
                    if let Some(at) = at.filter(|at| *at > now) {
                        return Some(at.timestamp_millis());
                    }
                }
            }
        }
        None
    }

    fn describe(&self) -> String {
        const NAMES: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
        if self.hours.len() == 24 {
            return if self.minutes.len() == 1 { "Every hour".into() } else { "Many times an hour".into() };
        }
        let days = if self.months.len() < 12 {
            "Some months".to_string()
        } else if !self.any_day {
            if self.any_weekday && self.days.len() == 1 { "Every month".into() } else { "Some days".into() }
        } else if self.weekdays.len() == 7 {
            "Every day".into()
        } else if self.weekdays == [1, 2, 3, 4, 5] {
            "Weekdays".into()
        } else if let [one] = self.weekdays[..] {
            format!("Every {}", NAMES[one as usize])
        } else {
            self.weekdays.iter().map(|d| &NAMES[*d as usize][..3]).collect::<Vec<_>>().join(", ")
        };
        match self.hours.len() * self.minutes.len() {
            1 => days,
            n => format!("{days}, {n} times"),
        }
    }
}

/// The values one part allows: `*`, `5`, `1-5`, `*/15`, `1-9/2`, or a comma list of those.
fn values(part: &str, min: u32, max: u32) -> Option<Vec<u32>> {
    let mut out = Vec::new();
    for item in part.split(',') {
        let (range, step) = match item.split_once('/') {
            Some((r, s)) => (r, Some(s.parse::<u32>().ok().filter(|s| *s > 0)?)),
            None => (item, None),
        };
        let (from, to) = if range == "*" {
            (min, max)
        } else if let Some((a, b)) = range.split_once('-') {
            (a.parse().ok()?, b.parse().ok()?)
        } else {
            let one = range.parse().ok()?;
            (one, if step.is_some() { max } else { one })
        };
        if from < min || to > max || from > to {
            return None;
        }
        out.extend((from..=to).step_by(step.unwrap_or(1) as usize));
    }
    out.sort_unstable();
    out.dedup();
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn at(y: i32, m: u32, d: u32, h: u32, min: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(y, m, d, h, min, 0).single().unwrap()
    }

    fn next(cron: &str, now: DateTime<Local>) -> Option<DateTime<Local>> {
        let ms = Cron::parse(cron)?.next_after(now)?;
        Local.timestamp_millis_opt(ms).single()
    }

    #[test]
    fn finds_the_next_run() {
        let now = at(2026, 12, 30, 21, 0); // a Wednesday
        assert_eq!(next("7 21 * * *", now), Some(at(2026, 12, 30, 21, 7)));
        assert_eq!(next("0 21 * * *", now), Some(at(2026, 12, 31, 21, 0)));
        assert_eq!(next("40 6 * * 1", now), Some(at(2027, 1, 4, 6, 40)));
        assert_eq!(next("0 9 * * 7", now), Some(at(2027, 1, 3, 9, 0)));
        assert_eq!(next("*/15 * * * *", now), Some(at(2026, 12, 30, 21, 15)));
        assert_eq!(next("0 9 1 * *", now), Some(at(2027, 1, 1, 9, 0)));
        assert_eq!(next("0 9 15 * 5", now), Some(at(2027, 1, 1, 9, 0))); // 15th or a Friday
        assert_eq!(next("0 9 31 2 *", now), None);
        for bad in ["", "0 9 * *", "61 9 * * *", "0 9 * * MON", "*/0 * * * *"] {
            assert!(Cron::parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn says_how_often() {
        for (cron, words) in [
            ("0 1 * * *", "Every day"),
            ("0 8 * * 1", "Every Monday"),
            ("0 8 * * 1-5", "Weekdays"),
            ("0 8 * * 1,3", "Mon, Wed"),
            ("0 8,20 * * *", "Every day, 2 times"),
            ("5 * * * *", "Every hour"),
            ("0 9 1 * *", "Every month"),
        ] {
            assert_eq!(Cron::parse(cron).unwrap().describe(), words);
        }
    }

    #[test]
    fn keeps_paused_repeats_and_drops_finished_one_offs() {
        let now = at(2026, 12, 30, 21, 0);
        let soon = now.timestamp_millis() + 1000;
        let file = json!({ "scheduledTasks": [
            { "id": "nightly", "displayName": "Nightly", "cronExpression": "0 1 * * *", "enabled": true,
              "lastRunAt": "2026-12-30T07:09:43.010Z", "cwd": "C:\\p" },
            { "id": "paused", "cronExpression": "0 1 * * *", "enabled": false },
            { "id": "once", "fireAt": soon, "enabled": true },
            { "id": "once-done", "fireAt": 1000, "enabled": false },
            { "id": "once-ran", "fireAt": 1000, "enabled": true, "lastRunAt": "2026-12-30T07:09:43.010Z" },
            { "displayName": "no id" },
            "not a task"
        ]});
        let t = parse(&file, now);
        let ids: Vec<&str> = t.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, vec!["nightly", "paused", "once"]);
        assert_eq!(t[0].next_run_ms, Some(at(2026, 12, 31, 1, 0).timestamp_millis()));
        assert!(t[0].last_run_ms.is_some());
        assert!(t[1].paused && t[1].next_run_ms.is_none());
        assert_eq!(t[2].next_run_ms, Some(soon));
    }

    /// Prints your own tasks: cargo test real_schedule -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_schedule() {
        let mut warnings = Vec::new();
        let sessions = crate::sources::collect(&mut warnings);
        let tasks = read(&crate::platform::desktop_data_dirs(), &sessions, Local::now(), &mut warnings);
        for t in &tasks {
            let next = t.next_run_ms.and_then(|ms| Local.timestamp_millis_opt(ms).single());
            println!("{:?} | {} | {} | opens={}", next.map(|n| n.to_string()), t.repeats, t.title, t.desktop_id.is_some());
        }
        println!("{}", serde_json::to_string(&tasks).unwrap());
        println!("warnings: {warnings:?}");
    }
}
