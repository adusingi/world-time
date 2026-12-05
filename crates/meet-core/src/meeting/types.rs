//! Request and response types of [`find_meeting_times`](super::find_meeting_times).
//!
//! They are the JSON schema of the REST API, the MCP tool and the UTCP manual:
//! instants are RFC 3339 strings, zones are IANA names, durations are whole
//! minutes. Field doc comments become schema descriptions, so they are written
//! for the agent that reads them.

use std::fmt;
use std::str::FromStr;

use jiff::Timestamp;
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Default distance between two candidate start times, in minutes.
pub const DEFAULT_STEP_MINUTES: u32 = 15;
/// Default number of slots returned.
pub const DEFAULT_MAX_RESULTS: u32 = 10;

/// Find the best times for a meeting of duration_minutes inside window, for
/// participants in different time zones, ranked best first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FindMeetingTimesRequest {
    /// The people (or cities) who meet: 1 to 100 entries.
    #[schemars(length(min = 1, max = 100))]
    pub participants: Vec<Participant>,
    /// Where to search: every slot starts and ends inside this window. At most 31 days long.
    pub window: TimeWindow,
    /// Meeting length in minutes, 1 to 1440. Example: 30.
    #[schemars(range(min = 1, max = 1440))]
    pub duration_minutes: u32,
    /// Minutes between two candidate start times, 5 to 1440. Default 15.
    /// Candidates start exactly at window.start and then every step, so give
    /// an aligned window.start (for example on the hour).
    #[serde(default = "default_step")]
    #[schemars(range(min = 5, max = 1440))]
    pub step_minutes: u32,
    /// How many slots to return, best first, 1 to 100. Default 10.
    #[serde(default = "default_max_results")]
    #[schemars(range(min = 1, max = 100))]
    pub max_results: u32,
}

fn default_step() -> u32 {
    DEFAULT_STEP_MINUTES
}
fn default_max_results() -> u32 {
    DEFAULT_MAX_RESULTS
}

/// One person (or city) in the meeting, with local working hours and busy times.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Participant {
    /// Optional label, for example "Aiko" or "Paris office". Echoed back in the results.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// IANA time zone name, for example "Asia/Tokyo" or "America/New_York".
    /// Not an abbreviation like "EST" and not a city name: use the
    /// search_cities tool to turn a city name into its time zone.
    pub tz: String,
    /// Start of the working day as local wall time "HH:MM" in tz. Default "09:00".
    #[serde(default = "WorkTime::default_start")]
    pub work_start: WorkTime,
    /// End of the working day as local wall time "HH:MM" in tz; "24:00" means
    /// midnight. Default "17:00". An end before work_start means the shift
    /// runs past midnight (for example "22:00" to "06:00").
    #[serde(default = "WorkTime::default_end")]
    pub work_end: WorkTime,
    /// Times this participant cannot meet (for example calendar events), at most 1000. Default none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(max = 1000))]
    pub busy: Vec<TimeWindow>,
}

/// A half-open time interval [start, end) between two instants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TimeWindow {
    /// Start instant, RFC 3339 with an offset, for example "2026-12-07T09:00:00+09:00" or "2026-12-07T00:00:00Z".
    #[schemars(schema_with = "crate::schema::instant")]
    pub start: Timestamp,
    /// End instant, RFC 3339 with an offset; must be after start. Not included in the interval.
    #[schemars(schema_with = "crate::schema::instant")]
    pub end: Timestamp,
}

/// The ranked meeting slots, best first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FindMeetingTimesResponse {
    /// Best slots first, at most max_results. Ranking: fewest participants with
    /// a busy clash (a clash means someone cannot attend), then most
    /// participants inside working hours, then fewest minutes outside working
    /// hours, then earliest start.
    pub slots: Vec<MeetingSlot>,
    /// How many candidate start times were scored.
    pub candidates_evaluated: u32,
}

/// One candidate meeting time and how it suits each participant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MeetingSlot {
    /// Start instant, RFC 3339 in UTC, for example "2026-12-07T00:00:00Z".
    #[schemars(schema_with = "crate::schema::instant")]
    pub start: Timestamp,
    /// End instant, RFC 3339 in UTC.
    #[schemars(schema_with = "crate::schema::instant")]
    pub end: Timestamp,
    /// Number of participants for whom the whole slot is inside working hours.
    pub participants_in_hours: u32,
    /// Number of participants with a busy interval that overlaps the slot.
    pub participants_busy: u32,
    /// Total minutes, summed over participants, of the slot outside their working hours.
    pub out_of_hours_minutes: u32,
    /// One entry per participant, in request order.
    pub participants: Vec<ParticipantTime>,
}

/// The slot as one participant lives it, in their local time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ParticipantTime {
    /// The participant's label, if the request gave one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The participant's IANA time zone name.
    pub tz: String,
    /// Local start time, RFC 3339 with the local UTC offset, for example "2026-12-07T09:00:00+09:00".
    pub local_start: String,
    /// Local end time, RFC 3339 with the local UTC offset.
    pub local_end: String,
    /// The participant's UTC offset at the slot start, in minutes (for example 540 for +09:00, -300 for -05:00).
    pub utc_offset_minutes: i32,
    /// True when the whole slot is inside this participant's working hours.
    pub in_working_hours: bool,
    /// Minutes of the slot outside this participant's working hours (0 when in_working_hours).
    pub out_of_hours_minutes: u32,
    /// True when one of this participant's busy intervals overlaps the slot.
    pub busy: bool,
}

/// A local time of day "HH:MM", from "00:00" to "24:00".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WorkTime(u16);

impl JsonSchema for WorkTime {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "WorkTime".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        crate::schema::work_time()
    }
}

impl WorkTime {
    /// `"24:00"`, the end of the day.
    pub const END_OF_DAY: Self = Self(24 * 60);

    /// A time of day from minutes after midnight (0 to 1440).
    #[must_use]
    pub fn from_minutes(minutes: u16) -> Option<Self> {
        (minutes <= Self::END_OF_DAY.0).then_some(Self(minutes))
    }

    /// Minutes after midnight.
    #[must_use]
    pub fn minutes(self) -> u16 {
        self.0
    }

    /// `"09:00"`, the default start of the working day.
    pub(super) fn default_start() -> Self {
        Self(9 * 60)
    }

    /// `"17:00"`, the default end of the working day.
    pub(super) fn default_end() -> Self {
        Self(17 * 60)
    }
}

impl fmt::Display for WorkTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.0 / 60, self.0 % 60)
    }
}

impl FromStr for WorkTime {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let err = || format!("expected \"HH:MM\" from 00:00 to 24:00, got {s:?}");
        let (h, m) = s.split_once(':').ok_or_else(err)?;
        let two_digits = |p: &str| p.len() == 2 && p.bytes().all(|b| b.is_ascii_digit());
        if !two_digits(h) || !two_digits(m) {
            return Err(err());
        }
        let h: u16 = h.parse().map_err(|_| err())?;
        let m: u16 = m.parse().map_err(|_| err())?;
        if h > 24 || m > 59 {
            return Err(err());
        }
        Self::from_minutes(h * 60 + m).ok_or_else(err)
    }
}

impl Serialize for WorkTime {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for WorkTime {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_time_parses_and_prints() {
        assert_eq!("09:30".parse::<WorkTime>().unwrap().minutes(), 570);
        assert_eq!("24:00".parse::<WorkTime>().unwrap(), WorkTime::END_OF_DAY);
        assert_eq!(WorkTime::from_minutes(65).unwrap().to_string(), "01:05");
        for bad in ["9:00", "24:01", "12:60", "ab:cd", "1200", "-1:00", "+1:00"] {
            assert!(bad.parse::<WorkTime>().is_err(), "{bad}");
        }
    }
}
