//! Behaviour of `find_meeting_times` through its JSON interface.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use meet_core::{FindMeetingTimesRequest, FindMeetingTimesResponse, find_meeting_times};
use serde_json::{Value, json};

fn request(v: Value) -> FindMeetingTimesRequest {
    serde_json::from_value(v).unwrap()
}

fn run(v: Value) -> FindMeetingTimesResponse {
    find_meeting_times(&request(v)).unwrap()
}

fn error_code(v: Value) -> String {
    find_meeting_times(&request(v))
        .unwrap_err()
        .code()
        .to_owned()
}

fn tokyo_paris_newyork() -> Value {
    json!({
        "participants": [
            { "name": "Aiko", "tz": "Asia/Tokyo" },
            { "name": "Paul", "tz": "Europe/Paris" },
            { "name": "Nina", "tz": "America/New_York", "work_start": "08:00", "work_end": "18:00" }
        ],
        "window": { "start": "2026-12-07T00:00:00Z", "end": "2026-12-08T00:00:00Z" },
        "duration_minutes": 30
    })
}

#[test]
fn defaults_and_ranking() {
    let res = run(tokyo_paris_newyork());
    assert_eq!(res.candidates_evaluated, 24 * 4 - 1);
    assert_eq!(res.slots.len(), 10);
    // No time works for all three; the best slots have two people in hours and
    // the least out-of-hours time, earliest first.
    let best = &res.slots[0];
    assert_eq!(best.participants_in_hours, 2);
    for pair in res.slots.windows(2) {
        let key = |s: &meet_core::MeetingSlot| {
            (
                s.participants_busy,
                std::cmp::Reverse(s.participants_in_hours),
                s.out_of_hours_minutes,
                s.start,
            )
        };
        assert!(key(&pair[0]) < key(&pair[1]));
    }
    // Tokyo's day ends (08:00Z) when Paris's starts, so the pair is Paris and
    // New York (08:00-18:00): 13:00Z is 14:00 Paris, 08:00 New York, 22:00 Tokyo.
    assert_eq!(best.start.to_string(), "2026-12-07T13:00:00Z");
    assert_eq!(best.out_of_hours_minutes, 30);
    let aiko = &best.participants[0];
    assert_eq!(aiko.name.as_deref(), Some("Aiko"));
    assert_eq!(aiko.local_start, "2026-12-07T22:00:00+09:00");
    assert_eq!(
        (aiko.in_working_hours, aiko.out_of_hours_minutes),
        (false, 30)
    );
    assert_eq!(
        best.participants[1].local_start,
        "2026-12-07T14:00:00+01:00"
    );
    assert!(best.participants[2].in_working_hours);
}

#[test]
fn busy_ranks_below_free_with_the_same_hours() {
    let mut v = json!({
        "participants": [
            { "tz": "Europe/Paris", "busy": [
                { "start": "2026-12-07T09:00:00+01:00", "end": "2026-12-07T10:00:00+01:00" }
            ] },
            { "tz": "Europe/London" }
        ],
        "window": { "start": "2026-12-07T08:00:00Z", "end": "2026-12-07T10:00:00Z" },
        "duration_minutes": 60,
        "step_minutes": 60
    });
    let res = run(v.clone());
    // 08:00Z is 09:00 Paris (busy) and 08:00 London (out); 09:00Z is both in hours.
    assert_eq!(res.slots[0].start.to_string(), "2026-12-07T09:00:00Z");
    assert_eq!(res.slots[0].participants_busy, 0);
    v["window"]["start"] = json!("2026-12-07T09:00:00Z");
    v["window"]["end"] = json!("2026-12-07T11:00:00Z");
    v["participants"][0]["busy"][0]["end"] = json!("2026-12-07T11:00:00+01:00");
    let res = run(v);
    // Both slots have 2 in hours; the busy one at 09:00Z goes last.
    assert_eq!(res.slots[0].start.to_string(), "2026-12-07T10:00:00Z");
    assert_eq!(res.slots[1].participants_busy, 1);
    assert!(res.slots[1].participants[0].busy);
}

#[test]
fn a_busy_clash_ranks_below_any_free_slot() {
    // 09:00Z: Paris 10:00 and London 09:00 are both in hours, but Paris is busy.
    // 07:00Z: Paris 08:00 and London 07:00 are both out of hours, but free.
    let res = run(json!({
        "participants": [
            { "tz": "Europe/Paris", "busy": [
                { "start": "2026-12-07T09:00:00Z", "end": "2026-12-07T10:00:00Z" }
            ] },
            { "tz": "Europe/London" }
        ],
        "window": { "start": "2026-12-07T07:00:00Z", "end": "2026-12-07T10:00:00Z" },
        "duration_minutes": 60,
        "step_minutes": 120
    }));
    assert_eq!(res.candidates_evaluated, 2);
    let (free, busy) = (&res.slots[0], &res.slots[1]);
    assert_eq!(free.start.to_string(), "2026-12-07T07:00:00Z");
    assert_eq!((free.participants_busy, free.participants_in_hours), (0, 0));
    assert_eq!(busy.start.to_string(), "2026-12-07T09:00:00Z");
    assert_eq!((busy.participants_busy, busy.participants_in_hours), (1, 2));
}

#[test]
fn half_hour_zones_count_real_minutes() {
    let res = run(json!({
        "participants": [{ "tz": "Asia/Kolkata" }],
        "window": { "start": "2026-12-07T03:00:00Z", "end": "2026-12-07T04:00:00Z" },
        "duration_minutes": 60, "step_minutes": 60, "max_results": 1
    }));
    let p = &res.slots[0].participants[0];
    assert_eq!(p.local_start, "2026-12-07T08:30:00+05:30");
    assert_eq!((p.in_working_hours, p.out_of_hours_minutes), (false, 30));
    assert_eq!(p.utc_offset_minutes, 330);
}

#[test]
fn json_round_trip_uses_rfc3339_and_hh_mm() {
    let req = request(tokyo_paris_newyork());
    assert_eq!((req.step_minutes, req.max_results), (15, 10));
    let v = serde_json::to_value(&req).unwrap();
    assert_eq!(v["participants"][0]["work_start"], "09:00");
    assert_eq!(v["window"]["start"], "2026-12-07T00:00:00Z");
    let res = serde_json::to_value(run(tokyo_paris_newyork())).unwrap();
    assert_eq!(res["slots"][0]["start"], "2026-12-07T13:00:00Z");
    assert!(res["slots"][0]["participants"][0].get("busy").is_some());
}

#[test]
fn rejects_bad_requests() {
    let base = tokyo_paris_newyork();
    let with = |path: &[&str], value: Value| {
        let mut v = base.clone();
        let mut target = &mut v;
        for key in &path[..path.len() - 1] {
            target = &mut target[*key];
        }
        target[path[path.len() - 1]] = value;
        v
    };
    assert_eq!(
        error_code(with(&["participants"], json!([]))),
        "invalid_request"
    );
    assert_eq!(
        error_code(with(&["duration_minutes"], json!(0))),
        "invalid_request"
    );
    assert_eq!(
        error_code(with(&["duration_minutes"], json!(1441))),
        "invalid_request"
    );
    assert_eq!(
        error_code(with(&["step_minutes"], json!(1))),
        "invalid_request"
    );
    assert_eq!(
        error_code(with(&["max_results"], json!(101))),
        "invalid_request"
    );
    let backwards = json!({ "start": "2026-12-08T00:00:00Z", "end": "2026-12-07T00:00:00Z" });
    assert_eq!(error_code(with(&["window"], backwards)), "invalid_request");
    let too_long = json!({ "start": "2026-01-01T00:00:00Z", "end": "2026-03-01T00:00:00Z" });
    assert_eq!(error_code(with(&["window"], too_long)), "invalid_request");
    let mut bad_tz = base.clone();
    bad_tz["participants"][0]["tz"] = json!("JST");
    assert_eq!(error_code(bad_tz), "unknown_time_zone");
    let mut same = base.clone();
    same["participants"][0]["work_end"] = json!("09:00");
    let err = find_meeting_times(&request(same)).unwrap_err();
    assert_eq!(
        err.to_string(),
        "invalid participants[0].work_end: must differ from work_start"
    );
}

#[test]
fn rejects_unknown_fields_and_bad_times_at_parse() {
    let mut typo = tokyo_paris_newyork();
    typo["duration"] = json!(30);
    assert!(serde_json::from_value::<FindMeetingTimesRequest>(typo).is_err());
    let mut bad = tokyo_paris_newyork();
    bad["participants"][0]["work_start"] = json!("9am");
    assert!(serde_json::from_value::<FindMeetingTimesRequest>(bad).is_err());
    let mut local = tokyo_paris_newyork();
    local["window"]["start"] = json!("2026-12-07T00:00:00"); // no offset
    assert!(serde_json::from_value::<FindMeetingTimesRequest>(local).is_err());
}
