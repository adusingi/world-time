//! Self-contained share links: the `m` query value that carries every city.
//!
//! Wire format (byte-identical to `src/shareLink.ts`):
//!
//! ```text
//! <city>~<city>~...                     cities joined by "~", source first
//! <name>_<country>_<tz>_<lat>_<lng>     fields joined by "_"
//! ```
//!
//! Text fields are percent-encoded like `encodeURIComponent`, with `_` and `~`
//! escaped too. Coordinates are written like JavaScript's `Number#toString`.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::City;
use crate::jsnum::{from_js_string, to_js_string};
use crate::percent::{decode_component, encode_field};

/// The query parameter that carries the share value.
pub const SHARE_PARAM: &str = "m";
const CITY_SEP: char = '~';
const FIELD_SEP: char = '_';

/// The cities of a share link: the source city and the other (target) cities.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SharedCities {
    /// The source city: the first city of the link, whose local time the others are compared to.
    pub source: City,
    /// The other cities, in link order, without duplicates.
    pub targets: Vec<City>,
}

/// The `m` value for `cities` (source first). The `id` field is not encoded.
#[must_use]
pub fn encode_share_value(cities: &[City]) -> String {
    let encoded: Vec<String> = cities.iter().map(encode_city).collect();
    encoded.join(&CITY_SEP.to_string())
}

fn encode_city(c: &City) -> String {
    [
        encode_field(&c.city),
        encode_field(&c.country),
        encode_field(&c.tz),
        to_js_string(c.lat),
        to_js_string(c.lng),
    ]
    .join(&FIELD_SEP.to_string())
}

/// Parse a raw (still percent-encoded) `m` value.
///
/// Unusable city tokens are skipped; cities with the same [`City::key`] are
/// kept once. Returns `None` when no usable city is left. A token is unusable
/// when it does not have 5 fields, a coordinate is not a finite number (read
/// like JavaScript's `Number()`), a text field is not valid percent-encoding,
/// the name or zone is empty, or the zone is unknown. The last two percent
/// rules differ on purpose from the TS code, see the crate README.
#[must_use]
pub fn parse_share_value(value: &str) -> Option<SharedCities> {
    let mut cities: Vec<City> = Vec::new();
    for token in value.split(CITY_SEP) {
        let Some(city) = decode_city(token) else {
            continue;
        };
        let key = city.key();
        if cities.iter().all(|c| c.key() != key) {
            cities.push(city);
        }
    }
    let mut cities = cities.into_iter();
    let source = cities.next()?;
    Some(SharedCities {
        source,
        targets: cities.collect(),
    })
}

/// Parse the share link of a URL query string (`"?m=…&x=…"`, the `?` is
/// optional). The first `m` parameter wins; it is read raw, before any
/// percent-decoding, because `%5F` and `_` mean different things in it.
#[must_use]
pub fn parse_share_query(search: &str) -> Option<SharedCities> {
    let query = search.strip_prefix('?').unwrap_or(search);
    let value = query.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        (key == SHARE_PARAM).then_some(value)
    })?;
    if value.is_empty() {
        return None;
    }
    parse_share_value(value)
}

fn decode_city(token: &str) -> Option<City> {
    let parts: Vec<&str> = token.split(FIELD_SEP).collect();
    let [name, country, tz, lat, lng] = parts.as_slice() else {
        return None;
    };
    let (lat, lng) = (from_js_string(lat), from_js_string(lng));
    let city = City {
        // Deterministic, coordinate-derived id, as in the TS code.
        id: format!("geo-{},{}", to_js_string(lat), to_js_string(lng)),
        city: decode_component(name)?,
        country: decode_component(country)?,
        tz: decode_component(tz)?,
        lat,
        lng,
    };
    city.is_usable().then_some(city)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn city(name: &str, tz: &str, lat: f64, lng: f64) -> City {
        City {
            id: format!("t-{name}"),
            city: name.into(),
            country: "X".into(),
            tz: tz.into(),
            lat,
            lng,
        }
    }

    #[test]
    fn round_trips_through_the_wire_format() {
        let cities = [
            city("New_York~", "America/New_York", 40.71, -74.01),
            city("Tiny", "UTC", 1e-7, -0.0),
        ];
        let value = encode_share_value(&cities);
        assert_eq!(
            value,
            "New%5FYork%7E_X_America%2FNew%5FYork_40.71_-74.01~Tiny_X_UTC_1e-7_0"
        );
        let shared = parse_share_query(&format!("?m={value}")).unwrap();
        assert_eq!(shared.source.city, "New_York~");
        assert_eq!(shared.source.id, "geo-40.71,-74.01");
        assert_eq!(shared.targets[0].id, "geo-1e-7,0");
    }

    #[test]
    fn skips_malformed_tokens_instead_of_failing() {
        let shared = parse_share_value("A%ZZ_B_UTC_1_2~C_D_UTC_3_4").unwrap();
        assert_eq!(shared.source.city, "C");
        assert!(shared.targets.is_empty());
        assert_eq!(parse_share_value("A_B_Mars%2FOlympus_1_2"), None);
    }

    #[test]
    fn query_rules() {
        assert_eq!(parse_share_query("?m="), None);
        assert_eq!(parse_share_query("?m"), None);
        assert_eq!(parse_share_query("?x=1"), None);
        let first = parse_share_query("?a=1&m=A_B_UTC_1_2&m=C_D_UTC_3_4").unwrap();
        assert_eq!(first.source.city, "A");
    }
}
