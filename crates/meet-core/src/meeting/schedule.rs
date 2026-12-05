//! One participant's working hours and busy times as sorted, disjoint
//! instant intervals, so a slot can be scored with two binary searches.

use jiff::civil::{Date, DateTime, Time};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

use super::types::{Participant, TimeWindow, WorkTime};
use crate::Error;
use crate::tz::{time_zone, wall_to_instant};

type Interval = (Timestamp, Timestamp);

pub(super) struct Schedule {
    pub(super) tz: TimeZone,
    work: Vec<Interval>,
    busy: Vec<Interval>,
}

impl Schedule {
    /// Build the schedule over every local day that can touch `window`.
    /// The participant must already be validated.
    pub(super) fn new(p: &Participant, window: &TimeWindow) -> Result<Self, Error> {
        let tz = time_zone(&p.tz)?;
        let first = tz.to_datetime(window.start).date().yesterday();
        let last = tz.to_datetime(window.end).date();
        let mut day = first.map_err(|e| Error::range(&e))?;
        let mut work = Vec::new();
        while day <= last {
            let (start, end) = work_interval(&tz, day, p.work_start, p.work_end)?;
            if start < end {
                work.push((start, end));
            }
            day = day.tomorrow().map_err(|e| Error::range(&e))?;
        }
        let busy = merge(p.busy.iter().map(|b| (b.start, b.end)).collect());
        Ok(Self { tz, work, busy })
    }

    /// Seconds of `[start, end)` inside working hours.
    pub(super) fn work_seconds(&self, start: Timestamp, end: Timestamp) -> i64 {
        let first = self.work.partition_point(|&(_, e)| e <= start);
        self.work[first..]
            .iter()
            .take_while(|&&(s, _)| s < end)
            .map(|&(s, e)| end.min(e).duration_since(start.max(s)).as_secs())
            .sum()
    }

    /// True when a busy interval overlaps `[start, end)`.
    pub(super) fn is_busy(&self, start: Timestamp, end: Timestamp) -> bool {
        let first = self.busy.partition_point(|&(_, e)| e <= start);
        self.busy.get(first).is_some_and(|&(s, _)| s < end)
    }
}

/// The working interval that starts on local `day`. An end at or before the
/// start (an overnight shift) or `"24:00"` falls on the next day.
fn work_interval(
    tz: &TimeZone,
    day: Date,
    start: WorkTime,
    end: WorkTime,
) -> Result<Interval, Error> {
    let start_at = wall_to_instant(tz, wall(day, start)?)?;
    let end_day = if end <= start || end == WorkTime::END_OF_DAY {
        day.tomorrow().map_err(|e| Error::range(&e))?
    } else {
        day
    };
    let end_minutes = end.minutes() % WorkTime::END_OF_DAY.minutes();
    let end_at = wall_to_instant(tz, wall_minutes(end_day, end_minutes)?)?;
    Ok((start_at, end_at))
}

fn wall(day: Date, t: WorkTime) -> Result<DateTime, Error> {
    wall_minutes(day, t.minutes())
}

fn wall_minutes(day: Date, minutes: u16) -> Result<DateTime, Error> {
    let time = Time::MIN
        .checked_add(SignedDuration::from_mins(i64::from(minutes)))
        .map_err(|e| Error::range(&e))?;
    Ok(day.to_datetime(time))
}

/// Sort and merge overlapping or touching intervals.
fn merge(mut list: Vec<Interval>) -> Vec<Interval> {
    list.sort_unstable();
    let mut out: Vec<Interval> = Vec::with_capacity(list.len());
    for (s, e) in list {
        match out.last_mut() {
            Some(last) if s <= last.1 => last.1 = last.1.max(e),
            _ => out.push((s, e)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ts(s: &str) -> Timestamp {
        s.parse().unwrap()
    }

    fn participant(tz: &str, start: &str, end: &str) -> Participant {
        Participant {
            name: None,
            tz: tz.into(),
            work_start: start.parse().unwrap(),
            work_end: end.parse().unwrap(),
            busy: vec![
                TimeWindow {
                    start: ts("2026-01-15T10:00:00Z"),
                    end: ts("2026-01-15T11:00:00Z"),
                },
                TimeWindow {
                    start: ts("2026-01-15T10:30:00Z"),
                    end: ts("2026-01-15T12:00:00Z"),
                },
            ],
        }
    }

    fn window() -> TimeWindow {
        TimeWindow {
            start: ts("2026-01-15T00:00:00Z"),
            end: ts("2026-01-17T00:00:00Z"),
        }
    }

    #[test]
    fn overnight_shift_spans_midnight() {
        let s = Schedule::new(&participant("UTC", "22:00", "06:00"), &window()).unwrap();
        let secs = s.work_seconds(ts("2026-01-15T21:00:00Z"), ts("2026-01-16T07:00:00Z"));
        assert_eq!(secs, 8 * 3600);
    }

    #[test]
    fn end_of_day_and_busy_merge() {
        let s = Schedule::new(&participant("UTC", "20:00", "24:00"), &window()).unwrap();
        assert_eq!(
            s.work_seconds(ts("2026-01-15T23:00:00Z"), ts("2026-01-16T01:00:00Z")),
            3600
        );
        assert!(s.is_busy(ts("2026-01-15T11:45:00Z"), ts("2026-01-15T12:15:00Z")));
        assert!(!s.is_busy(ts("2026-01-15T12:00:00Z"), ts("2026-01-15T13:00:00Z")));
        assert!(!s.is_busy(ts("2026-01-15T09:00:00Z"), ts("2026-01-15T10:00:00Z")));
    }

    #[test]
    fn working_day_is_shorter_across_spring_forward() {
        let w = TimeWindow {
            start: ts("2026-03-08T00:00:00Z"),
            end: ts("2026-03-09T00:00:00Z"),
        };
        let s = Schedule::new(&participant("America/New_York", "00:00", "24:00"), &w).unwrap();
        // The whole local day of 2026-03-08 is 23 hours long.
        let secs = s.work_seconds(ts("2026-03-08T05:00:00Z"), ts("2026-03-09T04:00:00Z"));
        assert_eq!(secs, 23 * 3600);
    }
}
