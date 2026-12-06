//! The time commands (now, convert, find) run as a process: output, exit
//! codes, stdin, parity with the registry. No network (see `support::meet`).

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use serde_json::{Value, json};

mod support;
use support::{json, meet};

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
