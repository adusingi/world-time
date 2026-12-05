//! `find_meeting_times`: rank meeting slots across time zones (meet-core).

use meet_core::{FindMeetingTimesRequest, FindMeetingTimesResponse, find_meeting_times};

use crate::error::ApiError;
use crate::host::Host;
use crate::http::Method;
use crate::registry::{Rest, RestInput, Tool};

/// The `find_meeting_times` tool.
pub struct FindMeetingTimes;

impl Tool for FindMeetingTimes {
    const NAME: &'static str = "find_meeting_times";
    const TITLE: &'static str = "Find meeting times";
    const DESCRIPTION: &'static str = "Find the best times for a meeting between people in \
        different time zones. Give each participant an IANA time zone (use search_cities to turn \
        a city name into one), optional local working hours and busy intervals, a search window \
        of RFC 3339 instants (at most 31 days) and a duration in minutes. Returns candidate \
        slots ranked best first: nobody busy, then most participants inside working hours, then \
        fewest minutes outside working hours, then earliest start. Each slot shows every \
        participant's local start and end time.";
    const REST: Rest = Rest {
        method: Method::Post,
        path: "/api/v1/meeting-times",
        input: RestInput::JsonBody,
    };
    const TAGS: &'static [&'static str] = &["meeting", "scheduling", "time zones", "availability"];
    const EXAMPLE: &'static str = r#"{"participants": [
        {"name": "Aiko", "tz": "Asia/Tokyo"},
        {"name": "Paul", "tz": "Europe/Paris"},
        {"name": "Nina", "tz": "America/New_York", "work_start": "08:00", "work_end": "18:00"}],
      "window": {"start": "2026-12-07T00:00:00Z", "end": "2026-12-12T00:00:00Z"},
      "duration_minutes": 30, "max_results": 3}"#;
    type Input = FindMeetingTimesRequest;
    type Output = FindMeetingTimesResponse;

    async fn call(_: &dyn Host, input: Self::Input) -> Result<Self::Output, ApiError> {
        Ok(find_meeting_times(&input)?)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::host::memory::MemoryHost;
    use crate::tools::test_support::call;

    #[test]
    fn ranks_slots_through_the_registry() {
        let host = MemoryHost::default();
        let out = call(
            &host,
            "find_meeting_times",
            json!({
                "participants": [{ "tz": "Asia/Tokyo" }, { "tz": "Europe/Paris" }],
                "window": { "start": "2026-12-07T00:00:00Z", "end": "2026-12-08T00:00:00Z" },
                "duration_minutes": 60, "step_minutes": 60, "max_results": 3
            }),
        );
        let out = out.unwrap_or_default();
        assert_eq!(out["slots"].as_array().map(Vec::len), Some(3));
        assert_eq!(out["candidates_evaluated"], 24);
        // 08:00Z is 17:00 Tokyo (out) and 09:00 Paris (in): one in hours, 60 min out.
        assert_eq!(out["slots"][0]["participants_in_hours"], 1);
    }

    #[test]
    fn bad_input_has_clear_codes() {
        let host = MemoryHost::default();
        let typo = call(&host, "find_meeting_times", json!({ "participants": [] }));
        let err = typo.err().map(|e| (e.status, e.code));
        assert_eq!(err, Some((400, "invalid_request")));
        let tz = call(
            &host,
            "find_meeting_times",
            json!({
                "participants": [{ "tz": "Tokyo" }],
                "window": { "start": "2026-12-07T00:00:00Z", "end": "2026-12-08T00:00:00Z" },
                "duration_minutes": 30
            }),
        );
        assert_eq!(tz.err().map(|e| e.code), Some("unknown_time_zone"));
    }
}
