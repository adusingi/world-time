//! The work budget of one search: a cheap estimate of its CPU cost, checked
//! before the search runs, so one request cannot use more CPU than a Worker
//! may spend (Workers Free: 10 ms per request). The README has the
//! measurements behind the weights and the limit.

use jiff::SignedDuration;

use super::types::FindMeetingTimesRequest;
use crate::Error;

/// Most work units one search may cost (see [`search_work`]).
pub const MAX_SEARCH_WORK: u64 = 100_000;

/// Work units of scoring one candidate for one participant with no busy
/// times, in fifths (a participant with `b` busy intervals costs
/// `5 + bit_length(b)` fifths: busy lookups are binary searches).
const SCORE_FIFTHS: u64 = 5;
/// Work units of describing one returned slot for one participant (local
/// times as text, then serialized as JSON, twice over MCP): measured in
/// a Worker at 11 (REST) to 17 (MCP) scoring units.
const DESCRIBE_UNITS: u64 = 15;
/// Work units of one busy interval: parsing two instants and merging.
const BUSY_UNITS: u64 = 10;

/// The parts of a search's cost, as the advice needs them.
struct Cost {
    candidates: u64,
    participants: u64,
    busy: u64,
    /// Fifths of a unit to score one candidate for everyone.
    per_candidate_fifths: u64,
    /// Units that do not depend on the number of candidates.
    fixed: u64,
}

impl Cost {
    fn of(req: &FindMeetingTimesRequest) -> Self {
        let participants = req.participants.len() as u64;
        let busy: u64 = req.participants.iter().map(|p| p.busy.len() as u64).sum();
        let per_candidate_fifths = req
            .participants
            .iter()
            .map(|p| SCORE_FIFTHS + u64::from(usize::BITS - p.busy.len().leading_zeros()))
            .sum();
        let candidates = candidates(req);
        let shown = candidates.min(u64::from(req.max_results));
        Self {
            candidates,
            participants,
            busy,
            per_candidate_fifths,
            fixed: DESCRIBE_UNITS * shown * participants + BUSY_UNITS * busy,
        }
    }

    fn work(&self) -> u64 {
        self.candidates * self.per_candidate_fifths / SCORE_FIFTHS + self.fixed
    }
}

/// Number of candidate start times: `window.start + k * step` for every `k`
/// whose slot ends by `window.end`. The request must be validated.
fn candidates(req: &FindMeetingTimesRequest) -> u64 {
    let span = req.window.end.duration_since(req.window.start);
    let free = span - SignedDuration::from_mins(i64::from(req.duration_minutes));
    let step = i64::from(req.step_minutes.max(1)) * 60;
    u64::try_from(free.as_secs() / step + 1).unwrap_or(0)
}

/// The estimated cost of a validated request, in work units. One unit is
/// about 13 ns natively and 20 to 40 ns in a Worker.
#[must_use]
pub fn search_work(req: &FindMeetingTimesRequest) -> u64 {
    Cost::of(req).work()
}

/// Reject a validated request that costs more than [`MAX_SEARCH_WORK`],
/// with advice on how to shrink it.
pub(super) fn check(req: &FindMeetingTimesRequest) -> Result<(), Error> {
    let cost = Cost::of(req);
    let work = cost.work();
    if work <= MAX_SEARCH_WORK {
        return Ok(());
    }
    Err(Error::RequestTooLarge {
        work,
        limit: MAX_SEARCH_WORK,
        advice: advice(req, &cost),
    })
}

fn advice(req: &FindMeetingTimesRequest, cost: &Cost) -> String {
    let mut text = format!(
        "it scores {} candidate start times for {} participants",
        cost.candidates, cost.participants
    );
    if cost.busy > 0 {
        text += &format!(" with {} busy intervals", cost.busy);
    }
    text += ". Make it smaller: a shorter window, a larger step_minutes, fewer participants, \
        fewer busy intervals or a lower max_results.";
    let room = MAX_SEARCH_WORK.saturating_sub(cost.fixed);
    let max_candidates = room * SCORE_FIFTHS / cost.per_candidate_fifths.max(1);
    if max_candidates == 0 {
        text += " The participants, busy intervals and max_results alone use the whole budget.";
        return text;
    }
    let step = u64::from(req.step_minutes);
    let max_window_minutes = u64::from(req.duration_minutes) + (max_candidates - 1) * step;
    text += &format!(
        " With step_minutes {step}, the window can be at most {} hours.",
        max_window_minutes / 60
    );
    if max_candidates > 1 {
        let span = req.window.end.duration_since(req.window.start).as_mins();
        let free = u64::try_from(span).unwrap_or(0) - u64::from(req.duration_minutes);
        let min_step = free.div_ceil(max_candidates - 1).next_multiple_of(5);
        if min_step <= 1440 {
            text += &format!(" For this window, step_minutes {min_step} or more fits.");
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(people: usize, days: i64, step: u32, busy: usize) -> FindMeetingTimesRequest {
        let busy: Vec<_> = (0..busy)
            .map(|i| {
                let h = i % 24;
                serde_json::json!({ "start": format!("2026-01-01T{h:02}:00:00Z"),
                                    "end": format!("2026-01-01T{h:02}:30:00Z") })
            })
            .collect();
        let end = jiff::Timestamp::from_second(1_767_225_600 + days * 86_400).unwrap();
        serde_json::from_value(serde_json::json!({
            "participants": (0..people).map(|_| serde_json::json!({ "tz": "UTC", "busy": busy }))
                .collect::<Vec<_>>(),
            "window": { "start": "2026-01-01T00:00:00Z", "end": end.to_string() },
            "duration_minutes": 60, "step_minutes": step
        }))
        .unwrap()
    }

    #[test]
    fn counts_candidates_like_the_search() {
        for (days, step) in [(7, 15), (1, 5), (2, 1440), (31, 7)] {
            let req = request(2, days, step, 0);
            let searched = crate::find_meeting_times(&req)
                .unwrap()
                .candidates_evaluated;
            assert_eq!(
                Cost::of(&req).candidates,
                u64::from(searched),
                "{days} {step}"
            );
        }
        let req = request(3, 7, 15, 0);
        let cost = Cost::of(&req);
        assert_eq!(cost.candidates, 7 * 96 - 3);
        assert_eq!(cost.work(), (7 * 96 - 3) * 3 + 15 * 10 * 3);
        // 1000 busy intervals: 10 bits, so 3 units per candidate and person.
        assert_eq!(Cost::of(&request(1, 1, 60, 1000)).per_candidate_fifths, 15);
    }

    #[test]
    fn typical_requests_fit_and_huge_ones_get_advice() {
        assert!(check(&request(3, 31, 5, 0)).is_ok());
        assert!(check(&request(10, 31, 5, 0)).is_ok());
        assert!(check(&request(100, 7, 15, 0)).is_ok());
        let Err(Error::RequestTooLarge { work, advice, .. }) = check(&request(100, 31, 5, 0))
        else {
            panic!("expected request_too_large");
        };
        assert!(work > MAX_SEARCH_WORK);
        assert!(advice.contains("8917 candidate start times for 100 participants"));
        assert!(advice.contains("With step_minutes 5, the window can be at most 71 hours."));
        assert!(advice.contains("For this window, step_minutes 55 or more fits."));
        // The advice is right: 55-minute steps over 31 days fit.
        assert!(check(&request(100, 31, 55, 0)).is_ok());
    }
}
