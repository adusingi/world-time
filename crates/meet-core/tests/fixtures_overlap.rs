//! `best_overlap` (a special case of `find_meeting_times`) against
//! fixtures/best-overlap.json (the TS `bestOverlap`).
//!
//! The TS code shifts the source hour by one rounded, whole-hour difference
//! taken at the selected source time. That model is exact only when every
//! city's offset from the source is a whole number of hours that does not
//! change during the source day, and the day has 24 hours. In those cases the
//! result must be identical. In the other cases meet-core uses the real local
//! time of every hour, so it is checked against an independent oracle instead.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use meet_core::jiff::civil::{Date, Time};
use meet_core::jiff::{SignedDuration, Timestamp};
use meet_core::tz::{offset_diff_minutes, time_zone};
use meet_core::{best_overlap, best_overlap_request};
use serde::Deserialize;

#[derive(Deserialize)]
struct File {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    source_tz: String,
    date: Date,
    target_tzs: Vec<String>,
    day_start: Timestamp,
    diffs: Vec<i32>,
    hour: u32,
    count: u32,
}

fn zones(c: &Case) -> Vec<&str> {
    std::iter::once(c.source_tz.as_str())
        .chain(c.target_tzs.iter().map(String::as_str))
        .collect()
}

/// True when the TS whole-hour model describes this day exactly.
fn ts_model_is_exact(c: &Case, day_hours: i64) -> bool {
    let source = time_zone(&c.source_tz).unwrap();
    day_hours == 24
        && zones(c).iter().zip(&c.diffs).all(|(tz, diff)| {
            let tz = time_zone(tz).unwrap();
            (0..24).all(|h| {
                let at = c.day_start + SignedDuration::from_hours(h);
                offset_diff_minutes(&source, &tz, at) == diff * 60
            })
        })
}

/// Brute force from local wall times: (count in 09:00-17:00, minutes outside)
/// for the one-hour slot at `start`, for every zone.
fn oracle_score(c: &Case, start: Timestamp) -> (u32, i64) {
    let end = start + SignedDuration::from_hours(1);
    let (nine, five) = (Time::constant(9, 0, 0, 0), Time::constant(17, 0, 0, 0));
    let mut count = 0;
    let mut out = 0;
    for tz in zones(c) {
        let tz = time_zone(tz).unwrap();
        let (ls, le) = (tz.to_datetime(start), tz.to_datetime(end));
        let minutes = |t: Time| i64::from(t.hour()) * 60 + i64::from(t.minute());
        let s = minutes(ls.time());
        let e = if le.date() > ls.date() {
            24 * 60
        } else {
            minutes(le.time())
        };
        let inside = (e.min(minutes(five)) - s.max(minutes(nine))).max(0);
        out += 60 - inside;
        count += u32::from(inside == 60);
    }
    (count, out)
}

#[test]
fn best_overlap_matches_ts_or_the_oracle() {
    let file: File = common::fixture("best-overlap.json");
    let (mut exact, mut differs) = (0, Vec::new());
    for c in &file.cases {
        let got = best_overlap(&c.source_tz, c.date, &c.target_tzs).unwrap();
        let req = best_overlap_request(&c.source_tz, c.date, &c.target_tzs).unwrap();
        assert_eq!(req.window.start, c.day_start, "{}: day start", c.name);
        let day_hours = req.window.end.duration_since(req.window.start).as_hours();

        if ts_model_is_exact(c, day_hours) {
            exact += 1;
            assert_eq!((got.hour, got.count), (c.hour, c.count), "{}", c.name);
            continue;
        }
        let best = (0..day_hours)
            .map(|h| c.day_start + SignedDuration::from_hours(h))
            .min_by_key(|&t| {
                let (count, out) = oracle_score(c, t);
                (std::cmp::Reverse(count), out, t)
            })
            .unwrap();
        assert_eq!(got.start, best, "{}: oracle start", c.name);
        assert_eq!(
            got.count,
            oracle_score(c, best).0,
            "{}: oracle count",
            c.name
        );
        if (got.hour, got.count) != (c.hour, c.count) {
            differs.push(format!(
                "{}: ts {}h/{} rust {}h/{}",
                c.name, c.hour, c.count, got.hour, got.count
            ));
        }
    }
    println!("{exact} cases where the TS model is exact, all identical");
    println!(
        "{} cases differ from TS:\n  {}",
        differs.len(),
        differs.join("\n  ")
    );
    assert_eq!(
        exact, 111,
        "exact cases changed: regenerate fixtures on purpose only"
    );
    // Every difference is one of three TS shortcuts (see the crate README):
    // DST-day hour index, offset taken at the selected time, rounded half hours.
    assert_eq!(differs.len(), 32, "the set of known differences changed");
}

/// A hand-checked difference: Kolkata is +5:30, so TS rounds London -> Kolkata
/// to +6 h and calls 03:00-04:00 London (08:30-09:30 IST) "in hours" for
/// Kolkata. It is not: 30 minutes are before 09:00.
#[test]
fn half_hour_zone_is_exact_not_rounded() {
    let d = Date::constant(2026, 1, 15);
    let best = best_overlap("Europe/London", d, &["Asia/Kolkata"]).unwrap();
    // 09:00-10:00 London = 14:30-15:30 IST: both fully inside working hours.
    assert_eq!((best.hour, best.count), (9, 2));
    let tokyo = best_overlap("Asia/Kolkata", d, &["Asia/Tokyo"]).unwrap();
    // 09:00 IST = 12:30 JST: both inside, and the earliest such hour.
    assert_eq!((tokyo.hour, tokyo.count), (9, 2));
}
