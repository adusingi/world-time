//! Work units and native time of `find_meeting_times` on large requests:
//! `cargo run -p meet-core --release --example search_cost`.
//! A rejected request returns before the search, so its time is ~0.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use std::time::Instant;

use meet_core::jiff::{SignedDuration, Timestamp};
use meet_core::{FindMeetingTimesRequest, find_meeting_times, search_work};
use serde_json::json;

const ZONES: [&str; 8] = [
    "Asia/Tokyo",
    "Europe/Paris",
    "America/New_York",
    "Australia/Lord_Howe",
    "Asia/Kolkata",
    "America/Los_Angeles",
    "Africa/Kigali",
    "Pacific/Chatham",
];

fn request(
    people: usize,
    days: i64,
    step: u32,
    busy: usize,
    results: u32,
) -> FindMeetingTimesRequest {
    let start: Timestamp = "2026-03-01T00:00:00Z".parse().unwrap();
    let busy_list: Vec<_> = (0..busy)
        .map(|i| {
            let s = start + SignedDuration::from_mins(i64::try_from(i).unwrap() * 37);
            let e = s + SignedDuration::from_mins(20);
            json!({ "start": s.to_string(), "end": e.to_string() })
        })
        .collect();
    let participants: Vec<_> = (0..people)
        .map(|i| json!({ "tz": ZONES[i % ZONES.len()], "busy": busy_list }))
        .collect();
    let end = start + SignedDuration::from_hours(24 * days);
    serde_json::from_value(json!({
        "participants": participants,
        "window": { "start": start.to_string(), "end": end.to_string() },
        "duration_minutes": 60, "step_minutes": step, "max_results": results
    }))
    .unwrap()
}

fn main() {
    let cases = [
        ("3 people, 7 days, 15 min", request(3, 7, 15, 0, 10)),
        ("3 people, 31 days, 5 min", request(3, 31, 5, 0, 10)),
        ("11 people, 31 days, 5 min", request(11, 31, 5, 0, 10)),
        ("100 people, 7 days, 15 min", request(100, 7, 15, 0, 10)),
        (
            "4 people, 31 days, 15 min, 900 busy each",
            request(4, 31, 15, 900, 10),
        ),
        (
            "100 people, 2 days, 60 min, 55 results",
            request(100, 2, 60, 0, 55),
        ),
        (
            "100 people, 31 days, 5 min, 100 results",
            request(100, 31, 5, 0, 100),
        ),
        (
            "100 people, 31 days, 5 min, 1000 busy",
            request(100, 31, 5, 1000, 10),
        ),
    ];
    println!("{:44} {:>9} {:>9}  native", "request", "work", "budget");
    for (label, req) in &cases {
        let work = search_work(req);
        let mut best = f64::MAX;
        let mut ok = false;
        for _ in 0..5 {
            let t = Instant::now();
            ok = find_meeting_times(req).is_ok();
            best = best.min(t.elapsed().as_secs_f64() * 1000.0);
        }
        let verdict = if ok { "accepted" } else { "rejected" };
        println!("{label:44} {work:>9} {verdict:>9}  {best:6.2} ms");
    }
}
