//! The agent-facing tools. Each file defines one [`Tool`](crate::registry::Tool);
//! the registry lists them.

mod cities;
mod convert;
mod current_time;
mod meeting_times;
mod share_link;

pub use cities::{CityMatch, SearchCities, SearchCitiesRequest, SearchCitiesResponse};
pub use convert::ConvertTime;
pub use current_time::{
    CurrentTime, GetCurrentTime, GetCurrentTimeRequest, GetCurrentTimeResponse,
};
pub use meeting_times::FindMeetingTimes;
pub use share_link::{CreateShareLink, CreateShareLinkRequest, CreateShareLinkResponse};

use crate::error::ApiError;
use crate::http::Request;

/// JSON Schema of an RFC 3339 instant (jiff 1.x has no `schemars` impl).
fn instant_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({ "type": "string", "format": "date-time" })
}

/// A list query parameter: repeated (`?tz=a&tz=b`), comma-separated
/// (`?tz=a,b`) or both. Empty items are dropped.
fn list_param(req: &Request, name: &str) -> Vec<String> {
    req.query_all(name)
        .iter()
        .flat_map(|v| v.split(','))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

/// A required query parameter, trimmed.
fn required_param(req: &Request, name: &str) -> Result<String, ApiError> {
    req.query(name)
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
        .ok_or_else(|| ApiError::invalid(format!("Query parameter \"{name}\" is required")))
}

#[cfg(test)]
pub(crate) mod test_support {
    //! Run a tool through the registry, as the REST and MCP layers do.

    use serde_json::Value;

    use crate::error::ApiError;
    use crate::host::Host;
    use crate::registry::tool;

    pub fn call(host: &dyn Host, name: &str, input: Value) -> Result<Value, ApiError> {
        let def = tool(name).ok_or_else(|| ApiError::not_found(name))?;
        let raw = pollster::block_on(def.call(host, input))?;
        serde_json::from_str(raw.get()).map_err(|_| ApiError::internal())
    }
}
