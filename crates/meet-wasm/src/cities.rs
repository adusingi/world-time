//! City validation and the share-link `m` format.

use meet_core::City;
use wasm_bindgen::prelude::*;

use crate::types::to_js;

/// True when `value` is a `City` object the app can show and convert: every
/// field present with the right type, a non-empty name, finite coordinates
/// and a time zone known to the bundled tz database.
#[wasm_bindgen(js_name = isUsableCity)]
#[must_use]
pub fn is_usable_city(#[wasm_bindgen(unchecked_param_type = "unknown")] value: JsValue) -> bool {
    serde_wasm_bindgen::from_value::<City>(value).is_ok_and(|c| c.is_usable())
}

/// The share link's `m` value for `cities` (source first).
///
/// # Errors
/// Throws when an element is not a `City` object.
#[wasm_bindgen(js_name = encodeShareValue)]
pub fn encode_share_value(
    #[wasm_bindgen(unchecked_param_type = "City[]")] cities: JsValue,
) -> Result<String, JsError> {
    let cities: Vec<City> =
        serde_wasm_bindgen::from_value(cities).map_err(|e| JsError::new(&e.to_string()))?;
    Ok(meet_core::encode_share_value(&cities))
}

/// The cities of the share link in a URL query string (`location.search`),
/// or `undefined` when there is no usable one. Malformed or unknown-zone
/// cities are skipped; duplicates are kept once.
///
/// # Errors
/// Throws only if the result cannot be converted to a JS object.
#[wasm_bindgen(js_name = parseShareQuery, unchecked_return_type = "SharedCities | undefined")]
pub fn parse_share_query(search: &str) -> Result<JsValue, JsError> {
    match meet_core::parse_share_query(search) {
        Some(shared) => to_js(&shared),
        None => Ok(JsValue::UNDEFINED),
    }
}

#[cfg(test)]
mod tests {
    use crate::types::TS_TYPES;

    #[test]
    fn ts_city_type_has_the_rust_fields() {
        let city = meet_core::City {
            id: "x".into(),
            city: "X".into(),
            country: "Y".into(),
            tz: "UTC".into(),
            lat: 1.0,
            lng: 2.0,
        };
        let json = serde_json::to_value(&city).unwrap();
        let fields: Vec<&String> = json.as_object().unwrap().keys().collect();
        for field in fields {
            assert!(TS_TYPES.contains(&format!("  {field}: ")), "{field}");
        }
        let shared = meet_core::parse_share_query("?m=A_B_UTC_1_2~C_D_UTC_3_4").unwrap();
        let json = serde_json::to_value(&shared).unwrap();
        for field in json.as_object().unwrap().keys() {
            assert!(TS_TYPES.contains(&format!("  {field}: ")), "{field}");
        }
    }
}
