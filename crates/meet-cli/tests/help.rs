//! `--help` snapshots (tests/snapshots/): the help text is the interface
//! agents read, so every change to it is reviewed. Update with
//! `cargo insta review` or `INSTA_UPDATE=always cargo test -p meet-cli`.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use assert_cmd::Command;

const COMMANDS: &[&str] = &[
    "now",
    "convert",
    "find",
    "cities",
    "share",
    "call",
    "tools",
    "utcp-manual",
    "about",
];

fn help(args: &[&str]) -> String {
    let out = Command::cargo_bin("meet")
        .unwrap()
        .args(args)
        .arg("--help")
        .env("COLUMNS", "100")
        .env_remove("MEET_API_URL")
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?}");
    assert!(out.stderr.is_empty(), "{args:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn main_help() {
    let text = help(&[]);
    for code in 0..=5 {
        assert!(
            text.contains(&format!("\n  {code}  ")),
            "exit code {code} listed"
        );
    }
    insta::assert_snapshot!("main", text);
}

#[test]
fn every_command_has_help_with_examples() {
    for cmd in COMMANDS {
        let text = help(&[cmd]);
        if *cmd != "about" {
            assert!(text.contains("Examples:\n  meet "), "{cmd} has examples");
        }
        assert!(!text.contains('\x1b'), "{cmd}: no colour when piped");
        insta::assert_snapshot!(*cmd, text);
    }
}

#[test]
fn version_carries_the_attribution() {
    let out = Command::cargo_bin("meet")
        .unwrap()
        .arg("--version")
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.starts_with(&format!("meet {}", env!("CARGO_PKG_VERSION"))));
    assert!(
        text.contains("GeoNames") && text.contains("CC BY 4.0"),
        "{text}"
    );
}
