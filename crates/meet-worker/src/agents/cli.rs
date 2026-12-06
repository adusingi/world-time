//! The `meet` CLI as an interface: its install commands and examples, read
//! from `crates/meet-cli/agent-guide.json`, which the /agents page reads too
//! and whose commands the CLI's tests run. `/llms.txt` and the A2A card use
//! this module; neither repeats a CLI fact.

use serde::Deserialize;

use crate::registry::ToolDef;

const GUIDE: &str = include_str!("../../../meet-cli/agent-guide.json");

/// The facts about the CLI that agents are told.
#[derive(Debug, Default, Deserialize)]
pub struct CliGuide {
    /// The CLI's README.
    pub docs: String,
    /// The latest GitHub release.
    pub releases: String,
    /// One install command per platform and channel.
    pub install: Vec<Install>,
    /// Friendly commands, as an agent would type them.
    pub examples: Vec<String>,
    /// `meet call` with stdin input; `{tool}` and `{input}` are filled in.
    call: String,
    /// Commands that describe the CLI itself.
    pub discover: Vec<String>,
}

/// One way to install the CLI.
#[derive(Debug, Default, Deserialize)]
pub struct Install {
    /// For example "macOS, Linux".
    pub platform: String,
    /// For example "Homebrew".
    pub via: String,
    /// The command to run.
    pub command: String,
}

impl CliGuide {
    /// `meet call` for `tool`, with its example input on stdin.
    #[must_use]
    pub fn call_example(&self, tool: &ToolDef) -> String {
        self.call
            .replace("{input}", &tool.example_input().to_string())
            .replace("{tool}", tool.name)
    }
}

/// The guide. A test checks that the file parses, so the default (empty)
/// guide is never served.
#[must_use]
pub fn cli_guide() -> CliGuide {
    serde_json::from_str(GUIDE).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guide_parses() {
        let guide: CliGuide = serde_json::from_str(GUIDE).unwrap();
        assert_eq!(guide.install.len(), 3);
        assert!(guide.examples.len() >= 3);
        assert!(guide.discover.contains(&"meet utcp-manual".to_owned()));
        let tool = crate::registry::tool("convert_time").unwrap();
        let call = guide.call_example(tool);
        assert!(call.starts_with("echo '{\"from_tz\":"), "{call}");
        assert!(
            call.ends_with("| meet call convert_time --input - --json"),
            "{call}"
        );
    }
}
