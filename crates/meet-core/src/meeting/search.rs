//! The best-time search: validate, score every candidate, rank, describe the best.

use std::cmp::Reverse;

use jiff::{SignedDuration, Timestamp};

use super::budget;
use super::schedule::Schedule;
use super::types::{
    FindMeetingTimesRequest, FindMeetingTimesResponse, MeetingSlot, ParticipantTime, WorkTime,
};
use crate::Error;
use crate::tz::{is_time_zone, offset_minutes};

/// Most participants in one request.
pub const MAX_PARTICIPANTS: usize = 100;
/// Most busy intervals per participant.
pub const MAX_BUSY_PER_PARTICIPANT: usize = 1000;
/// Longest search window, in days.
pub const MAX_WINDOW_DAYS: i64 = 31;
/// Most slots returned.
pub const MAX_RESULTS: u32 = 100;
/// Smallest candidate step, in minutes.
pub const MIN_STEP_MINUTES: u32 = 5;
const MINUTES_PER_DAY: u32 = 24 * 60;

/// Rank every candidate slot in the window and return the best ones.
///
/// Candidates start at `window.start` and then every `step_minutes`; each one
/// lasts `duration_minutes` and must end by `window.end`.
///
/// # Ranking
///
/// Slots are ordered by, in this order:
/// 1. fewest participants with a busy clash (no clash first): a clash means
///    someone cannot attend at all, which is worse than an early or late slot;
/// 2. most participants whose whole slot is inside their working hours;
/// 3. fewest total minutes outside working hours (so 30 minutes early beats
///    two hours early);
/// 4. earliest start.
///
/// Working hours are local wall times, resolved per local day with the
/// "compatible" DST policy, so a working day is 23 or 25 hours long across a
/// DST change and minutes are real elapsed minutes.
///
/// # Errors
/// [`Error::InvalidRequest`] for out-of-range fields, [`Error::UnknownTimeZone`]
/// for an unknown zone, [`Error::OutOfRange`] for dates jiff cannot represent,
/// [`Error::RequestTooLarge`] when the search would cost more than
/// [`MAX_SEARCH_WORK`](super::MAX_SEARCH_WORK) (see [`search_work`](super::search_work)).
pub fn find_meeting_times(
    req: &FindMeetingTimesRequest,
) -> Result<FindMeetingTimesResponse, Error> {
    validate(req)?;
    budget::check(req)?;
    let schedules = req
        .participants
        .iter()
        .map(|p| Schedule::new(p, &req.window))
        .collect::<Result<Vec<_>, _>>()?;
    let duration = SignedDuration::from_mins(i64::from(req.duration_minutes));
    let step = SignedDuration::from_mins(i64::from(req.step_minutes));

    let mut scores = Vec::new();
    let mut start = req.window.start;
    loop {
        let end = add(start, duration)?;
        if end > req.window.end {
            break;
        }
        scores.push(score(&schedules, start, end));
        start = add(start, step)?;
    }
    let candidates_evaluated = u32::try_from(scores.len()).unwrap_or(u32::MAX);

    scores.sort_by_key(|s| (s.busy, Reverse(s.in_hours), s.out_minutes, s.start));
    scores.truncate(usize::try_from(req.max_results).unwrap_or(usize::MAX));
    let slots = scores
        .iter()
        .map(|s| describe(req, &schedules, s))
        .collect();
    Ok(FindMeetingTimesResponse {
        slots,
        candidates_evaluated,
    })
}

struct Score {
    start: Timestamp,
    end: Timestamp,
    in_hours: u32,
    busy: u32,
    out_minutes: u32,
}

fn score(schedules: &[Schedule], start: Timestamp, end: Timestamp) -> Score {
    let mut s = Score {
        start,
        end,
        in_hours: 0,
        busy: 0,
        out_minutes: 0,
    };
    for schedule in schedules {
        let out = out_of_hours_minutes(schedule, start, end);
        s.in_hours += u32::from(out == 0);
        s.busy += u32::from(schedule.is_busy(start, end));
        s.out_minutes += out;
    }
    s
}

/// Slot minutes outside working hours, rounded up to whole minutes.
fn out_of_hours_minutes(schedule: &Schedule, start: Timestamp, end: Timestamp) -> u32 {
    let total = end.duration_since(start).as_secs();
    let outside = (total - schedule.work_seconds(start, end)).max(0);
    u32::try_from((outside + 59) / 60).unwrap_or(u32::MAX)
}

fn describe(req: &FindMeetingTimesRequest, schedules: &[Schedule], s: &Score) -> MeetingSlot {
    let participants = req
        .participants
        .iter()
        .zip(schedules)
        .map(|(p, schedule)| {
            let out = out_of_hours_minutes(schedule, s.start, s.end);
            let local = |t: Timestamp| t.display_with_offset(schedule.tz.to_offset(t)).to_string();
            ParticipantTime {
                name: p.name.clone(),
                tz: p.tz.clone(),
                local_start: local(s.start),
                local_end: local(s.end),
                utc_offset_minutes: offset_minutes(&schedule.tz, s.start),
                in_working_hours: out == 0,
                out_of_hours_minutes: out,
                busy: schedule.is_busy(s.start, s.end),
            }
        })
        .collect();
    MeetingSlot {
        start: s.start,
        end: s.end,
        participants_in_hours: s.in_hours,
        participants_busy: s.busy,
        out_of_hours_minutes: s.out_minutes,
        participants,
    }
}

fn add(t: Timestamp, d: SignedDuration) -> Result<Timestamp, Error> {
    t.checked_add(d).map_err(|e| Error::range(&e))
}

fn validate(req: &FindMeetingTimesRequest) -> Result<(), Error> {
    let n = req.participants.len();
    if n == 0 || n > MAX_PARTICIPANTS {
        let reason = format!("need 1 to {MAX_PARTICIPANTS} participants, got {n}");
        return Err(Error::invalid("participants", reason));
    }
    for (i, p) in req.participants.iter().enumerate() {
        let field = |name: &str| format!("participants[{i}].{name}");
        if !is_time_zone(&p.tz) {
            return Err(Error::UnknownTimeZone { name: p.tz.clone() });
        }
        if p.work_start == WorkTime::END_OF_DAY {
            return Err(Error::invalid(field("work_start"), "must be before 24:00"));
        }
        if p.work_start == p.work_end {
            return Err(Error::invalid(
                field("work_end"),
                "must differ from work_start",
            ));
        }
        if p.busy.len() > MAX_BUSY_PER_PARTICIPANT {
            let reason = format!("at most {MAX_BUSY_PER_PARTICIPANT} intervals");
            return Err(Error::invalid(field("busy"), reason));
        }
        if let Some(j) = p.busy.iter().position(|b| b.end <= b.start) {
            let reason = "end must be after start";
            return Err(Error::invalid(field(&format!("busy[{j}]")), reason));
        }
    }
    let span = req.window.end.duration_since(req.window.start);
    if span <= SignedDuration::ZERO {
        return Err(Error::invalid("window", "end must be after start"));
    }
    if span > SignedDuration::from_hours(24 * MAX_WINDOW_DAYS) {
        let reason = format!("at most {MAX_WINDOW_DAYS} days long");
        return Err(Error::invalid("window", reason));
    }
    if !(1..=MINUTES_PER_DAY).contains(&req.duration_minutes) {
        return Err(Error::invalid("duration_minutes", "must be 1 to 1440"));
    }
    if SignedDuration::from_mins(i64::from(req.duration_minutes)) > span {
        return Err(Error::invalid("duration_minutes", "longer than the window"));
    }
    if !(MIN_STEP_MINUTES..=MINUTES_PER_DAY).contains(&req.step_minutes) {
        return Err(Error::invalid("step_minutes", "must be 5 to 1440"));
    }
    if !(1..=MAX_RESULTS).contains(&req.max_results) {
        return Err(Error::invalid("max_results", "must be 1 to 100"));
    }
    Ok(())
}
