//! The browser bridge of meeting.mobayilo.com: `meet-core` through
//! `wasm-bindgen`.
//!
//! The React UI (`src/core.ts`) calls these functions. Instants cross the
//! boundary as epoch milliseconds (a JS `Date`'s `getTime()`), local dates as
//! `"YYYY-MM-DD"` and local times as `"HH:MM"` (the values of the date and
//! time inputs). Objects cross as plain JS objects through
//! `serde-wasm-bindgen`; their TypeScript types are in [`types`].
//!
//! Every exported function is a thin wrapper of a pure function that returns
//! a `meet_core::Error`, so the logic is tested natively (`cargo test`).

#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod cities;
mod overlap;
mod time;
pub mod types;

pub use cities::{encode_share_value, is_usable_city, parse_share_query};
pub use overlap::best_overlap;
pub use time::{hour_diff, wall_to_instant};
