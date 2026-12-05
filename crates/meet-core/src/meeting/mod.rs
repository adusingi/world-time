//! Find the best meeting times for people in many time zones.
//!
//! [`find_meeting_times`] is the general search behind the REST API and the
//! MCP tool. [`best_overlap`] is the converter panel's one-hour suggestion,
//! expressed as a special case of it.

mod budget;
mod overlap;
mod schedule;
mod search;
mod types;

pub use budget::{MAX_SEARCH_WORK, search_work};
pub use overlap::{BestOverlap, best_overlap, best_overlap_request};
pub use search::{
    MAX_BUSY_PER_PARTICIPANT, MAX_PARTICIPANTS, MAX_RESULTS, MAX_WINDOW_DAYS, MIN_STEP_MINUTES,
    find_meeting_times,
};
pub use types::{
    DEFAULT_MAX_RESULTS, DEFAULT_STEP_MINUTES, FindMeetingTimesRequest, FindMeetingTimesResponse,
    MeetingSlot, Participant, ParticipantTime, TimeWindow, WorkTime,
};
