//! `get_current_time`: the current local time in one or more zones.

use meet_core::jiff::Timestamp;
use meet_core::tz::{offset_minutes, time_zone};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{instant_schema, list_param};
use crate::error::ApiError;
use crate::host::Host;
use crate::http::{Method, Request};
use crate::registry::{QueryParam, Rest, RestInput, Tool};

/// Most zones in one call.
const MAX_ZONES: usize = 100;

/// The current time in some time zones.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetCurrentTimeRequest {
    /// IANA time zone names, 1 to 100, for example ["Asia/Tokyo", "Europe/Paris"].
    #[schemars(length(min = 1, max = 100))]
    pub tzs: Vec<String>,
}

/// The current instant, in UTC and in every requested zone.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct GetCurrentTimeResponse {
    /// The current instant, RFC 3339 in UTC.
    #[schemars(schema_with = "instant_schema")]
    pub now: Timestamp,
    /// The local time in each requested zone, in request order.
    pub times: Vec<CurrentTime>,
}

/// The current local time in one zone.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct CurrentTime {
    /// IANA time zone name.
    pub tz: String,
    /// Local time, RFC 3339 with the local UTC offset, for example "2026-12-07T09:00:00+09:00".
    pub local_time: String,
    /// Local day of the week, for example "Monday".
    pub weekday: String,
    /// UTC offset in minutes (for example 540 for +09:00).
    pub utc_offset_minutes: i32,
    /// Time zone abbreviation, for example "JST" or "CET"; may be a numeric offset like "+0530".
    pub abbreviation: String,
}

const PARAMS: &[QueryParam] = &[QueryParam {
    name: "tz",
    description: "IANA time zones (tzs), comma-separated or repeated.",
    required: true,
    example: "Asia/Tokyo,Europe/Paris",
}];

fn from_query(req: &Request) -> Result<Value, ApiError> {
    let tzs = list_param(req, "tz");
    if tzs.is_empty() {
        return Err(ApiError::invalid("Query parameter \"tz\" is required"));
    }
    Ok(json!({ "tzs": tzs }))
}

/// The local time of `now` in every zone.
fn current_times(now: Timestamp, tzs: &[String]) -> Result<GetCurrentTimeResponse, ApiError> {
    if tzs.is_empty() || tzs.len() > MAX_ZONES {
        return Err(ApiError::invalid(format!(
            "tzs: need 1 to {MAX_ZONES} zones"
        )));
    }
    let times = tzs
        .iter()
        .map(|name| {
            let tz = time_zone(name)?;
            let info = tz.to_offset_info(now);
            Ok(CurrentTime {
                tz: name.clone(),
                local_time: now.display_with_offset(info.offset()).to_string(),
                weekday: format!("{:?}", tz.to_datetime(now).weekday()),
                utc_offset_minutes: offset_minutes(&tz, now),
                abbreviation: info.abbreviation().to_owned(),
            })
        })
        .collect::<Result<Vec<_>, meet_core::Error>>()?;
    Ok(GetCurrentTimeResponse { now, times })
}

/// The `get_current_time` tool.
pub struct GetCurrentTime;

impl Tool for GetCurrentTime {
    const NAME: &'static str = "get_current_time";
    const TITLE: &'static str = "Get the current time";
    const DESCRIPTION: &'static str = "Get the current date and time in one or more IANA time \
        zones: the local time with its UTC offset, the weekday and the zone abbreviation. Use \
        it to learn what \"now\", \"today\" or \"tomorrow\" means for someone before calling \
        find_meeting_times or convert_time. Use search_cities to turn a city name into a zone.";
    const REST: Rest = Rest {
        method: Method::Get,
        path: "/api/v1/time",
        input: RestInput::Query {
            params: PARAMS,
            build: from_query,
        },
    };
    const TAGS: &'static [&'static str] = &["time zones", "clock", "now"];
    const EXAMPLE: &'static str = r#"{"tzs": ["Asia/Tokyo", "Europe/Paris"]}"#;
    type Input = GetCurrentTimeRequest;
    type Output = GetCurrentTimeResponse;

    async fn call(host: &dyn Host, input: Self::Input) -> Result<Self::Output, ApiError> {
        current_times(host.now(), &input.tzs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::memory::MemoryHost;
    use crate::tools::test_support::call;

    #[test]
    fn local_times_at_the_host_clock() {
        let host = MemoryHost::default(); // 2026-12-07T00:00:00Z, a Monday
        let out = call(
            &host,
            "get_current_time",
            json!({ "tzs": ["Asia/Tokyo", "America/New_York", "Asia/Kolkata"] }),
        )
        .unwrap_or_default();
        assert_eq!(out["now"], "2026-12-07T00:00:00Z");
        assert_eq!(out["times"][0]["local_time"], "2026-12-07T09:00:00+09:00");
        assert_eq!(out["times"][0]["abbreviation"], "JST");
        assert_eq!(out["times"][0]["weekday"], "Monday");
        assert_eq!(out["times"][1]["weekday"], "Sunday");
        assert_eq!(out["times"][1]["utc_offset_minutes"], -300);
        assert_eq!(out["times"][2]["utc_offset_minutes"], 330);
    }

    #[test]
    fn rejects_bad_zones_and_counts() {
        let host = MemoryHost::default();
        let err = call(&host, "get_current_time", json!({ "tzs": ["Mars/Base"] })).err();
        assert_eq!(err.map(|e| e.code), Some("unknown_time_zone"));
        let err = call(&host, "get_current_time", json!({ "tzs": [] })).err();
        assert_eq!(err.map(|e| e.code), Some("invalid_request"));
        let url = "https://x.example/api/v1/time".parse().ok();
        let req = url.map(|u| Request::new(Method::Get, u));
        assert!(req.is_some_and(|r| from_query(&r).is_err()));
    }
}
