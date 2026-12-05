//! `convert_time`: one local time shown in many zones (meet-core).

use meet_core::{ConvertTimeRequest, ConvertTimeResponse, convert_time};
use serde_json::{Value, json};

use super::{list_param, required_param};
use crate::error::ApiError;
use crate::host::Host;
use crate::http::{Method, Request};
use crate::registry::{QueryParam, Rest, RestInput, Tool};

/// The `convert_time` tool.
pub struct ConvertTime;

const PARAMS: &[QueryParam] = &[
    QueryParam {
        name: "from",
        description: "IANA time zone of the given local time (from_tz).",
        required: true,
        example: "Asia/Tokyo",
    },
    QueryParam {
        name: "to",
        description: "IANA time zones to convert to (to_tzs), comma-separated or repeated.",
        required: true,
        example: "Europe/Paris,America/New_York",
    },
    QueryParam {
        name: "at",
        description: "Local wall-clock time in `from`, YYYY-MM-DDTHH:MM, no offset (local_time).",
        required: true,
        example: "2026-12-07T15:00",
    },
];

fn from_query(req: &Request) -> Result<Value, ApiError> {
    let to = list_param(req, "to");
    if to.is_empty() {
        return Err(ApiError::invalid("Query parameter \"to\" is required"));
    }
    Ok(json!({
        "from_tz": required_param(req, "from")?,
        "to_tzs": to,
        "local_time": required_param(req, "at")?,
    }))
}

impl Tool for ConvertTime {
    const NAME: &'static str = "convert_time";
    const TITLE: &'static str = "Convert a time between zones";
    const DESCRIPTION: &'static str = "Convert a local wall-clock time in one IANA time zone to \
        other time zones, DST-correct. Returns the instant in UTC and, for every zone, the local \
        time with its UTC offset, the offset from the source zone and the calendar-day shift. \
        Reports whether the local time was skipped (gap) or repeated (fold) by a clock change. \
        Use search_cities to turn a city name into a time zone, and get_current_time for now.";
    const REST: Rest = Rest {
        method: Method::Get,
        path: "/api/v1/convert",
        input: RestInput::Query {
            params: PARAMS,
            build: from_query,
        },
    };
    const TAGS: &'static [&'static str] = &["time zones", "conversion", "dst"];
    const EXAMPLE: &'static str = r#"{"from_tz": "Asia/Tokyo",
      "to_tzs": ["Europe/Paris", "America/New_York"], "local_time": "2026-12-07T15:00"}"#;
    type Input = ConvertTimeRequest;
    type Output = ConvertTimeResponse;

    async fn call(_: &dyn Host, input: Self::Input) -> Result<Self::Output, ApiError> {
        Ok(convert_time(&input)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::memory::MemoryHost;
    use crate::tools::test_support::call;

    fn query(q: &str) -> Result<Value, ApiError> {
        let url = format!("https://x.example/api/v1/convert?{q}");
        from_query(&Request::new(
            Method::Get,
            url.parse().map_err(|_| ApiError::internal())?,
        ))
    }

    #[test]
    fn query_maps_to_the_tool_input() {
        let v =
            query("from=Asia/Tokyo&to=Europe/Paris,%20America/New_York&to=UTC&at=2026-12-07T15:00");
        assert_eq!(
            v.ok(),
            Some(json!({
                "from_tz": "Asia/Tokyo",
                "to_tzs": ["Europe/Paris", "America/New_York", "UTC"],
                "local_time": "2026-12-07T15:00"
            }))
        );
        for (q, missing) in [
            ("to=UTC&at=2026-12-07T15:00", "from"),
            ("from=UTC&at=x", "to"),
            ("from=UTC&to=UTC", "at"),
        ] {
            let err = query(q).err().map(|e| e.message);
            assert_eq!(
                err,
                Some(format!("Query parameter \"{missing}\" is required"))
            );
        }
    }

    #[test]
    fn converts_and_rejects() {
        let host = MemoryHost::default();
        let input =
            query("from=Asia/Tokyo&to=America/New_York&at=2026-12-07T08:00").unwrap_or_default();
        let out = call(&host, "convert_time", input).unwrap_or_default();
        assert_eq!(out["instant"], "2026-12-06T23:00:00Z");
        assert_eq!(out["to"][0]["local_time"], "2026-12-06T18:00:00-05:00");
        let bad = query("from=Asia/Tokyo&to=UTC&at=tomorrow").unwrap_or_default();
        let err = call(&host, "convert_time", bad).err();
        assert_eq!(err.map(|e| e.code), Some("invalid_request"));
    }
}
