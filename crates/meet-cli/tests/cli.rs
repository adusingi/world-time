//! Every command, run as a process: output, exit codes, stdin, no network.
//!
//! `MEET_API_URL` points at a closed local port, so a test that reached the
//! network by mistake fails instead of calling production.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use assert_cmd::Command;
use serde_json::{Value, json};

mod support;

fn meet() -> Command {
    let mut cmd = Command::cargo_bin("meet").unwrap();
    cmd.env("MEET_API_URL", "http://127.0.0.1:9")
        .env_remove("NO_COLOR");
    cmd
}

/// Run `meet args… --json`; (exit code, stdout JSON, stderr JSON).
fn json(args: &[&str], stdin: Option<&str>) -> (i32, Value, Value) {
    let mut cmd = meet();
    cmd.args(args).arg("--json");
    if let Some(input) = stdin {
        cmd.write_stdin(input);
    }
    let out = cmd.output().unwrap();
    let parse = |b: &[u8]| serde_json::from_slice(b).unwrap_or(Value::Null);
    (
        out.status.code().unwrap_or(-1),
        parse(&out.stdout),
        parse(&out.stderr),
    )
}

const WINDOW: &[&str] = &["--from", "2026-12-07", "--to", "2026-12-08"];

#[test]
fn now_gives_get_current_time_output() {
    let (code, out, _) = json(&["now", "Tokyo", "Europe/Paris,UTC"], None);
    assert_eq!(code, 0);
    let tzs: Vec<&str> = out["times"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["tz"].as_str().unwrap())
        .collect();
    assert_eq!(tzs, ["Asia/Tokyo", "Europe/Paris", "UTC"]);
    assert_eq!(out["times"][0]["utc_offset_minutes"], 540);
    assert!(out["now"].as_str().unwrap().ends_with('Z'));
}

#[test]
fn convert_is_dst_correct() {
    let args = [
        "convert",
        "2026-03-29 02:30",
        "--from",
        "Paris",
        "--to",
        "Tokyo",
        "New York",
    ];
    let (code, out, _) = json(&args, None);
    assert_eq!(code, 0);
    assert_eq!(out["resolution"], "gap");
    assert_eq!(out["instant"], "2026-03-29T01:30:00Z");
    assert_eq!(out["to"][0]["local_time"], "2026-03-29T10:30:00+09:00");
    assert_eq!(out["to"][1]["local_time"], "2026-03-28T21:30:00-04:00");
    let (code, _, err) = json(
        &["convert", "tomorrow", "--from", "Paris", "--to", "UTC"],
        None,
    );
    assert_eq!(
        (code, &err["error"]["code"]),
        (3, &json!("invalid_request"))
    );
    assert!(err["error"]["hint"].as_str().unwrap().contains("15:00"));
}

#[test]
fn find_equals_the_registry_tool_for_the_same_input() {
    let args = [
        "find",
        "Tokyo",
        "Paris",
        "New York",
        "--duration",
        "30",
        "--max",
        "10",
    ];
    let with = |extra: &str| -> Vec<String> {
        args.iter()
            .chain(WINDOW)
            .map(|s| (*s).to_owned())
            .chain([extra.to_owned()])
            .collect()
    };
    let input = meet().args(with("--print-input")).output().unwrap();
    assert!(input.status.success());
    let input: Value = serde_json::from_slice(&input.stdout).unwrap();
    assert_eq!(
        input["window"],
        json!({ "start": "2026-12-06T15:00:00Z", "end": "2026-12-08T15:00:00Z" })
    );
    assert_eq!(
        input["participants"][2],
        json!({
            "name": "New York", "tz": "America/New_York", "work_start": "09:00", "work_end": "17:00"
        })
    );
    let cli = meet().args(with("--json")).output().unwrap();
    assert!(cli.status.success());
    // POST /api/v1/meeting-times runs exactly this registry call.
    let api = support::call("find_meeting_times", input.clone());
    assert_eq!(
        String::from_utf8(cli.stdout).unwrap().trim(),
        support::pretty(&api)
    );
    // `meet call` with the same input, through stdin, too.
    let (code, called, _) = json(
        &["call", "find_meeting_times", "--input", "-"],
        Some(&input.to_string()),
    );
    assert_eq!((code, called), (0, serde_json::from_str(&api).unwrap()));
}

#[test]
fn find_reads_busy_times_from_stdin() {
    let busy = r#"{"Paris": [{"start": "2026-12-07T08:00:00Z", "end": "2026-12-07T10:00:00Z"}]}"#;
    let mut args = vec![
        "find",
        "Paris",
        "London",
        "-d",
        "1h",
        "--busy",
        "-",
        "--print-input",
    ];
    args.extend(WINDOW);
    let (code, input, _) = json(&args, Some(busy));
    assert_eq!(code, 0);
    assert_eq!(
        input["participants"][0]["busy"][0]["end"],
        "2026-12-07T10:00:00Z"
    );
    assert!(input["participants"][1].get("busy").is_none());
    let wrong = r#"{"Berlin": []}"#;
    let (code, _, err) = json(&args, Some(wrong));
    assert_eq!(code, 3);
    assert!(err["error"]["message"].as_str().unwrap().contains("Berlin"));
}

#[test]
fn find_rejects_bad_lengths_and_windows() {
    let (code, _, err) = json(&["find", "Tokyo", "--duration", "1d"], None);
    assert_eq!(
        (code, err["error"]["code"].as_str()),
        (3, Some("invalid_request"))
    );
    let (code, _, _) = json(
        &[
            "find",
            "Tokyo",
            "-d",
            "30",
            "--from",
            "2026-12-08",
            "--to",
            "2026-12-07",
        ],
        None,
    );
    assert_eq!(code, 3);
    let (code, _, err) = json(&["find", "-d", "30"], None);
    assert_eq!(
        (code, err["error"]["code"].as_str()),
        (2, Some("usage_error"))
    );
}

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
