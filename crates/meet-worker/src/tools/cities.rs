//! `search_cities`: city name → IANA time zone, via Open-Meteo geocoding.
//!
//! Same mapping as the app's `src/geocode.ts`: id `geo-<open-meteo id>`,
//! coordinates rounded to 4 decimals, results without a zone dropped,
//! duplicates (same 2-decimal key) dropped. Upstream answers are cached at
//! the edge for a day.

use std::collections::HashSet;

use meet_core::City;
use meet_core::tz::is_time_zone;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use url::Url;

use super::required_param;
use crate::error::ApiError;
use crate::host::{Host, HostError};
use crate::http::{Method, Request};
use crate::registry::{Effects, QueryParam, Rest, RestInput, Tool};

const ENDPOINT: &str = "https://geocoding-api.open-meteo.com/v1/search";
const CACHE_SECONDS: u32 = 24 * 60 * 60;
const MAX_COUNT: u32 = 20;
const MAX_QUERY_CHARS: usize = 100;

/// Search cities by name.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SearchCitiesRequest {
    /// City name or its beginning, 2 to 100 characters, for example "Kigali" or "san fran".
    #[schemars(length(min = 2, max = 100))]
    pub query: String,
    /// Most matches to return, 1 to 20. Default 8.
    #[serde(default = "default_count")]
    #[schemars(range(min = 1, max = 20))]
    pub count: u32,
}

fn default_count() -> u32 {
    8
}

/// Matching cities, most populous first.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct SearchCitiesResponse {
    /// The matches; empty when nothing matches.
    pub cities: Vec<CityMatch>,
}

/// One matching city. Its fields are a `City`, so a match can be passed
/// as-is to create_share_link, and its `tz` to the other tools.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct CityMatch {
    /// The city: id, name, country, IANA time zone `tz`, coordinates.
    #[serde(flatten)]
    pub city: City,
    /// First-level region, for example "California", when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    /// ISO 3166-1 alpha-2 country code, for example "US", when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub country_code: Option<String>,
    /// Population, when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub population: Option<u64>,
}

/// The fields we read from an Open-Meteo result.
#[derive(Deserialize)]
struct GeoResult {
    id: u64,
    name: String,
    latitude: f64,
    longitude: f64,
    timezone: Option<String>,
    country: Option<String>,
    country_code: Option<String>,
    admin1: Option<String>,
    population: Option<u64>,
}

#[derive(Deserialize)]
struct GeoResponse {
    #[serde(default)]
    results: Vec<GeoResult>,
}

/// The Open-Meteo URL for a query (also the cache key).
fn upstream_url(query: &str, count: u32) -> Result<Url, ApiError> {
    let count = count.to_string();
    let params = [
        ("name", query),
        ("count", count.as_str()),
        ("language", "en"),
        ("format", "json"),
    ];
    Url::parse_with_params(ENDPOINT, params).map_err(|_| ApiError::internal())
}

/// JS `Number(x.toFixed(4))`.
fn round4(x: f64) -> f64 {
    format!("{x:.4}").parse().unwrap_or(x)
}

/// Map an Open-Meteo body to matches, like `src/geocode.ts`.
fn parse_matches(body: &str) -> Result<Vec<CityMatch>, ApiError> {
    let parsed: GeoResponse =
        serde_json::from_str(body).map_err(|_| ApiError::upstream("City search"))?;
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for r in parsed.results {
        let Some(tz) = r.timezone.filter(|tz| is_time_zone(tz)) else {
            continue;
        };
        let city = City {
            id: format!("geo-{}", r.id),
            city: r.name,
            country: r
                .country
                .or_else(|| r.country_code.clone())
                .unwrap_or_default(),
            tz,
            lat: round4(r.latitude),
            lng: round4(r.longitude),
        };
        if seen.insert(city.key()) {
            out.push(CityMatch {
                city,
                region: r.admin1,
                country_code: r.country_code,
                population: r.population,
            });
        }
    }
    Ok(out)
}

const PARAMS: &[QueryParam] = &[
    QueryParam {
        name: "q",
        description: "City name or its beginning (query), 2 to 100 characters.",
        required: true,
        example: "Kigali",
    },
    QueryParam {
        name: "count",
        description: "Most matches to return (count), 1 to 20. Default 8.",
        required: false,
        example: "5",
    },
];

fn from_query(req: &Request) -> Result<Value, ApiError> {
    let mut input = json!({ "query": required_param(req, "q")? });
    if let Some(count) = req.query("count") {
        let n: u32 = count
            .trim()
            .parse()
            .map_err(|_| ApiError::invalid("Query parameter \"count\" must be a whole number"))?;
        input["count"] = json!(n);
    }
    Ok(input)
}

/// The `search_cities` tool.
pub struct SearchCities;

impl Tool for SearchCities {
    const NAME: &'static str = "search_cities";
    const TITLE: &'static str = "Search cities";
    const DESCRIPTION: &'static str = "Look up cities by name and get each one's IANA time zone \
        (`tz`), country and coordinates, most populous first. Use it to turn a city name such \
        as \"Kigali\" or \"Paris\" into the time zone that find_meeting_times, convert_time and \
        get_current_time need. A name can match several places (Paris, France and Paris, Texas); \
        check country and region. Results can be passed as-is to create_share_link.";
    const REST: Rest = Rest {
        method: Method::Get,
        path: "/api/v1/cities",
        input: RestInput::Query {
            params: PARAMS,
            build: from_query,
        },
    };
    const EFFECTS: Effects = Effects::LOOKUP;
    const TAGS: &'static [&'static str] = &["cities", "geocoding", "time zones"];
    const EXAMPLE: &'static str = r#"{"query": "Kigali", "count": 5}"#;
    type Input = SearchCitiesRequest;
    type Output = SearchCitiesResponse;

    async fn call(host: &dyn Host, input: Self::Input) -> Result<Self::Output, ApiError> {
        let query = input.query.trim();
        let chars = query.chars().count();
        if !(2..=MAX_QUERY_CHARS).contains(&chars) {
            return Err(ApiError::invalid("query: must be 2 to 100 characters"));
        }
        if !(1..=MAX_COUNT).contains(&input.count) {
            return Err(ApiError::invalid("count: must be 1 to 20"));
        }
        let url = upstream_url(query, input.count)?;
        let body = host
            .fetch_cached(url.as_str(), CACHE_SECONDS)
            .await
            .map_err(|e| match e {
                HostError::Upstream | HostError::Storage => ApiError::upstream("City search"),
            })?;
        Ok(SearchCitiesResponse {
            cities: parse_matches(&body)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::memory::MemoryHost;
    use crate::tools::test_support::call;

    const PARIS: &str = r#"{"results":[
        {"id":2988507,"name":"Paris","latitude":48.85341,"longitude":2.3488,"timezone":"Europe/Paris",
         "country":"France","country_code":"FR","admin1":"Île-de-France","population":2138551},
        {"id":2988506,"name":"Paris","latitude":48.853411,"longitude":2.348801,"timezone":"Europe/Paris","country":"France"},
        {"id":4717560,"name":"Paris","latitude":33.66094,"longitude":-95.55551,"timezone":"America/Chicago",
         "country_code":"US","admin1":"Texas"},
        {"id":1,"name":"Nowhere","latitude":0,"longitude":0}
    ],"generationtime_ms":0.5}"#;

    fn host() -> MemoryHost {
        let url = upstream_url("Paris", 8)
            .map(String::from)
            .unwrap_or_default();
        MemoryHost {
            http: [(url, PARIS.to_owned())].into(),
            ..MemoryHost::default()
        }
    }

    #[test]
    fn maps_like_the_app() {
        let host = host();
        let out = call(&host, "search_cities", json!({ "query": "  Paris " })).unwrap_or_default();
        let cities = out["cities"].as_array().cloned().unwrap_or_default();
        assert_eq!(cities.len(), 2, "duplicate key and zoneless result dropped");
        assert_eq!(
            cities[0],
            json!({ "id": "geo-2988507", "city": "Paris", "country": "France", "tz": "Europe/Paris",
                    "lat": 48.8534, "lng": 2.3488, "region": "Île-de-France", "country_code": "FR",
                    "population": 2_138_551 })
        );
        assert_eq!(
            (&cities[1]["country"], &cities[1]["tz"]),
            (&json!("US"), &json!("America/Chicago"))
        );
        let want = "https://geocoding-api.open-meteo.com/v1/search?name=Paris&count=8&language=en&format=json";
        assert_eq!(host.fetched.borrow().as_slice(), [want]);
    }

    #[test]
    fn empty_bad_and_failing_searches() {
        let url = upstream_url("Zzzq", 8)
            .map(String::from)
            .unwrap_or_default();
        let host = MemoryHost {
            http: [(url, r#"{"generationtime_ms":0.1}"#.to_owned())].into(),
            ..MemoryHost::default()
        };
        let out = call(&host, "search_cities", json!({ "query": "Zzzq" })).unwrap_or_default();
        assert_eq!(out, json!({ "cities": [] }));
        let short = call(&host, "search_cities", json!({ "query": " a " })).err();
        assert_eq!(short.map(|e| e.code), Some("invalid_request"));
        let many = call(
            &host,
            "search_cities",
            json!({ "query": "Paris", "count": 21 }),
        )
        .err();
        assert_eq!(many.map(|e| e.code), Some("invalid_request"));
        let down = call(&host, "search_cities", json!({ "query": "Lima" })).err();
        assert_eq!(
            down.map(|e| (e.status, e.code)),
            Some((502, "upstream_error"))
        );
    }

    #[test]
    fn query_mapping() {
        let req = |q: &str| {
            let url = format!("https://x.example/api/v1/cities?{q}");
            Request::new(Method::Get, url.parse().unwrap())
        };
        assert_eq!(
            from_query(&req("q=S%C3%A3o+Paulo&count=3")).ok(),
            Some(json!({ "query": "São Paulo", "count": 3 }))
        );
        assert!(from_query(&req("q=Lima&count=many")).is_err());
        assert!(from_query(&req("count=3")).is_err());
    }
}
