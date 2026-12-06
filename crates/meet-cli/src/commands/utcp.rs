//! `meet utcp-manual`: the registry as a UTCP manual whose tools run this
//! binary through UTCP `cli` call templates.
//!
//! UTCP's `cli` protocol (python-utcp `utcp-cli` 1.1, typescript `@utcp/cli`)
//! substitutes `UTCP_ARG_<name>_UTCP_END` with the argument as text: an
//! object or array argument would arrive as Python or JavaScript text, not
//! JSON. So each tool takes one string argument, `input`: the tool input as
//! JSON text, described by `contentMediaType` / `contentSchema` (JSON Schema
//! 2020-12). The command prints the tool output as JSON, which UTCP parses.
//! The client also expands `$NAME` in commands, so commands contain no `$`.

use meet_tools::registry::nest_schema;
use meet_tools::{TOOLS, ToolDef};
use serde_json::{Value, json};

/// UTCP version the manual follows.
pub const UTCP_VERSION: &str = "1.0.1";

/// The manual for the binary at `bin`.
#[must_use]
pub fn utcp_manual(bin: &str) -> Value {
    json!({
        "utcp_version": UTCP_VERSION,
        "manual_version": env!("CARGO_PKG_VERSION"),
        "tools": TOOLS.iter().map(|t| tool(t, bin)).collect::<Vec<_>>(),
    })
}

fn tool(t: &ToolDef, bin: &str) -> Value {
    let inputs = nest_schema(&t.input_schema(), |schema| {
        json!({
            "type": "object",
            "properties": {
                "input": {
                    "type": "string",
                    "description": format!(
                        "The {} input as JSON text, for example: {}",
                        t.name,
                        t.example_input()
                    ),
                    "contentMediaType": "application/json",
                    "contentSchema": schema,
                }
            },
            "required": ["input"],
        })
    });
    let mut outputs = t.output_schema().as_value().clone();
    if let Some(o) = outputs.as_object_mut() {
        o.remove("$schema");
    }
    let runs = if t.effects.read_only {
        "Runs on this machine with the meet CLI."
    } else {
        "The meet CLI sends it to the meeting.mobayilo.com API (network)."
    };
    json!({
        "name": t.name,
        "description": format!("{} {runs}", t.description),
        "inputs": inputs,
        "outputs": outputs,
        "tags": t.tags,
        "tool_call_template": {
            "call_template_type": "cli",
            "name": "meet_cli",
            "commands": [{
                "command": format!(
                    "{} call {} --json --input UTCP_ARG_input_UTCP_END",
                    shell_word(bin),
                    t.name
                ),
            }],
        },
    })
}

/// `bin` as one shell word (bash and PowerShell): quoted when it has spaces.
fn shell_word(bin: &str) -> String {
    if bin
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "/._-:\\".contains(c))
    {
        bin.to_owned()
    } else {
        format!("\"{}\"", bin.replace(['"', '$', '`'], ""))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_cli_tool_per_registry_tool() {
        let m = utcp_manual("meet");
        let tools = m["tools"].as_array().cloned().unwrap_or_default();
        let names: Vec<&str> = TOOLS.iter().map(|t| t.name).collect();
        let listed: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
        assert_eq!(listed, names);
        for (t, def) in tools.iter().zip(TOOLS.iter()) {
            let cmd = t["tool_call_template"]["commands"][0]["command"]
                .as_str()
                .unwrap();
            assert_eq!(
                cmd,
                format!(
                    "meet call {} --json --input UTCP_ARG_input_UTCP_END",
                    def.name
                )
            );
            assert!(!cmd.contains('$'));
            // contentSchema is the registry's input schema, $defs at the root.
            let content = &t["inputs"]["properties"]["input"]["contentSchema"];
            let mut want = def.input_schema().as_value().clone();
            let defs = want.as_object_mut().and_then(|o| {
                o.remove("$schema");
                o.remove("$defs")
            });
            assert_eq!(content, &want, "{}", def.name);
            assert_eq!(t["inputs"].get("$defs"), defs.as_ref(), "{}", def.name);
        }
        assert_eq!(shell_word("/opt/my tools/meet"), "\"/opt/my tools/meet\"");
        assert_eq!(shell_word("C:\\bin\\meet.exe"), "C:\\bin\\meet.exe");
    }
}
