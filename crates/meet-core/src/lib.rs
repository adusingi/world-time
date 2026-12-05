//! Pure domain logic of meeting.mobayilo.com.
//!
//! - [`tz`]: DST-correct time-zone maths on `jiff` with a bundled tz database;
//!   [`convert_time`] converts one local time to many zones.
//! - [`find_meeting_times`]: rank meeting slots for people in many zones;
//!   [`best_overlap`] is the converter panel's suggestion as a special case.
//! - Share links: the `m` wire format ([`encode_share_value`],
//!   [`parse_share_query`]) and short-link ids ([`short_link_ids`]),
//!   byte-identical to the TypeScript and JavaScript code they replace.
//!
//! Every public request and response type implements `serde` and
//! `schemars::JsonSchema`: they are the REST, MCP and UTCP schemas.
//!
//! No I/O, no async, no clock: the same code runs natively and in WASM.
//! The crate README lists where it differs, on purpose, from the old TS code.

#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod city;
mod convert;
mod error;
mod jsnum;
mod meeting;
mod percent;
mod schema;
mod share;
mod shortlink;
pub mod tz;

pub use city::{City, city_key};
pub use convert::{
    ConvertTimeRequest, ConvertTimeResponse, MAX_CONVERT_TARGETS, Resolution, ZonedTime,
    convert_time,
};
pub use error::Error;
pub use meeting::{
    BestOverlap, DEFAULT_MAX_RESULTS, DEFAULT_STEP_MINUTES, FindMeetingTimesRequest,
    FindMeetingTimesResponse, MAX_BUSY_PER_PARTICIPANT, MAX_PARTICIPANTS, MAX_RESULTS,
    MAX_SEARCH_WORK, MAX_WINDOW_DAYS, MIN_STEP_MINUTES, MeetingSlot, Participant, ParticipantTime,
    TimeWindow, WorkTime, best_overlap, best_overlap_request, find_meeting_times, search_work,
};
pub use share::{
    SHARE_PARAM, SharedCities, encode_share_value, parse_share_query, parse_share_value,
};
pub use shortlink::{
    MAX_SHARE_VALUE_LEN, SHORT_ID_LEN, SHORT_ID_MAX_LEN, SHORT_ID_MIN_LEN, is_valid_share_value,
    is_valid_short_id, short_link_hash, short_link_ids,
};

/// The `jiff` version this crate's public API uses (`Timestamp`, `TimeZone`, `civil::Date`).
pub use jiff;
