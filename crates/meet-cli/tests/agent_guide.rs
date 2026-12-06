//! `agent-guide.json` is what /llms.txt, the A2A card and the /agents page
//! tell agents about `meet`. Every command in it must work exactly as written,
//! and the install commands must match the release (dist-workspace.toml).

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use serde_json::Value;

const GUIDE: &str = include_str!("../agent-guide.json");
const DIST: &str = include_str!("../../../dist-workspace.toml");

fn guide() -> Value {
    serde_json::from_str(GUIDE).unwrap()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect()
}

/// The `call` template filled in for every tool that runs locally.
fn call_examples(template: &str) -> Vec<String> {
    meet_tools::TOOLS
        .iter()
        .filter(|t| t.effects.read_only)
        .map(|t| {
            template
                .replace("{input}", &t.example_input().to_string())
                .replace("{tool}", t.name)
        })
        .collect()
}

#[test]
fn install_commands_match_the_release() {
    let g = guide();
    let commands: Vec<String> = g["install"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["command"].as_str().unwrap().to_owned())
        .collect();
    // dist names the installers after the package and the formula after `formula`.
    for installer in ["shell", "powershell", "homebrew"] {
        assert!(DIST.contains(&format!("\"{installer}\"")), "{installer}");
    }
    assert!(
        DIST.contains("tap = \"adusingi/homebrew-tap\"") && DIST.contains("formula = \"meet\"")
    );
    assert_eq!(commands[0], "brew install adusingi/tap/meet");
    let latest = g["releases"].as_str().unwrap();
    assert!(commands[1].contains(&format!("{latest}/download/meet-cli-installer.sh | sh")));
    assert!(commands[2].contains(&format!("{latest}/download/meet-cli-installer.ps1 | iex")));
    assert!(g["call"].as_str().unwrap().contains("{input}"));
}

/// Run each command with `sh`, with this build's `meet` first on `PATH` and
/// the API on a closed port (no command here may need the network).
#[cfg(unix)]
#[test]
fn every_command_runs_as_written() {
    let g = guide();
    let mut commands = strings(&g["examples"]);
    commands.extend(strings(&g["discover"]));
    commands.extend(call_examples(g["call"].as_str().unwrap()));
    let bin = assert_cmd::cargo::cargo_bin("meet");
    let dir = bin.parent().unwrap();
    let path = format!(
        "{}:{}",
        dir.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    for command in &commands {
        assert!(
            command.starts_with("meet ") || command.contains("| meet "),
            "{command}"
        );
        let out = std::process::Command::new("sh")
            .args(["-c", command])
            .env("PATH", &path)
            .env("MEET_API_URL", "http://127.0.0.1:9")
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{command}: {stderr}");
        assert!(!out.stdout.is_empty(), "{command}");
        if command.contains("--json") {
            let _: Value = serde_json::from_slice(&out.stdout)
                .unwrap_or_else(|e| panic!("{command}: not JSON: {e}"));
        }
    }
}
