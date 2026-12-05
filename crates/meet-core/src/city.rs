//! A city: a display name plus the IANA zone and coordinates the app needs.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::jsnum::to_fixed_2;
use crate::tz::is_time_zone;

/// A city, with the same JSON shape as the TS `City` type.
///
/// Deserializing a `City` from JSON is the equivalent of the TS `isCity`
/// check: every field must be present with the right type (unknown fields are
/// ignored). Use [`City::is_usable`] for the stricter check the app needs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct City {
    /// Stable display id, for example "paris", or "geo-48.86,2.35" for a searched city.
    pub id: String,
    /// City name as shown, for example "New York".
    pub city: String,
    /// Country name as shown, for example "USA".
    pub country: String,
    /// IANA time zone name, for example "America/New_York".
    pub tz: String,
    /// Latitude in decimal degrees, -90 (south) to 90 (north).
    pub lat: f64,
    /// Longitude in decimal degrees, -180 (west) to 180 (east).
    pub lng: f64,
}

impl City {
    /// True when the city can be shown and converted: a non-empty name, a
    /// time zone known to the bundled tz database, and finite coordinates.
    #[must_use]
    pub fn is_usable(&self) -> bool {
        !self.city.is_empty()
            && self.lat.is_finite()
            && self.lng.is_finite()
            && is_time_zone(&self.tz)
    }

    /// This city's identity key, see [`city_key`].
    #[must_use]
    pub fn key(&self) -> String {
        city_key(self.lat, self.lng)
    }
}

/// Identity of a place by its coordinates rounded to 2 decimals (about 1 km),
/// so the same place from the bundled list and from a search dedupe to one.
///
/// Byte-identical to the TS `cityKey` (`lat.toFixed(2)},${lng.toFixed(2)}`),
/// including JavaScript's rounding of exact ties away from zero.
#[must_use]
pub fn city_key(lat: f64, lng: f64) -> String {
    format!("{},{}", to_fixed_2(lat), to_fixed_2(lng))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paris() -> City {
        City {
            id: "paris".into(),
            city: "Paris".into(),
            country: "France".into(),
            tz: "Europe/Paris".into(),
            lat: 48.86,
            lng: 2.35,
        }
    }

    #[test]
    fn key_rounds_like_to_fixed() {
        assert_eq!(paris().key(), "48.86,2.35");
        assert_eq!(city_key(-0.0, 0.125), "0.00,0.13");
    }

    #[test]
    fn usable_needs_name_zone_and_finite_coordinates() {
        assert!(paris().is_usable());
        assert!(
            !City {
                city: String::new(),
                ..paris()
            }
            .is_usable()
        );
        assert!(
            !City {
                tz: "Mars/Olympus".into(),
                ..paris()
            }
            .is_usable()
        );
        assert!(
            !City {
                lat: f64::NAN,
                ..paris()
            }
            .is_usable()
        );
    }
}
