//! Listening statistics per day, in `simple-music-widget-stats.csv` next to the settings:
//! date; plays; tracks listened to. Nothing ever leaves the PC.
//!
//! - play: "Play" on an album, a track of the list, or the big button;
//! - track listened to: played for at least 30 seconds (or to the end if shorter).

use crate::storage;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

const FILE_NAME: &str = "simple-music-widget-stats.csv";
const HEADER: &str = "date;plays;tracks listened";

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Day {
    pub plays: u32,
    pub tracks: u32,
}

/// Days by date (YYYY-MM-DD), hence in chronological order.
type Days = BTreeMap<String, Day>;

/// Read from disk on first use.
static DAYS: Mutex<Option<Days>> = Mutex::new(None);

pub fn path() -> PathBuf {
    storage::data_dir().join(FILE_NAME)
}

pub fn record_play() {
    update_today(|day| day.plays += 1);
}

pub fn record_track() {
    update_today(|day| day.tracks += 1);
}

/// The last `n` days on record, most recent first.
pub fn recent(n: usize) -> Vec<(String, Day)> {
    with_days(|days| days.iter().rev().take(n).map(|(date, day)| (date.clone(), *day)).collect())
}

fn with_days<R>(f: impl FnOnce(&mut Days) -> R) -> R {
    let mut days = DAYS.lock().unwrap_or_else(|e| e.into_inner());
    f(days.get_or_insert_with(|| parse(&std::fs::read_to_string(path()).unwrap_or_default())))
}

fn update_today(f: impl FnOnce(&mut Day)) {
    with_days(|days| {
        f(days.entry(today()).or_default());
        storage::save(&path(), &format(days));
    });
}

/// Local date, as YYYY-MM-DD.
fn today() -> String {
    let mut now = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut now) };
    format!("{:04}-{:02}-{:02}", now.wYear, now.wMonth, now.wDay)
}

/// The header is skipped whatever it says: the first version wrote it in French.
fn parse(text: &str) -> Days {
    text.lines()
        .skip(1)
        .filter_map(|line| {
            let mut fields = line.split(';').map(str::trim);
            let (date, plays, tracks) = (fields.next()?, fields.next()?, fields.next()?);
            Some((date.to_string(), Day { plays: plays.parse().unwrap_or(0), tracks: tracks.parse().unwrap_or(0) }))
        })
        .collect()
}

fn format(days: &Days) -> String {
    let mut text = format!("{HEADER}\r\n");
    for (date, day) in days {
        text += &format!("{date};{};{}\r\n", day.plays, day.tracks);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_file_of_the_first_version() {
        let days = parse("date;lancements;morceaux écoutés\r\n2026-12-20;3;12\r\n2026-12-21;1;0\r\n");
        assert_eq!(days.len(), 2);
        assert_eq!(days["2026-12-20"], Day { plays: 3, tracks: 12 });
    }

    #[test]
    fn survives_a_round_trip() {
        let days = Days::from([
            ("2026-01-02".to_string(), Day { plays: 1, tracks: 2 }),
            ("2026-01-03".to_string(), Day { plays: 4, tracks: 0 }),
        ]);
        assert_eq!(parse(&format(&days)), days);
    }

    #[test]
    fn ignores_incomplete_lines() {
        assert!(parse("").is_empty());
        assert!(parse("header\n\n2026-01-01;2\n").is_empty());
    }

    #[test]
    fn today_is_an_iso_date() {
        let today = today();
        assert_eq!(today.len(), 10);
        assert!(today.starts_with("20"), "{today}");
    }
}
