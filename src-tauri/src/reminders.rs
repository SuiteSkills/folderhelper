//! Reads `REMINDERS.md` from a project folder.
//!
//! One reminder per line, starting with a date:
//!   2026-12-10 Send Etsy batch
//!   - 2026-12-12 Renew domain          (a list dash is fine)
//!   - [x] 2026-12-01 Done thing        (ticked items are skipped)
//!   - 2026-12-01 STOPPED: Some task    (a scheduled task's stop alert: skipped)
//! Any other line (headings, notes, blank lines) is ignored.

use crate::model::Reminder;
use chrono::NaiveDate;
use std::path::Path;

pub const FILE_NAME: &str = "REMINDERS.md";
/// Scheduled tasks can log early stops in the same file under this word. They're
/// a log, not something with a due date, so they aren't shown as reminders.
const STOP_ALERT: &str = "STOPPED:";

pub fn read_folder(folder: &str, today: NaiveDate, soon_days: u32) -> Vec<Reminder> {
    let path = Path::new(folder).join(FILE_NAME);
    match std::fs::read_to_string(&path) {
        Ok(text) => parse(&text, folder, today, soon_days),
        Err(_) => Vec::new(),
    }
}

pub fn parse(text: &str, folder: &str, today: NaiveDate, soon_days: u32) -> Vec<Reminder> {
    let mut out = Vec::new();
    for raw in text.lines() {
        let mut line = raw.trim();
        for prefix in ["- ", "* ", "+ "] {
            if let Some(rest) = line.strip_prefix(prefix) {
                line = rest.trim_start();
            }
        }
        if line.starts_with("[x]") || line.starts_with("[X]") {
            continue;
        }
        if let Some(rest) = line.strip_prefix("[ ]") {
            line = rest.trim_start();
        }
        if line.len() < 10 || !line.is_char_boundary(10) {
            continue;
        }
        let (date_part, rest) = line.split_at(10);
        let Ok(date) = NaiveDate::parse_from_str(date_part, "%Y-%m-%d") else { continue };
        let text = rest.trim_start_matches([' ', '\t', ':', '-', '–']).trim();
        if text.starts_with(STOP_ALERT) {
            continue;
        }
        let days_until = (date - today).num_days();
        let status = if days_until < 0 {
            "overdue"
        } else if days_until == 0 {
            "today"
        } else if days_until <= soon_days as i64 {
            "soon"
        } else {
            "later"
        };
        out.push(Reminder {
            date: date_part.to_string(),
            text: if text.is_empty() { "(no description)".into() } else { text.to_string() },
            folder: folder.to_string(),
            days_until,
            status: status.into(),
        });
    }
    out.sort_by_key(|r| r.days_until);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn reads_dated_lines_and_skips_the_rest() {
        let text = "# Reminders\n\n2026-12-10 Send Etsy batch\n- 2026-12-04 Overdue thing\n- [x] 2026-12-01 Done\n- [ ] 2026-12-05: Today thing\nnot a reminder\n2026-13-40 bad date\n2027-01-30 Later\n";
        let r = parse(text, "C:\\p", day("2026-12-05"), 3);
        let summary: Vec<(&str, &str, i64)> =
            r.iter().map(|x| (x.text.as_str(), x.status.as_str(), x.days_until)).collect();
        assert_eq!(
            summary,
            vec![
                ("Overdue thing", "overdue", -1),
                ("Today thing", "today", 0),
                ("Send Etsy batch", "later", 5),
                ("Later", "later", 56),
            ]
        );
    }

    #[test]
    fn stop_alerts_are_not_reminders() {
        let text = "- 2026-12-04 STOPPED: Nightly build - failed\n- [ ] 2026-12-04 STOPPED: x\n- 2026-12-04 Ask why it STOPPED: y\n";
        let r = parse(text, "f", day("2026-12-05"), 3);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].text, "Ask why it STOPPED: y");
    }

    #[test]
    fn soon_window_is_inclusive() {
        let r = parse("2026-12-08 Three days out", "f", day("2026-12-05"), 3);
        assert_eq!(r[0].status, "soon");
    }

    #[test]
    fn non_ascii_text_does_not_crash() {
        let r = parse("é2026-12-08 x\n2026-12-08 café ✓", "f", day("2026-12-05"), 3);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].text, "café ✓");
    }
}
