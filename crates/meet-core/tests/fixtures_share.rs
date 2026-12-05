//! Share links and short-link ids against fixtures/share-links.json.
//! Old links in production KV depend on these being byte-identical.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use meet_core::{
    City, SharedCities, city_key, encode_share_value, is_valid_share_value, parse_share_query,
    short_link_hash, short_link_ids,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct File {
    encode: Vec<EncodeCase>,
    parse: Vec<ParseCase>,
    city_key: Vec<KeyCase>,
    short_link: Vec<ShortCase>,
}

#[derive(Deserialize)]
struct EncodeCase {
    name: String,
    cities: Vec<City>,
    value: String,
}

#[derive(Deserialize)]
struct ParseCase {
    name: String,
    search: String,
    result: Option<SharedCities>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct KeyCase {
    lat: f64,
    lng: f64,
    key: String,
}

#[derive(Deserialize)]
struct ShortCase {
    value: String,
    valid: bool,
    id: String,
    id_after_one_collision: String,
    full_id: String,
}

fn file() -> File {
    common::fixture("share-links.json")
}

#[test]
fn encode_is_byte_identical() {
    for c in file().encode {
        assert_eq!(encode_share_value(&c.cities), c.value, "{}", c.name);
    }
}

/// Parsing gives the same cities as TS, except on purpose:
/// - TS throws (and the app fails to start) on bad percent-encoding;
///   meet-core skips that city;
/// - TS keeps a city with an unknown time zone (the app then fails in `Intl`);
///   meet-core skips that city.
#[test]
fn parse_matches_ts_except_documented_cases() {
    for c in file().parse {
        let got = parse_share_query(&c.search);
        match (c.name.as_str(), &c.error) {
            ("malformed-percent" | "truncated-utf8", Some(err)) => {
                assert_eq!(err, "URIError");
                let got = got.unwrap();
                assert_eq!(
                    (got.source.city.as_str(), got.targets.len()),
                    ("C", 0),
                    "{}",
                    c.name
                );
            }
            ("unknown-tz", None) => {
                let ts = c.result.as_ref().unwrap();
                assert_eq!(ts.source.tz, "Mars/Olympus");
                let got = got.unwrap();
                assert_eq!(&got.source, &ts.targets[0], "{}", c.name);
                assert!(got.targets.is_empty());
            }
            (name, None) => assert_eq!(got, c.result, "{name}"),
            (name, Some(err)) => panic!("{name}: unexpected TS error {err}"),
        }
    }
}

#[test]
fn city_key_is_byte_identical() {
    for c in file().city_key {
        assert_eq!(city_key(c.lat, c.lng), c.key, "{} {}", c.lat, c.lng);
    }
}

#[test]
fn short_link_ids_are_byte_identical() {
    for c in file().short_link {
        let ids = short_link_ids(&c.value);
        assert_eq!(ids[0], c.id, "{:.40}", c.value);
        assert_eq!(ids[1], c.id_after_one_collision, "{:.40}", c.value);
        assert_eq!(short_link_hash(&c.value), c.full_id, "{:.40}", c.value);
    }
}

/// Same as the JS check, except that `! * ' ( )` are allowed: the encoder
/// writes them (for example in "Côte d'Ivoire"), and the JS check refused them.
#[test]
fn share_value_validation_matches_js_except_the_encoder_alphabet() {
    let widened = |v: &str| v.bytes().any(|b| b"!*'()".contains(&b));
    for c in file().short_link {
        let want = c.valid || (widened(&c.value) && c.value.len() <= 4096);
        assert_eq!(is_valid_share_value(&c.value), want, "{:.40}", c.value);
    }
}
