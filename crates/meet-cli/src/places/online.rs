//! City lookup on Open-Meteo, through the registry's `search_cities` tool:
//! the same mapping as the API, run on this machine.

use meet_tools::tools::CityMatch;
use serde_json::json;

use super::index::fold;
use crate::error::CliError;
use crate::host::NativeHost;

/// Most results asked for; the best ones come first.
const COUNT: u32 = 20;

/// Open-Meteo matches for `name`, inside `area` when given, most populous
/// first.
///
/// # Errors
/// The tool's error (exit 5 when Open-Meteo cannot be reached).
pub fn candidates(
    host: &NativeHost,
    name: &str,
    area: Option<&str>,
) -> Result<Vec<CityMatch>, CliError> {
    let mut found = search(host, name, COUNT)?;
    if let Some(area) = area {
        let a = fold(area);
        found.retain(|m| {
            [
                Some(&m.city.country),
                m.country_code.as_ref(),
                m.region.as_ref(),
            ]
            .into_iter()
            .flatten()
            .any(|v| fold(v) == a)
        });
    }
    found.sort_by_key(|m| std::cmp::Reverse(m.population.unwrap_or(0)));
    Ok(found)
}

/// Run `search_cities` against Open-Meteo.
///
/// # Errors
/// The tool's error, as a [`CliError`].
pub fn search(host: &NativeHost, query: &str, count: u32) -> Result<Vec<CityMatch>, CliError> {
    let def = meet_tools::tool("search_cities")
        .ok_or_else(|| CliError::internal("search_cities is not in the registry"))?;
    let input = json!({ "query": query, "count": count });
    let raw = pollster::block_on(def.call(host, input))?;
    let value: serde_json::Value =
        serde_json::from_str(raw.get()).map_err(|e| CliError::internal(e.to_string()))?;
    let cities = value["cities"].as_array().cloned().unwrap_or_default();
    Ok(cities.iter().filter_map(from_json).collect())
}

/// A `CityMatch` back from its JSON (the type is output-only).
fn from_json(v: &serde_json::Value) -> Option<CityMatch> {
    Some(CityMatch {
        city: serde_json::from_value(v.clone()).ok()?,
        region: v["region"].as_str().map(str::to_owned),
        country_code: v["country_code"].as_str().map(str::to_owned),
        population: v["population"].as_u64(),
    })
}
