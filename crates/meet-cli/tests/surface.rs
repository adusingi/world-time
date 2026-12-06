//! Places, cities, `call`, `tools`, `utcp-manual`, `share` and plain output,
//! run as a process. No network (see `support::meet`).

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use serde_json::Value;

mod support;
use support::{json, meet};

#[test]
fn places_fail_with_candidates_and_exit_4() {
    let (code, _, err) = json(&["now", "Springfield"], None);
    assert_eq!(
        (code, err["error"]["code"].as_str()),
        (4, Some("ambiguous_place"))
    );
    assert!(err["error"]["candidates"].as_array().unwrap().len() >= 5);
    let (code, out, _) = json(&["now", "Springfield, Illinois"], None);
    assert_eq!(
        (code, out["times"][0]["tz"].as_str()),
        (0, Some("America/Chicago"))
    );
    let (code, _, err) = json(&["now", "Qqzzxq", "--offline"], None);
    assert_eq!(
        (code, err["error"]["code"].as_str()),
        (4, Some("place_not_found"))
    );
}

#[test]
fn cities_are_offline_and_shaped_like_the_api() {
    let (code, out, _) = json(
        &[
            "cities",
            "Springfield",
            "--country",
            "US",
            "--count",
            "3",
            "--offline",
        ],
        None,
    );
    assert_eq!(code, 0);
    let cities = out["cities"].as_array().unwrap();
    assert_eq!(cities.len(), 3);
    assert!(
        cities
            .iter()
            .all(|c| c["country_code"] == "US" && c["id"].as_str().unwrap().starts_with("geo-"))
    );
    let pops: Vec<u64> = cities
        .iter()
        .map(|c| c["population"].as_u64().unwrap())
        .collect();
    assert!(pops.windows(2).all(|w| w[0] >= w[1]), "most populous first");
    let input = r#"{"query": "Kigali", "count": 1}"#;
    let (code, called, _) = json(&["call", "search_cities", "--input", input], None);
    assert_eq!(
        (code, called["cities"][0]["tz"].as_str()),
        (0, Some("Africa/Kigali"))
    );
}

#[test]
fn call_validates_its_input() {
    let (code, _, err) = json(&["call", "get_current_time", "--input", "{nope"], None);
    assert_eq!(
        (code, err["error"]["code"].as_str()),
        (3, Some("invalid_json"))
    );
    let (code, _, err) = json(
        &["call", "get_current_time", "--input", r#"{"tz": ["UTC"]}"#],
        None,
    );
    assert_eq!(
        (code, err["error"]["code"].as_str()),
        (3, Some("invalid_request"))
    );
    let (code, _, err) = json(&["call", "no_such_tool", "--input", "{}"], None);
    assert_eq!(code, 3);
    assert!(
        err["error"]["hint"]
            .as_str()
            .unwrap()
            .contains("find_meeting_times")
    );
    let (code, _, err) = json(
        &["call", "get_current_time", "--input", "@/no/such/file.json"],
        None,
    );
    assert_eq!(
        (code, err["error"]["code"].as_str()),
        (3, Some("invalid_request"))
    );
}

#[test]
fn tools_and_utcp_manual_list_the_registry() {
    let (code, tools, _) = json(&["tools"], None);
    assert_eq!(code, 0);
    let names: Vec<&str> = tools
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    let registry: Vec<&str> = meet_tools::TOOLS.iter().map(|t| t.name).collect();
    assert_eq!(names, registry);
    assert_eq!(tools[0]["input_schema"]["type"], "object");
    let out = meet().arg("utcp-manual").output().unwrap();
    let manual: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(manual["tools"].as_array().unwrap().len(), registry.len());
    assert_eq!(
        manual["tools"][0]["tool_call_template"]["call_template_type"],
        "cli"
    );
}

#[test]
fn share_says_it_uses_the_network_and_respects_offline() {
    let (code, _, err) = json(&["share", "Tokyo", "Paris", "--offline"], None);
    assert_eq!(
        (code, err["error"]["code"].as_str()),
        (5, Some("network_error"))
    );
    // MEET_API_URL is a closed port: a clear network error, exit 5.
    let out = meet().args(["share", "Tokyo"]).output().unwrap();
    assert_eq!(out.status.code(), Some(5));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(
        stderr.contains("Calling http://127.0.0.1:9/api/v1/share-links (network)"),
        "{stderr}"
    );
    let (code, _, err) = json(&["share", "Asia/Tokyo"], None);
    assert_eq!(
        (code, err["error"]["code"].as_str()),
        (3, Some("invalid_request"))
    );
}

#[test]
fn text_output_has_no_colour_when_piped_and_usage_errors_exit_2() {
    let out = meet().args(["now", "Tokyo"]).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(
        text.starts_with("Tokyo  ") && !text.contains('\x1b'),
        "{text}"
    );
    let out = meet().args(["frobnicate"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    let (code, _, err) = json(&["now"], None);
    assert_eq!(
        (code, err["error"]["code"].as_str()),
        (2, Some("usage_error"))
    );
    let (code, about, _) = json(&["about"], None);
    assert_eq!(
        (code, about["city_data"]["licence"].as_str()),
        (0, Some("CC BY 4.0"))
    );
}
