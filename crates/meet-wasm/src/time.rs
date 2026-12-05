//! Time-zone maths: wall time to instant and the "+N" hour badge.

use meet_core::Error;
use meet_core::jiff::Timestamp;
use meet_core::jiff::civil::{Date, Time};
use meet_core::tz;
use wasm_bindgen::prelude::*;

/// The instant (epoch ms) of the wall time `date` `time` in the zone `tz`.
///
/// `date` is `"YYYY-MM-DD"` and `time` is `"HH:MM"`. A wall time in a DST gap
/// moves forward by the gap; a repeated wall time takes its first occurrence.
///
/// # Errors
/// Throws for an unknown zone or a malformed date or time.
#[wasm_bindgen(js_name = wallToInstant)]
pub fn wall_to_instant(tz: &str, date: &str, time: &str) -> Result<f64, JsError> {
    Ok(wall_to_instant_ms(tz, date, time)?)
}

/// The whole-hour difference `to - from` at `at_ms`, rounded like
/// `Math.round` (the planner's "+N" badge).
///
/// # Errors
/// Throws for an unknown zone or an instant out of range.
#[wasm_bindgen(js_name = hourDiff)]
pub fn hour_diff(from: &str, to: &str, at_ms: f64) -> Result<i32, JsError> {
    Ok(hour_diff_at(from, to, at_ms)?)
}

pub(crate) fn wall_to_instant_ms(tz: &str, date: &str, time: &str) -> Result<f64, Error> {
    let zone = tz::time_zone(tz)?;
    let date = parse_date(date)?;
    let time: Time = time.parse().map_err(|_| Error::InvalidRequest {
        field: "time".into(),
        reason: format!("{time:?} is not a local time HH:MM"),
    })?;
    let instant = tz::wall_to_instant(&zone, date.to_datetime(time))?;
    Ok(to_ms(instant))
}

fn hour_diff_at(from: &str, to: &str, at_ms: f64) -> Result<i32, Error> {
    let (from, to) = (tz::time_zone(from)?, tz::time_zone(to)?);
    Ok(tz::hour_diff(&from, &to, from_ms(at_ms)?))
}

/// A local date `"YYYY-MM-DD"`.
pub(crate) fn parse_date(date: &str) -> Result<Date, Error> {
    date.parse().map_err(|_| Error::InvalidRequest {
        field: "date".into(),
        reason: format!("{date:?} is not a date YYYY-MM-DD"),
    })
}

/// Epoch milliseconds, as a JS `Date` holds them.
pub(crate) fn to_ms(instant: Timestamp) -> f64 {
    // Lossless: jiff instants are within +-2^53 ms.
    #[allow(clippy::cast_precision_loss)]
    let ms = instant.as_millisecond() as f64;
    ms
}

/// The instant of a JS `Date`'s `getTime()`.
fn from_ms(ms: f64) -> Result<Timestamp, Error> {
    let out_of_range = || Error::OutOfRange {
        detail: format!("{ms} is not an epoch millisecond in range"),
    };
    if !ms.is_finite() {
        return Err(out_of_range());
    }
    // A finite f64 truncates into i64 (saturating); jiff checks the range.
    #[allow(clippy::cast_possible_truncation)]
    let whole = ms.trunc() as i64;
    Timestamp::from_millisecond(whole).map_err(|_| out_of_range())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wall_time_uses_the_compatible_rule() {
        // New York spring-forward gap: 02:30 moves forward to 03:30 EDT.
        let gap = wall_to_instant_ms("America/New_York", "2026-03-08", "02:30").unwrap();
        assert_eq!(gap, 1_772_955_000_000.0); // 2026-03-08T07:30:00Z
        let tokyo = wall_to_instant_ms("Asia/Tokyo", "2026-12-06", "12:00").unwrap();
        assert_eq!(tokyo, 1_796_526_000_000.0); // 2026-12-06T03:00:00Z
    }

    #[test]
    fn bad_input_is_an_error_not_a_panic() {
        assert!(wall_to_instant_ms("Mars/Olympus", "2026-01-01", "00:00").is_err());
        assert!(wall_to_instant_ms("UTC", "", "00:00").is_err());
        assert!(wall_to_instant_ms("UTC", "2026-01-01", "").is_err());
        assert!(hour_diff_at("UTC", "UTC", f64::NAN).is_err());
        assert!(hour_diff_at("UTC", "UTC", 1e300).is_err());
    }

    #[test]
    fn hour_badge() {
        let at = 1_796_526_000_000.0;
        assert_eq!(
            hour_diff_at("Asia/Tokyo", "Asia/Kathmandu", at).unwrap(),
            -3
        );
        assert_eq!(hour_diff_at("Asia/Tokyo", "Europe/Paris", at).unwrap(), -8);
        assert_eq!(hour_diff_at("Asia/Tokyo", "Asia/Kolkata", at).unwrap(), -3);
    }
}
