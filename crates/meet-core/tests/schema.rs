//! JSON Schema snapshots of the public request/response types, for review.
//! They become the REST (OpenAPI), MCP, UTCP and A2A tool schemas.
//!
//! Regenerate after a deliberate change: `UPDATE_SCHEMAS=1 cargo test -p meet-core --test schema`.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;

use meet_core::{
    ConvertTimeRequest, ConvertTimeResponse, FindMeetingTimesRequest, FindMeetingTimesResponse,
};
use schemars::{JsonSchema, schema_for};

fn check<T: JsonSchema>(name: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("schemas")
        .join(format!("{name}.json"));
    let got = serde_json::to_string_pretty(&schema_for!(T)).unwrap() + "\n";
    if std::env::var_os("UPDATE_SCHEMAS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &got).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        got == want,
        "{name} schema changed; review and run with UPDATE_SCHEMAS=1.\n{got}"
    );
}

#[test]
fn find_meeting_times_request_schema() {
    check::<FindMeetingTimesRequest>("find_meeting_times.request");
}

#[test]
fn find_meeting_times_response_schema() {
    check::<FindMeetingTimesResponse>("find_meeting_times.response");
}

#[test]
fn convert_time_schemas() {
    check::<ConvertTimeRequest>("convert_time.request");
    check::<ConvertTimeResponse>("convert_time.response");
}
