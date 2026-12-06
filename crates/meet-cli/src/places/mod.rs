//! Places on the command line: an IANA zone ("Asia/Tokyo", "UTC") or a city
//! name ("Tokyo", "Paris, FR", "Portland, Oregon", "Bombay").
//!
//! A city resolves offline from the bundled GeoNames list, deterministically:
//!
//! 1. Exact names beat aliases ("NYC", "Bombay"), which beat name prefixes
//!    ("san fran"); only the best tier that matches counts.
//! 2. A qualifier after a comma keeps cities in that country (code or name)
//!    or region (name, or a code such as "OR" for Oregon).
//! 3. The most populous city wins when it has at least
//!    [`DOMINANCE`] times the people of the next one ("Paris" is Paris,
//!    France). Otherwise the name is ambiguous: exit 4, with the candidates.
//!
//! A city that is not in the list is looked up on Open-Meteo, unless
//! `--offline` is set; `--online` asks Open-Meteo first.

pub mod index;
pub mod online;

use meet_core::City;
use meet_core::tz::is_time_zone;
use meet_tools::tools::CityMatch;

use crate::error::{CliError, EXIT_PLACE};
use crate::host::NativeHost;
use index::{Entry, MatchKind, entries, fold};

/// The most populous candidate wins when it has this many times the people
/// of the next one.
pub const DOMINANCE: u64 = 5;

/// Where city names may be looked up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lookup {
    /// The bundled list only (`--offline`).
    Offline,
    /// The bundled list, then Open-Meteo when nothing matches (default).
    Auto,
    /// Open-Meteo first (`--online`).
    Online,
}

/// A resolved place.
#[derive(Debug, Clone)]
pub struct Place {
    /// The text as given, for example "Tokyo".
    pub input: String,
    /// The IANA time zone.
    pub tz: String,
    /// The city, unless the input was a zone.
    pub city: Option<CityMatch>,
}

/// Resolve one place.
///
/// # Errors
/// Exit 4 (`place_not_found`, `ambiguous_place`) with candidates and a hint;
/// exit 5 when `--online` is set and Open-Meteo cannot be reached.
pub fn resolve(input: &str, lookup: Lookup, host: &NativeHost) -> Result<Place, CliError> {
    let text = input.trim();
    if text.contains('/') || is_time_zone(text) {
        if is_time_zone(text) {
            return Ok(Place {
                input: text.to_owned(),
                tz: text.to_owned(),
                city: None,
            });
        }
        return Err(not_found(text, "not a known IANA time zone").hint(
            "use a zone such as Europe/Paris or a city name; list zones with: meet cities <city>",
        ));
    }
    let (name, area) = match text.rsplit_once(',') {
        Some((n, a)) if !a.trim().is_empty() => (n.trim(), Some(a.trim())),
        _ => (text.trim_end_matches(','), None),
    };
    if fold(name).chars().count() < 2 {
        return Err(not_found(text, "a city name needs 2 characters or more"));
    }
    let found = match lookup {
        Lookup::Online => online::candidates(host, name, area)?,
        Lookup::Auto | Lookup::Offline => {
            let offline = offline_candidates(name, area);
            if offline.is_empty() && lookup == Lookup::Auto {
                online::candidates(host, name, area).map_err(|e| {
                    not_found(text, "not in the bundled city list").hint(format!(
                        "the online lookup failed too ({}); check the spelling, add a country \
                         (\"{name}, FR\"), or give an IANA zone",
                        e.message
                    ))
                })?
            } else if offline.is_empty() {
                return Err(not_found(text, "not in the bundled city list").hint(
                    "check the spelling, drop --offline to look it up online, or give an IANA zone",
                ));
            } else {
                offline
            }
        }
    };
    let city = pick(text, found)?;
    Ok(Place {
        input: text.to_owned(),
        tz: city.city.tz.clone(),
        city: Some(city),
    })
}

/// Bundled cities for `name`, best match tier only, inside `area`, most
/// populous first (ties: lower GeoNames id).
#[must_use]
pub fn offline_candidates(name: &str, area: Option<&str>) -> Vec<CityMatch> {
    let folded = fold(name);
    let mut hits: Vec<(MatchKind, &Entry)> = entries()
        .iter()
        .filter(|e| area.is_none_or(|a| e.in_area(a)))
        .filter_map(|e| e.matches(&folded).map(|k| (k, e)))
        .collect();
    let Some(best) = hits.iter().map(|(k, _)| *k).min() else {
        return Vec::new();
    };
    hits.retain(|(k, _)| *k == best);
    hits.sort_by(|(_, a), (_, b)| b.population.cmp(&a.population).then(a.id.cmp(&b.id)));
    dedupe(hits.into_iter().map(|(_, e)| to_match(e)).collect())
}

/// Bundled cities with a name or alias that starts with `name`, inside
/// `area`, most populous first (for `meet cities`).
#[must_use]
pub fn prefix_candidates(name: &str, area: Option<&str>) -> Vec<CityMatch> {
    let folded = fold(name);
    let mut hits: Vec<&Entry> = entries()
        .iter()
        .filter(|e| e.matches(&folded).is_some())
        .filter(|e| area.is_none_or(|a| e.in_area(a)))
        .collect();
    hits.sort_by(|a, b| b.population.cmp(&a.population).then(a.id.cmp(&b.id)));
    dedupe(hits.into_iter().map(to_match).collect())
}

/// One match per place (same 2-decimal coordinates), like search_cities.
fn dedupe(matches: Vec<CityMatch>) -> Vec<CityMatch> {
    let mut seen = std::collections::HashSet::new();
    matches
        .into_iter()
        .filter(|m| seen.insert(m.city.key()))
        .collect()
}

/// A bundled city in the search_cities result shape.
fn to_match(e: &Entry) -> CityMatch {
    CityMatch {
        city: City {
            id: format!("geo-{}", e.id),
            city: e.name.clone(),
            country: e.country.clone(),
            tz: e.tz.clone(),
            lat: e.lat,
            lng: e.lng,
        },
        region: (!e.region.is_empty()).then(|| e.region.clone()),
        country_code: Some(e.country_code.clone()),
        population: Some(e.population),
    }
}

/// The candidate a name means, or an ambiguity error listing them.
fn pick(input: &str, candidates: Vec<CityMatch>) -> Result<CityMatch, CliError> {
    let pop = |m: &CityMatch| m.population.unwrap_or(0);
    match candidates.as_slice() {
        [] => Err(not_found(input, "no city has this name")
            .hint("check the spelling, search with: meet cities <name>, or give an IANA zone")),
        [one] => Ok(one.clone()),
        [first, second, ..] if pop(first) >= pop(second).saturating_mul(DOMINANCE) => {
            Ok(first.clone())
        }
        [first, ..] => {
            let shown = if candidates.len() > SHOWN {
                format!(" ({SHOWN} shown)")
            } else {
                String::new()
            };
            let mut err = CliError::new(
                EXIT_PLACE,
                "ambiguous_place",
                format!("\"{input}\" matches {} cities{shown}", candidates.len()),
            )
            .hint(format!(
                "add the country or region after a comma, for example \"{}, {}\", or give \
                 the IANA zone",
                first.city.city,
                qualifier(&candidates)
            ));
            err.candidates = candidates.iter().take(SHOWN).map(describe).collect();
            Err(err)
        }
    }
}

/// Most candidates an ambiguity error lists.
const SHOWN: usize = 8;

/// What tells the first candidate apart: its region when the next one is
/// in the same country, else its country code.
fn qualifier(candidates: &[CityMatch]) -> String {
    let first = &candidates[0];
    let same_country = candidates
        .get(1)
        .is_some_and(|c| c.country_code == first.country_code);
    match (&first.region, same_country) {
        (Some(region), true) => region.clone(),
        _ => first
            .country_code
            .clone()
            .unwrap_or_else(|| first.city.country.clone()),
    }
}

/// "Paris, Texas, United States (America/Chicago, 24 782 people)".
#[must_use]
pub fn describe(m: &CityMatch) -> String {
    let region = m.region.as_deref().filter(|r| *r != m.city.city);
    let place = match region {
        Some(r) => format!("{}, {r}, {}", m.city.city, m.city.country),
        None => format!("{}, {}", m.city.city, m.city.country),
    };
    match m.population {
        Some(p) => format!("{place} ({}, {p} people)", m.city.tz),
        None => format!("{place} ({})", m.city.tz),
    }
}

fn not_found(input: &str, why: &str) -> CliError {
    CliError::new(EXIT_PLACE, "place_not_found", format!("\"{input}\": {why}"))
}

/// Split comma-separated place lists ("Tokyo,Paris,New York") into places,
/// keeping a qualifier with its city ("Paris, FR", "Portland, OR").
#[must_use]
pub fn split_list(values: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for value in values {
        let mut current: Option<String> = None;
        for part in value.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            match current.take() {
                Some(prev) if !prev.contains(',') && is_area_of(&prev, part) => {
                    current = Some(format!("{prev}, {part}"));
                }
                Some(prev) => {
                    out.push(prev);
                    current = Some(part.to_owned());
                }
                None => current = Some(part.to_owned()),
            }
        }
        out.extend(current);
    }
    out
}

/// True when `part` is a country or region of some city named `name`.
fn is_area_of(name: &str, part: &str) -> bool {
    if is_time_zone(name) || is_time_zone(part) {
        return false;
    }
    let folded = fold(name);
    entries()
        .iter()
        .any(|e| e.matches(&folded).is_some() && e.in_area(part))
}

#[cfg(test)]
mod tests;
