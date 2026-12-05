//! The TypeScript types of the objects that cross the boundary, and the one
//! serializer that writes them.
//!
//! wasm-bindgen copies [`TS_TYPES`] into the generated `meet_wasm.d.ts`, and
//! the `unchecked_*_type` attributes of the exported functions name these
//! types. Keep them in step with the Rust structs: the tests check the field
//! names.

use serde::Serialize;
use wasm_bindgen::prelude::*;

/// The TypeScript declarations added to `meet_wasm.d.ts`.
pub const TS_TYPES: &str = r#"
/** A city: display name, IANA zone and coordinates (meet-core `City`). */
export interface City {
  /** Stable display id, for example "paris" or "geo-48.86,2.35". */
  id: string;
  city: string;
  country: string;
  /** IANA time zone, for example "Europe/Paris". */
  tz: string;
  lat: number;
  lng: number;
}

/** The cities of a share link: the source first, then the other cities. */
export interface SharedCities {
  source: City;
  targets: City[];
}

/** The best one-hour slot of the source city's day. */
export interface BestOverlap {
  /** Start of the slot, epoch milliseconds. Format the label from it. */
  startMs: number;
  /** Elapsed hours from the source city's local midnight to the start. */
  hour: number;
  /** Cities (source included) whose whole slot is inside 09:00-17:00. */
  count: number;
}
"#;

#[wasm_bindgen(typescript_custom_section)]
const TS_SECTION: &str = TS_TYPES;

/// Write `value` as a plain JS object (not a `Map`), the shape `JSON.parse`
/// would give.
pub(crate) fn to_js<T: Serialize>(value: &T) -> Result<JsValue, JsError> {
    let serializer = serde_wasm_bindgen::Serializer::json_compatible();
    value
        .serialize(&serializer)
        .map_err(|e| JsError::new(&e.to_string()))
}
