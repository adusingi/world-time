//! The converter panel's "best overlap" suggestion as a special case of the
//! general search: one-hour slots, every hour of the source city's local day,
//! everyone working 09:00–17:00 local time.

use jiff::Timestamp;
use jiff::civil::Date;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::search::find_meeting_times;
use super::types::{FindMeetingTimesRequest, Participant, TimeWindow, WorkTime};
use crate::Error;
use crate::tz::{time_zone, wall_to_instant};

/// The best one-hour meeting slot on the source city's day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BestOverlap {
    /// Start instant of the one-hour slot, RFC 3339 in UTC.
    #[schemars(schema_with = "crate::schema::instant")]
    pub start: Timestamp,
    /// Whole hours from the source city's local midnight to start (0 to 24).
    pub hour: u32,
    /// Number of cities, source included, whose whole slot is inside 09:00-17:00 local time.
    pub count: u32,
}

/// The search request behind [`best_overlap`]: the source city's local day
/// (local midnight to the next local midnight, so 23 or 25 hours on a DST
/// day), one-hour slots on the hour, 09:00–17:00 for everyone, best slot only.
///
/// # Errors
/// [`Error::UnknownTimeZone`] for an unknown zone, [`Error::OutOfRange`] for an
/// unsupported date.
pub fn best_overlap_request(
    source_tz: &str,
    date: Date,
    target_tzs: &[impl AsRef<str>],
) -> Result<FindMeetingTimesRequest, Error> {
    let tz = time_zone(source_tz)?;
    let next = date.tomorrow().map_err(|e| Error::range(&e))?;
    let window = TimeWindow {
        start: wall_to_instant(&tz, date.to_datetime(jiff::civil::Time::MIN))?,
        end: wall_to_instant(&tz, next.to_datetime(jiff::civil::Time::MIN))?,
    };
    let office = |tz: &str| Participant {
        name: None,
        tz: tz.to_owned(),
        work_start: WorkTime::default_start(),
        work_end: WorkTime::default_end(),
        busy: Vec::new(),
    };
    let participants = std::iter::once(source_tz)
        .chain(target_tzs.iter().map(AsRef::as_ref))
        .map(office)
        .collect();
    Ok(FindMeetingTimesRequest {
        participants,
        window,
        duration_minutes: 60,
        step_minutes: 60,
        max_results: 1,
    })
}

/// The converter panel's suggestion: the hour of the source city's `date`
/// when the most cities are inside 09:00–17:00 (ties go to the earliest hour).
///
/// It runs [`find_meeting_times`] on [`best_overlap_request`], so unlike the
/// old TS code it uses real offsets at every hour (half-hour zones and DST
/// changes during the day are exact). See the crate README for the cases
/// where the two disagree.
///
/// # Errors
/// As [`best_overlap_request`] and [`find_meeting_times`].
pub fn best_overlap(
    source_tz: &str,
    date: Date,
    target_tzs: &[impl AsRef<str>],
) -> Result<BestOverlap, Error> {
    let req = best_overlap_request(source_tz, date, target_tzs)?;
    let day_start = req.window.start;
    let res = find_meeting_times(&req)?;
    let slot = res
        .slots
        .first()
        .ok_or_else(|| Error::invalid("date", "the source day has no full hour"))?;
    let hours = slot.start.duration_since(day_start).as_hours();
    Ok(BestOverlap {
        start: slot.start,
        hour: u32::try_from(hours).unwrap_or(0),
        count: slot.participants_in_hours,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn defaults_pick_the_first_hour_with_most_cities() {
        let best = best_overlap(
            "Asia/Tokyo",
            date(2026, 1, 15),
            &["Africa/Kigali", "Europe/Paris"],
        )
        .unwrap();
        // 16:00 JST = 09:00 CAT = 08:00 CET: two of three, the first such hour.
        assert_eq!((best.hour, best.count), (16, 2));
        assert_eq!(best.start.to_string(), "2026-01-15T07:00:00Z");
    }

    #[test]
    fn the_source_day_is_25_hours_on_fall_back() {
        let req =
            best_overlap_request("America/New_York", date(2026, 11, 1), &[] as &[&str]).unwrap();
        let hours = req.window.end.duration_since(req.window.start).as_hours();
        assert_eq!(hours, 25);
    }
}
