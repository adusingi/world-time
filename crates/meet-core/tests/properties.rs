//! Property tests: DST round-trips and search invariants.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use meet_core::jiff::{SignedDuration, Timestamp};
use meet_core::tz::{hour_diff, offset_diff_minutes, offset_minutes, time_zone, wall_to_instant};
use meet_core::{
    FindMeetingTimesRequest, Participant, TimeWindow, WorkTime, encode_share_value,
    find_meeting_times, parse_share_value,
};
use proptest::prelude::*;

const ZONES: &[&str] = &[
    "America/New_York",
    "Europe/Paris",
    "Australia/Sydney",
    "Australia/Lord_Howe",
    "Asia/Kolkata",
    "Asia/Kathmandu",
    "Pacific/Chatham",
    "Pacific/Kiritimati",
    "America/St_Johns",
    "Asia/Tokyo",
    "UTC",
];

fn zone() -> impl Strategy<Value = &'static str> {
    prop::sample::select(ZONES)
}

/// Any minute from 1990 to 2040.
fn instant() -> impl Strategy<Value = Timestamp> {
    (631_152_000_i64 / 60..2_208_988_800_i64 / 60)
        .prop_map(|m| Timestamp::from_second(m * 60).unwrap())
}

proptest! {
    /// instant -> local wall time -> instant gives the instant back, except in
    /// a fold, where it gives the first occurrence of that wall time.
    #[test]
    fn wall_round_trip(tz in zone(), t in instant()) {
        let tz = time_zone(tz).unwrap();
        let wall = tz.to_datetime(t);
        let back = wall_to_instant(&tz, wall).unwrap();
        prop_assert_eq!(tz.to_datetime(back), wall);
        prop_assert!(back <= t);
        if back != t {
            prop_assert!(tz.to_ambiguous_timestamp(wall).is_ambiguous());
        }
    }

    /// Offsets are consistent with the wall time, and differences are antisymmetric.
    #[test]
    fn offsets_are_consistent(a in zone(), b in zone(), t in instant()) {
        let (a, b) = (time_zone(a).unwrap(), time_zone(b).unwrap());
        let local = meet_core::jiff::tz::TimeZone::UTC.to_datetime(t);
        let shifted = local + SignedDuration::from_mins(i64::from(offset_minutes(&a, t)));
        prop_assert_eq!(shifted, a.to_datetime(t));
        prop_assert_eq!(offset_diff_minutes(&a, &b, t), -offset_diff_minutes(&b, &a, t));
        let d = offset_diff_minutes(&a, &b, t);
        prop_assert!((hour_diff(&a, &b, t) * 60 - d).abs() <= 30);
    }

    /// Every slot lies in the window, has the asked length, starts on the step
    /// grid, and the slots come in rank order.
    #[test]
    fn search_invariants(
        zones in prop::collection::vec(zone(), 1..5),
        start in instant(),
        hours in 1_i64..72,
        duration in 15_u32..180,
        step in prop::sample::select(&[15_u32, 30, 60][..]),
    ) {
        let window = TimeWindow { start, end: start + SignedDuration::from_hours(hours) };
        prop_assume!(i64::from(duration) <= hours * 60);
        let participants = zones.iter().map(|tz| Participant {
            name: None,
            tz: (*tz).to_owned(),
            work_start: "09:00".parse::<WorkTime>().unwrap(),
            work_end: "17:00".parse::<WorkTime>().unwrap(),
            busy: Vec::new(),
        }).collect();
        let req = FindMeetingTimesRequest {
            participants, window, duration_minutes: duration, step_minutes: step, max_results: 20,
        };
        let res = find_meeting_times(&req).unwrap();
        let len = SignedDuration::from_mins(i64::from(duration));
        for s in &res.slots {
            prop_assert!(s.start >= window.start && s.end <= window.end);
            prop_assert_eq!(s.end.duration_since(s.start), len);
            prop_assert_eq!(s.start.duration_since(window.start).as_mins() % i64::from(step), 0);
            let in_hours = s.participants.iter().filter(|p| p.in_working_hours).count();
            prop_assert_eq!(in_hours, s.participants_in_hours as usize);
        }
        for pair in res.slots.windows(2) {
            let key = |s: &meet_core::MeetingSlot| {
                (s.participants_busy, std::cmp::Reverse(s.participants_in_hours), s.out_of_hours_minutes, s.start)
            };
            prop_assert!(key(&pair[0]) < key(&pair[1]));
        }
    }

    /// Any text survives the share-link wire format.
    #[test]
    fn share_value_round_trip(name in "\\PC{1,20}", country in "\\PC{0,20}",
                              lat in -90.0_f64..90.0, lng in -180.0_f64..180.0) {
        let city = meet_core::City {
            id: String::new(), city: name, country, tz: "Asia/Tokyo".into(), lat, lng,
        };
        let shared = parse_share_value(&encode_share_value(std::slice::from_ref(&city))).unwrap();
        prop_assert_eq!(&shared.source.city, &city.city);
        prop_assert_eq!(&shared.source.country, &city.country);
        prop_assert_eq!(shared.source.lat.to_bits(), city.lat.to_bits());
        prop_assert_eq!(shared.source.lng.to_bits(), city.lng.to_bits());
    }
}
