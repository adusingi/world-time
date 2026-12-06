//! `meet find` inputs in friendly forms: meeting length, working hours and
//! the search window (`--next-week`, `--days`, `--from/--to`).

use meet_core::WorkTime;
use meet_core::jiff::civil::{Date, Weekday};
use meet_core::jiff::{SignedDuration, Timestamp, ToSpan, Unit};
use meet_core::tz::time_zone;

use crate::error::CliError;

/// Longest window the search accepts.
const MAX_DAYS: u32 = 31;

/// Minutes from "30", "30m", "45min", "1h", "1h30m" or "2 hours".
pub fn duration_minutes(text: &str) -> Result<u32, CliError> {
    let t: String = text.trim().to_ascii_lowercase().replace(' ', "");
    let bad = || {
        CliError::input(format!("--duration \"{text}\" is not a meeting length"))
            .hint("use minutes or hours: --duration 30, --duration 45m, --duration 1h30m")
    };
    let (hours, rest) = match t.split_once('h') {
        Some((h, rest)) => (h.parse::<u32>().map_err(|_| bad())?, rest),
        None => (0, t.as_str()),
    };
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let minutes_text = rest.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let unit = &rest[minutes_text.len()..];
    if !["", "m", "min", "mins", "minute", "minutes"].contains(&unit) {
        return Err(bad());
    }
    let minutes = if minutes_text.is_empty() {
        0
    } else {
        minutes_text.parse::<u32>().map_err(|_| bad())?
    };
    let total = hours.saturating_mul(60).saturating_add(minutes);
    if total == 0 || total > 1440 {
        return Err(bad().hint("a meeting lasts 1 minute to 24 hours, for example --duration 30"));
    }
    Ok(total)
}

/// ("09:00", "17:00") from "09:00-17:00".
pub fn work_hours(text: &str) -> Result<(String, String), CliError> {
    let bad = |why: String| {
        CliError::input(format!("--work-hours \"{text}\": {why}"))
            .hint("use local HH:MM-HH:MM, for example --work-hours 08:30-17:30")
    };
    let (start, end) = text
        .split_once('-')
        .ok_or_else(|| bad("expected a start and an end".into()))?;
    let start: WorkTime = start.trim().parse().map_err(bad)?;
    let end: WorkTime = end.trim().parse().map_err(bad)?;
    Ok((start.to_string(), end.to_string()))
}

/// Next week's Monday to Friday, for everyone: from the last participant's
/// Monday 00:00 to the first participant's Saturday 00:00 (the instants
/// that are a weekday in every zone). "Next week" is the week after today
/// in `tzs[0]`.
pub fn next_week(now: Timestamp, tzs: &[&str]) -> Result<(Timestamp, Timestamp), CliError> {
    let first = time_zone(tzs.first().copied().unwrap_or("UTC")).map_err(CliError::from_core)?;
    let today = now.to_zoned_datetime(first).date();
    let days_to_monday = 7 - i64::from(today.weekday().to_monday_zero_offset());
    let monday = today
        .checked_add(days_to_monday.days())
        .map_err(|e| CliError::input(e.to_string()))?;
    let saturday = monday
        .checked_add(5.days())
        .map_err(|e| CliError::input(e.to_string()))?;
    debug_assert_eq!(monday.weekday(), Weekday::Monday);
    let mut start: Option<Timestamp> = None;
    let mut end: Option<Timestamp> = None;
    for tz in tzs {
        let (s, e) = (midnight(monday, tz)?, midnight(saturday, tz)?);
        start = Some(start.map_or(s, |x| x.max(s)));
        end = Some(end.map_or(e, |x| x.min(e)));
    }
    match start.zip(end) {
        Some((s, e)) if s < e => Ok((s, e)),
        _ => Err(
            CliError::input("these zones share no weekday time next week")
                .hint("give the window yourself: --from 2026-12-07 --to 2026-12-11"),
        ),
    }
}

/// The next `days` days from the next whole hour.
pub fn next_days(now: Timestamp, days: u32) -> Result<(Timestamp, Timestamp), CliError> {
    if !(1..=MAX_DAYS).contains(&days) {
        return Err(CliError::input(format!(
            "--days {days}: use 1 to {MAX_DAYS}"
        )));
    }
    let hour = now
        .round(Unit::Hour)
        .map_err(|e| CliError::internal(e.to_string()))?;
    let start = if hour < now {
        hour + SignedDuration::from_hours(1)
    } else {
        hour
    };
    Ok((
        start,
        start + SignedDuration::from_hours(24 * i64::from(days)),
    ))
}

/// `--from` / `--to`: a date (midnight in `tz`; the `--to` date is searched
/// through its end) or an RFC 3339 instant.
pub fn explicit(from: &str, to: &str, tz: &str) -> Result<(Timestamp, Timestamp), CliError> {
    let start = bound(from, tz, false)?;
    let end = bound(to, tz, true)?;
    if end <= start {
        return Err(
            CliError::input(format!("--to {to} is not after --from {from}")).hint(
                "--from 2026-12-07 --to 2026-12-11 searches the 7th to the 11th, both included",
            ),
        );
    }
    Ok((start, end))
}

fn bound(text: &str, tz: &str, end_of_day: bool) -> Result<Timestamp, CliError> {
    let t = text.trim();
    if let Ok(ts) = t.parse::<Timestamp>() {
        return Ok(ts);
    }
    let date: Date = t.parse().map_err(|_| {
        CliError::input(format!("\"{t}\" is neither a date nor an RFC 3339 instant"))
            .hint("use 2026-12-07 or 2026-12-07T09:00:00+09:00 (an instant needs an offset or Z)")
    })?;
    let date = if end_of_day {
        date.checked_add(1.day())
            .map_err(|e| CliError::input(e.to_string()))?
    } else {
        date
    };
    midnight(date, tz)
}

/// The instant `date` starts in `tz` (the first instant of that day, also
/// on a day that skips midnight).
fn midnight(date: Date, tz: &str) -> Result<Timestamp, CliError> {
    let zone = time_zone(tz).map_err(CliError::from_core)?;
    date.to_zoned_datetime(zone)
        .map(|z| z.timestamp())
        .map_err(|e| CliError::input(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ts(s: &str) -> Timestamp {
        s.parse().unwrap()
    }

    #[test]
    fn durations() {
        for (text, want) in [
            ("30", 30),
            ("45m", 45),
            ("1h", 60),
            ("1h30m", 90),
            ("2 hours", 120),
            ("90 min", 90),
        ] {
            assert_eq!(duration_minutes(text).ok(), Some(want), "{text}");
        }
        for bad in ["", "0", "x", "1d", "25h", "30s", "-5"] {
            assert!(duration_minutes(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn next_week_covers_everyones_weekdays() {
        // Sunday 2026-12-06 in Tokyo: next week is Monday 7 to Friday 11.
        let now = ts("2026-12-06T01:00:00Z");
        let (start, end) =
            next_week(now, &["Asia/Tokyo", "Europe/Paris", "America/New_York"]).unwrap();
        assert_eq!(
            start,
            ts("2026-12-07T05:00:00Z"),
            "Monday 00:00 in New York"
        );
        assert_eq!(end, ts("2026-12-11T15:00:00Z"), "Saturday 00:00 in Tokyo");
        // On a Monday, next week is the following Monday.
        let monday = ts("2026-12-07T12:00:00Z");
        assert_eq!(
            next_week(monday, &["UTC"]).unwrap().0,
            ts("2026-12-14T00:00:00Z")
        );
    }

    #[test]
    fn windows() {
        let now = ts("2026-12-06T10:20:00Z");
        assert_eq!(
            next_days(now, 2).unwrap(),
            (ts("2026-12-06T11:00:00Z"), ts("2026-12-08T11:00:00Z"))
        );
        assert!(next_days(now, 32).is_err());
        let (s, e) = explicit("2026-12-07", "2026-12-08", "Asia/Tokyo").unwrap();
        assert_eq!(
            (s, e),
            (ts("2026-12-06T15:00:00Z"), ts("2026-12-08T15:00:00Z"))
        );
        let (s, _) = explicit("2026-12-07T09:00:00+01:00", "2026-12-08", "UTC").unwrap();
        assert_eq!(s, ts("2026-12-07T08:00:00Z"));
        assert!(explicit("2026-12-08", "2026-12-07", "UTC").is_err());
        assert!(explicit("monday", "2026-12-07", "UTC").is_err());
        assert_eq!(work_hours("8:00-18:00").err().map(|e| e.exit), Some(3));
        assert_eq!(
            work_hours("08:00-18:00").ok(),
            Some(("08:00".into(), "18:00".into()))
        );
    }
}
