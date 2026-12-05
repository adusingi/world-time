//! meet-core's tz maths against fixtures/timezone.json (the TS behaviour).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use meet_core::jiff::civil::DateTime;
use meet_core::jiff::tz::AmbiguousOffset;
use meet_core::jiff::{SignedDuration, Timestamp};
use meet_core::tz::{hour_diff, offset_minutes, time_zone, wall_to_instant};
use serde::Deserialize;

#[derive(Deserialize)]
struct File {
    wall_to_instant: Vec<WallCase>,
    hour_diff: Vec<DiffCase>,
}

#[derive(Deserialize)]
struct WallCase {
    tz: String,
    wall: DateTime,
    instant: Timestamp,
    offset_minutes: i32,
}

#[derive(Deserialize)]
struct DiffCase {
    from: String,
    to: String,
    instant: Timestamp,
    hours: i32,
}

/// Same instant for every unambiguous wall time. In a DST gap or fold the TS
/// two-pass probe and the "compatible" policy may differ; each difference
/// must be exactly the documented one (see the crate README):
/// - gap: TS reads the skipped time with the offset *after* the gap, which
///   lands before it (New York 02:30 -> 01:30 EST); meet-core reads it with
///   the offset before the gap, which moves it forward (03:30 EDT);
/// - fold: TS takes the later occurrence in zones east of UTC (Sydney);
///   meet-core always takes the earlier one.
#[test]
fn wall_to_instant_matches_ts_except_documented_dst_cases() {
    let file: File = common::fixture("timezone.json");
    let (mut same, mut gaps, mut folds) = (0, 0, 0);
    for c in &file.wall_to_instant {
        let tz = time_zone(&c.tz).unwrap();
        let rust = wall_to_instant(&tz, c.wall).unwrap();
        if rust == c.instant {
            same += 1;
            continue;
        }
        let ctx = format!("{} {} ts={} rust={rust}", c.tz, c.wall, c.instant);
        match tz.to_ambiguous_timestamp(c.wall).offset() {
            AmbiguousOffset::Gap { before, after } => {
                gaps += 1;
                assert_eq!(c.instant, after.to_timestamp(c.wall).unwrap(), "{ctx}");
                assert_eq!(rust, before.to_timestamp(c.wall).unwrap(), "{ctx}");
                assert!(rust > c.instant, "{ctx}");
            }
            AmbiguousOffset::Fold { before, after } => {
                folds += 1;
                assert_eq!(c.instant, after.to_timestamp(c.wall).unwrap(), "{ctx}");
                assert_eq!(rust, before.to_timestamp(c.wall).unwrap(), "{ctx}");
            }
            AmbiguousOffset::Unambiguous { .. } => panic!("unexpected difference: {ctx}"),
        }
    }
    println!("wall_to_instant: {same} same, {gaps} gap and {folds} fold differences");
    assert!(same > 1500, "too few cases matched: {same}");
    assert!(
        gaps > 0 && folds > 0,
        "the fixtures must cover both DST cases"
    );
}

/// The offset at the TS instant is always the same: offsets never differ, only
/// the choice of instant in a gap or fold.
#[test]
fn offset_minutes_matches_ts() {
    let file: File = common::fixture("timezone.json");
    for c in &file.wall_to_instant {
        let tz = time_zone(&c.tz).unwrap();
        assert_eq!(
            offset_minutes(&tz, c.instant),
            c.offset_minutes,
            "{} {}",
            c.tz,
            c.instant
        );
    }
}

#[test]
fn hour_diff_matches_ts() {
    let file: File = common::fixture("timezone.json");
    assert!(file.hour_diff.len() > 800);
    for c in &file.hour_diff {
        let (from, to) = (time_zone(&c.from).unwrap(), time_zone(&c.to).unwrap());
        let got = hour_diff(&from, &to, c.instant);
        assert_eq!(got, c.hours, "{} -> {} at {}", c.from, c.to, c.instant);
    }
}

/// Kiritimati skipped 1994-12-31 entirely (-10:00 -> +14:00). The whole day
/// is one 24-hour gap, so every wall time on it moves forward by a day.
#[test]
fn kiritimati_skipped_day_moves_forward() {
    let tz = time_zone("Pacific/Kiritimati").unwrap();
    let noon: DateTime = "1994-12-31T12:00".parse().unwrap();
    let got = wall_to_instant(&tz, noon).unwrap();
    let ts_answer: Timestamp = "1994-12-30T22:00:00Z".parse().unwrap(); // 12-30 12:00 -10:00
    assert_eq!(
        got.duration_since(ts_answer),
        SignedDuration::from_hours(24)
    );
    assert_eq!(tz.to_datetime(got).to_string(), "1995-01-01T12:00:00");
}
