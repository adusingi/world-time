//! `create_share_link`: a short meeting.mobayilo.com link for some cities.

use meet_core::{City, encode_share_value, is_valid_share_value};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::host::Host;
use crate::http::Method;
use crate::registry::{Effects, Rest, RestInput, Tool};
use crate::shortlinks::save_link;

/// Most cities in one link.
const MAX_CITIES: usize = 50;

/// Cities to show in the planner, source city first.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateShareLinkRequest {
    /// 1 to 50 cities; the first is the source city whose local time the
    /// others are compared to. search_cities results can be passed as-is.
    #[schemars(length(min = 1, max = 50))]
    pub cities: Vec<City>,
}

/// A short link that opens the planner with these cities.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct CreateShareLinkResponse {
    /// The short id, for example "k3Fz9aQ".
    pub id: String,
    /// The short link, for example "https://meeting.mobayilo.com/s/k3Fz9aQ". Give this to people.
    pub url: String,
    /// The same link as a path, for example "/s/k3Fz9aQ".
    pub path: String,
    /// The full link with every city in the query, which works without the short-link store.
    pub long_url: String,
}

/// The `create_share_link` tool.
pub struct CreateShareLink;

impl Tool for CreateShareLink {
    const NAME: &'static str = "create_share_link";
    const TITLE: &'static str = "Create a share link";
    const DESCRIPTION: &'static str = "Create a short, permanent link to the meeting.mobayilo.com \
        planner showing the given cities side by side, so a person can see the time in every city \
        and pick a slot. The first city is the source city. Get cities from search_cities. The \
        same cities always give the same link.";
    const REST: Rest = Rest {
        method: Method::Post,
        path: "/api/v1/share-links",
        input: RestInput::JsonBody,
    };
    // Writes the link to storage; the same cities always give the same link.
    const EFFECTS: Effects = Effects {
        read_only: false,
        idempotent: true,
        open_world: false,
    };
    const TAGS: &'static [&'static str] = &["share", "link", "planner"];
    const EXAMPLE: &'static str = r#"{"cities": [
        {"id": "tokyo", "city": "Tokyo", "country": "Japan", "tz": "Asia/Tokyo", "lat": 35.6895, "lng": 139.6917},
        {"id": "paris", "city": "Paris", "country": "France", "tz": "Europe/Paris", "lat": 48.8566, "lng": 2.3522}]}"#;
    type Input = CreateShareLinkRequest;
    type Output = CreateShareLinkResponse;

    async fn call(host: &dyn Host, input: Self::Input) -> Result<Self::Output, ApiError> {
        let n = input.cities.len();
        if n == 0 || n > MAX_CITIES {
            return Err(ApiError::invalid(format!(
                "cities: need 1 to {MAX_CITIES}, got {n}"
            )));
        }
        if let Some(i) = input.cities.iter().position(|c| !c.is_usable()) {
            return Err(ApiError::invalid(format!(
                "cities[{i}]: needs a name, a known IANA tz and finite lat/lng"
            )));
        }
        let value = encode_share_value(&input.cities);
        if !is_valid_share_value(&value) {
            return Err(ApiError::invalid(
                "cities: too much text for one link; use fewer cities or shorter names",
            ));
        }
        let id = save_link(host, &value)
            .await
            .map_err(|_| ApiError::internal())?;
        let origin = host.origin();
        Ok(CreateShareLinkResponse {
            url: format!("{origin}/s/{id}"),
            path: format!("/s/{id}"),
            long_url: format!("{origin}/?m={value}"),
            id,
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::host::memory::MemoryHost;
    use crate::tools::test_support::call;

    #[test]
    fn same_link_as_the_app() {
        let host = MemoryHost::default();
        // 27.717245000000002 only survives with serde_json's float_roundtrip.
        let cities = json!({ "cities": [
            { "id": "x", "city": "Kathmandu", "country": "Nepal", "tz": "Asia/Kathmandu",
              "lat": 27.717245000000002, "lng": 85.324, "region": "Bagmati" }
        ]});
        let out = call(&host, "create_share_link", cities).unwrap_or_default();
        let value = "Kathmandu_Nepal_Asia%2FKathmandu_27.717245000000002_85.324";
        assert_eq!(
            out["long_url"],
            format!("https://meeting.example/?m={value}")
        );
        let id = out["id"].as_str().unwrap_or_default().to_owned();
        assert_eq!(out["url"], format!("https://meeting.example/s/{id}"));
        assert_eq!(host.kv.borrow().get(&id).map(String::as_str), Some(value));
        assert_eq!(id, meet_core::short_link_ids(value)[0]);
    }

    #[test]
    fn rejects_unusable_cities() {
        let host = MemoryHost::default();
        let empty = call(&host, "create_share_link", json!({ "cities": [] })).err();
        assert_eq!(empty.map(|e| e.code), Some("invalid_request"));
        let bad_tz = json!({ "cities": [
            { "id": "", "city": "X", "country": "", "tz": "Nowhere", "lat": 0, "lng": 0 }
        ]});
        let err = call(&host, "create_share_link", bad_tz)
            .err()
            .map(|e| e.message);
        assert_eq!(
            err.as_deref(),
            Some("cities[0]: needs a name, a known IANA tz and finite lat/lng")
        );
    }
}
