//! The converter panel's "best overlap" suggestion.

use meet_core::Error;
use serde::Serialize;
use wasm_bindgen::prelude::*;

use crate::time::{parse_date, to_ms};
use crate::types::to_js;

/// The best one-hour slot of the source city's day. TS type `BestOverlap`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Overlap {
    /// Start of the slot, epoch milliseconds. The UI formats the label from it.
    pub start_ms: f64,
    /// Elapsed hours from the source city's local midnight to the start.
    pub hour: u32,
    /// Cities (source included) whose whole slot is inside 09:00-17:00 local time.
    pub count: u32,
}

/// The hour of the source city's `date` (`"YYYY-MM-DD"`) when the most
/// cities are inside 09:00-17:00 local time. Ties go to the earliest hour.
///
/// # Errors
/// Throws for an unknown zone or a malformed date.
#[wasm_bindgen(js_name = bestOverlap, unchecked_return_type = "BestOverlap")]
pub fn best_overlap(
    source_tz: &str,
    date: &str,
    target_tzs: Vec<String>,
) -> Result<JsValue, JsError> {
    to_js(&best_overlap_on(source_tz, date, &target_tzs)?)
}

pub(crate) fn best_overlap_on(
    source_tz: &str,
    date: &str,
    target_tzs: &[String],
) -> Result<Overlap, Error> {
    let best = meet_core::best_overlap(source_tz, parse_date(date)?, target_tzs)?;
    Ok(Overlap {
        start_ms: to_ms(best.start),
        hour: best.hour,
        count: best.count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_cities() {
        let tzs = ["Africa/Kigali".to_owned(), "Europe/Paris".to_owned()];
        let best = best_overlap_on("Asia/Tokyo", "2026-01-15", &tzs).unwrap();
        // 16:00 JST: Kigali 09:00 is in, Paris 08:00 is not.
        assert_eq!((best.hour, best.count), (16, 2));
        assert_eq!(best.start_ms, 1_768_460_400_000.0); // 2026-01-15T07:00:00Z
    }

    #[test]
    fn dst_day_counts_real_hours() {
        // Paris springs forward on 2026-03-29: the README's example.
        let tzs = ["Africa/Kigali".to_owned(), "Europe/Paris".to_owned()];
        let best = best_overlap_on("Asia/Tokyo", "2026-03-29", &tzs).unwrap();
        assert_eq!(best.count, 3);
    }

    #[test]
    fn serializes_with_the_ts_field_names() {
        let json = serde_json::to_string(&Overlap {
            start_ms: 1.0,
            hour: 2,
            count: 3,
        })
        .unwrap();
        assert_eq!(json, r#"{"startMs":1.0,"hour":2,"count":3}"#);
        assert!(crate::types::TS_TYPES.contains("startMs: number;"));
    }
}
