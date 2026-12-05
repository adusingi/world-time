//! Time-zone maths on `jiff` with its bundled tz database.
//!
//! The DST policy is RFC 5545 / Temporal "compatible": a wall time in a gap
//! (spring forward) moves forward by the gap length, and a wall time in an
//! overlap (fall back) takes the earlier instant. See the crate README for how
//! this differs from the old TS code.

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;

use crate::Error;

/// Look up an IANA time zone (for example `"Europe/Paris"`) in the bundled
/// tz database. Names are matched case-insensitively, like `Intl` does.
///
/// # Errors
/// [`Error::UnknownTimeZone`] when the name is not in the database.
pub fn time_zone(name: &str) -> Result<TimeZone, Error> {
    jiff::tz::db()
        .get(name)
        .map_err(|_| Error::UnknownTimeZone { name: name.into() })
}

/// True when `name` is a time zone in the bundled tz database.
#[must_use]
pub fn is_time_zone(name: &str) -> bool {
    jiff::tz::db().get(name).is_ok()
}

/// The instant that a wall-clock time in `tz` refers to.
///
/// DST gaps and overlaps resolve the "compatible" way: a skipped wall time
/// moves forward (New York 02:30 on spring-forward day is 03:30 EDT), a
/// repeated wall time takes its first occurrence.
///
/// # Errors
/// [`Error::OutOfRange`] when the result is outside jiff's supported range.
pub fn wall_to_instant(tz: &TimeZone, wall: DateTime) -> Result<Timestamp, Error> {
    tz.to_ambiguous_timestamp(wall)
        .compatible()
        .map_err(|e| Error::range(&e))
}

/// UTC offset of `tz` at `at`, in whole minutes (local minus UTC).
///
/// Offsets with seconds (only historic local mean time) are truncated.
#[must_use]
pub fn offset_minutes(tz: &TimeZone, at: Timestamp) -> i32 {
    tz.to_offset(at).seconds() / 60
}

/// Exact difference `to - from` of the two zones' UTC offsets at `at`, in minutes.
#[must_use]
pub fn offset_diff_minutes(from: &TimeZone, to: &TimeZone, at: Timestamp) -> i32 {
    offset_minutes(to, at) - offset_minutes(from, at)
}

/// The UI's whole-hour badge: the offset difference `to - from` at `at`,
/// rounded like JavaScript's `Math.round` (halves round up, so +5:30 gives 6
/// and -5:30 gives -5).
#[must_use]
pub fn hour_diff(from: &TimeZone, to: &TimeZone, at: Timestamp) -> i32 {
    let seconds = to.to_offset(at).seconds() - from.to_offset(at).seconds();
    (seconds + 1800).div_euclid(3600)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn tz(name: &str) -> TimeZone {
        time_zone(name).unwrap()
    }

    #[test]
    fn unknown_zone_is_an_error() {
        let err = time_zone("Mars/Olympus").unwrap_err();
        assert_eq!(err.code(), "unknown_time_zone");
        assert!(is_time_zone("asia/tokyo"));
        assert!(is_time_zone("UTC"));
    }

    #[test]
    fn gap_moves_forward_and_fold_takes_the_first() {
        let ny = tz("America/New_York");
        let gap = wall_to_instant(&ny, date(2026, 3, 8).at(2, 30, 0, 0)).unwrap();
        assert_eq!(gap.to_string(), "2026-03-08T07:30:00Z"); // 03:30 EDT
        let fold = wall_to_instant(&ny, date(2026, 11, 1).at(1, 30, 0, 0)).unwrap();
        assert_eq!(fold.to_string(), "2026-11-01T05:30:00Z"); // 01:30 EDT
        let syd = tz("Australia/Sydney");
        let fold = wall_to_instant(&syd, date(2026, 4, 5).at(2, 30, 0, 0)).unwrap();
        assert_eq!(fold.to_string(), "2026-04-04T15:30:00Z"); // 02:30 AEDT
    }

    #[test]
    fn hour_diff_rounds_like_math_round() {
        let at: Timestamp = "2026-01-15T12:00:00Z".parse().unwrap();
        let (tokyo, kolkata) = (tz("Asia/Tokyo"), tz("Asia/Kolkata"));
        assert_eq!(hour_diff(&tokyo, &kolkata, at), -3); // -3.5
        assert_eq!(hour_diff(&kolkata, &tokyo, at), 4); // +3.5
        assert_eq!(offset_diff_minutes(&tokyo, &kolkata, at), -210);
        assert_eq!(offset_minutes(&tz("Asia/Kathmandu"), at), 345);
    }
}
