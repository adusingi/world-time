//! Convert one local wall-clock time to other time zones.

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::{AmbiguousOffset, TimeZone};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::Error;
use crate::tz::{hour_diff, offset_diff_minutes, offset_minutes, time_zone};

/// Most target zones in one conversion.
pub const MAX_CONVERT_TARGETS: usize = 100;

/// Convert a local wall-clock time in one time zone to other time zones.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConvertTimeRequest {
    /// IANA time zone name of the given local time, for example "Asia/Tokyo".
    pub from_tz: String,
    /// Local wall-clock time in from_tz, "YYYY-MM-DDTHH:MM" (seconds optional),
    /// without an offset, for example "2026-12-07T15:00".
    #[schemars(schema_with = "crate::schema::local_date_time")]
    pub local_time: DateTime,
    /// IANA time zone names to convert to, 1 to 100, for example ["Europe/Paris", "America/New_York"].
    #[schemars(length(min = 1, max = 100))]
    pub to_tzs: Vec<String>,
}

/// The same instant shown in every requested zone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ConvertTimeResponse {
    /// The instant the local time refers to, RFC 3339 in UTC.
    #[schemars(schema_with = "crate::schema::instant")]
    pub instant: Timestamp,
    /// How the local time was read: "exact"; "gap" when it does not exist
    /// because clocks jumped forward (it is moved forward by the jump, so
    /// 02:30 becomes 03:30); "fold" when it happens twice because clocks went
    /// back (the first occurrence is used).
    pub resolution: Resolution,
    /// The instant in from_tz.
    pub from: ZonedTime,
    /// The instant in each of to_tzs, in request order.
    pub to: Vec<ZonedTime>,
}

/// How a local wall-clock time maps to an instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Resolution {
    /// The local time happens exactly once.
    Exact,
    /// The local time was skipped by a forward clock change; moved forward.
    Gap,
    /// The local time happens twice because of a backward clock change; the first is used.
    Fold,
}

/// One instant as local time in one zone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ZonedTime {
    /// IANA time zone name.
    pub tz: String,
    /// Local time, RFC 3339 with the local UTC offset, for example "2026-12-07T07:00:00+01:00".
    pub local_time: String,
    /// UTC offset in minutes at this instant (for example 60 for +01:00).
    pub utc_offset_minutes: i32,
    /// This zone's UTC offset minus from_tz's, in minutes (exact, may be a half or quarter hour).
    pub offset_from_source_minutes: i32,
    /// offset_from_source_minutes in whole hours, halves rounded up (the "+N" badge of the planner).
    pub hours_from_source: i32,
    /// Local calendar date minus from_tz's local date, in days: -1, 0 or 1 (rarely 2).
    pub day_offset: i32,
}

/// Convert `req.local_time` in `req.from_tz` to every zone in `req.to_tzs`.
///
/// # Errors
/// [`Error::UnknownTimeZone`] for an unknown zone, [`Error::InvalidRequest`]
/// for an empty or too long `to_tzs`, [`Error::OutOfRange`] for unsupported dates.
pub fn convert_time(req: &ConvertTimeRequest) -> Result<ConvertTimeResponse, Error> {
    let n = req.to_tzs.len();
    if n == 0 || n > MAX_CONVERT_TARGETS {
        let reason = format!("need 1 to {MAX_CONVERT_TARGETS} zones, got {n}");
        return Err(Error::invalid("to_tzs", reason));
    }
    let from = time_zone(&req.from_tz)?;
    let ambiguous = from.to_ambiguous_timestamp(req.local_time);
    let resolution = match ambiguous.offset() {
        AmbiguousOffset::Unambiguous { .. } => Resolution::Exact,
        AmbiguousOffset::Gap { .. } => Resolution::Gap,
        AmbiguousOffset::Fold { .. } => Resolution::Fold,
    };
    let instant = ambiguous.compatible().map_err(|e| Error::range(&e))?;
    let zoned = |name: &str, tz: &TimeZone| -> Result<ZonedTime, Error> {
        let offset = tz.to_offset(instant);
        let days = tz
            .to_datetime(instant)
            .date()
            .since(from.to_datetime(instant).date())
            .map_err(|e| Error::range(&e))?
            .get_days();
        Ok(ZonedTime {
            tz: name.to_owned(),
            local_time: instant.display_with_offset(offset).to_string(),
            utc_offset_minutes: offset_minutes(tz, instant),
            offset_from_source_minutes: offset_diff_minutes(&from, tz, instant),
            hours_from_source: hour_diff(&from, tz, instant),
            day_offset: days,
        })
    };
    let to = req
        .to_tzs
        .iter()
        .map(|name| zoned(name, &time_zone(name)?))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ConvertTimeResponse {
        instant,
        resolution,
        from: zoned(&req.from_tz, &from)?,
        to,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn convert(from: &str, local: &str, to: &[&str]) -> ConvertTimeResponse {
        convert_time(&ConvertTimeRequest {
            from_tz: from.into(),
            local_time: local.parse().unwrap(),
            to_tzs: to.iter().map(|s| (*s).to_owned()).collect(),
        })
        .unwrap()
    }

    #[test]
    fn converts_across_the_date_line() {
        let r = convert(
            "Asia/Tokyo",
            "2026-12-07T08:00",
            &["America/New_York", "Asia/Kolkata"],
        );
        assert_eq!(r.instant.to_string(), "2026-12-06T23:00:00Z");
        assert_eq!(r.resolution, Resolution::Exact);
        assert_eq!(r.to[0].local_time, "2026-12-06T18:00:00-05:00");
        assert_eq!((r.to[0].day_offset, r.to[0].hours_from_source), (-1, -14));
        assert_eq!(r.to[1].offset_from_source_minutes, -210);
        assert_eq!(r.from.day_offset, 0);
    }

    #[test]
    fn reports_gaps_and_folds() {
        let gap = convert("America/New_York", "2026-03-08T02:30", &["UTC"]);
        assert_eq!(gap.resolution, Resolution::Gap);
        assert_eq!(gap.from.local_time, "2026-03-08T03:30:00-04:00");
        let fold = convert("America/New_York", "2026-11-01T01:30", &["UTC"]);
        assert_eq!(fold.resolution, Resolution::Fold);
        assert_eq!(fold.from.local_time, "2026-11-01T01:30:00-04:00");
    }

    #[test]
    fn rejects_bad_input() {
        let req = |to: Vec<String>| ConvertTimeRequest {
            from_tz: "UTC".into(),
            local_time: "2026-01-01T00:00".parse().unwrap(),
            to_tzs: to,
        };
        assert_eq!(
            convert_time(&req(vec![])).unwrap_err().code(),
            "invalid_request"
        );
        let err = convert_time(&req(vec!["EST5EDT".into(), "Nowhere/City".into()])).unwrap_err();
        assert_eq!(err.code(), "unknown_time_zone");
    }
}
