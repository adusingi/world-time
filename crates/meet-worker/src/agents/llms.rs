//! `/llms.txt`: a plain-text guide for agents (llmstxt.org layout),
//! generated from the tool registry so a new tool appears by itself.

use std::fmt::Write;

use super::cli::{CliGuide, cli_guide};
use super::{AGENT_CARD_PATH, INSTRUCTIONS, LLMS_PATH, MCP_PATH, SERVICE_NAME, UTCP_PATH};
use crate::api::OPENAPI_PATH;
use crate::mcp::PROTOCOL_VERSIONS;
use crate::registry::{RestInput, TOOLS, ToolDef};

/// The guide, with URLs on `origin`.
#[must_use]
pub fn llms_txt(origin: &str) -> String {
    let mut out = String::new();
    // Writing to a String cannot fail.
    let _ = write_guide(&mut out, origin);
    out
}

fn write_guide(out: &mut String, origin: &str) -> std::fmt::Result {
    let cli = cli_guide();
    writeln!(out, "# {SERVICE_NAME}\n")?;
    writeln!(
        out,
        "> Find the best meeting times for people in different time zones, convert times, \
         look up a city's time zone and share a planner link. Free, no API key, CORS open.\n"
    )?;
    writeln!(out, "{INSTRUCTIONS}\n")?;
    writeln!(out, "## Interfaces\n")?;
    writeln!(
        out,
        "- [MCP server]({origin}{MCP_PATH}): Streamable HTTP, stateless, JSON responses. \
         Protocol versions {}. Add it with `claude mcp add --transport http meeting-mobayilo {origin}{MCP_PATH}`.",
        PROTOCOL_VERSIONS.join(", ")
    )?;
    writeln!(
        out,
        "- [UTCP manual]({origin}{UTCP_PATH}): HTTP call templates for every tool; \
         POST tools take their input in the `body` argument."
    )?;
    writeln!(
        out,
        "- [OpenAPI 3.1]({origin}{OPENAPI_PATH}): the REST API. Answers are \
         {{\"success\": true, \"data\": …}} or {{\"success\": false, \"error\": {{\"code\", \"message\"}}}}."
    )?;
    writeln!(
        out,
        "- [A2A agent card]({origin}{AGENT_CARD_PATH}): skills = the tools below."
    )?;
    writeln!(
        out,
        "- [meet CLI]({}): the same tools as a local, offline command-line program. \
         See \"Local CLI (meet)\" below.",
        cli.releases
    )?;
    writeln!(out, "- [This guide]({origin}{LLMS_PATH})\n")?;
    write_cli(out, &cli)?;
    writeln!(out, "## Tools\n")?;
    for tool in &TOOLS {
        write_tool(out, tool, origin)?;
    }
    writeln!(out, "## Errors and limits\n")?;
    writeln!(
        out,
        "- Error codes: invalid_json, invalid_request, unknown_time_zone, out_of_range, \
         request_too_large, not_found, method_not_allowed, payload_too_large, rate_limited, \
         upstream_error, internal_error. The message says what to change.\n\
         - request_too_large: one find_meeting_times call may cost {} work units, \
         about candidates × participants (31 days at 5-minute steps for 10 people, or 7 days at \
         15-minute steps for 100). Shorten the window, raise step_minutes, lower max_results or \
         split the participants; the message gives numbers that fit.\n\
         - About 60 calls per minute per client (HTTP 429, code rate_limited; MCP counts every POST).\n\
         - Request bodies up to {} KiB.",
        meet_core::MAX_SEARCH_WORK,
        crate::http::MAX_BODY_BYTES / 1024
    )
}

fn write_cli(out: &mut String, cli: &CliGuide) -> std::fmt::Result {
    writeln!(out, "## Local CLI (meet)\n")?;
    writeln!(
        out,
        "`meet` runs the same tools on your machine, for coding agents, scripts and people. \
         The time-zone maths and the meeting search run offline, so busy times never leave \
         the machine, and there is no rate limit. Only `meet share`, `--online` and a city \
         missing from the bundled list use the network (`--offline` forbids it). Places are \
         city names or IANA zones. `--json` prints the same JSON as the API's `data`; errors \
         go to stderr with a code, a hint and exit codes 2-5. Install:\n"
    )?;
    writeln!(out, "```sh")?;
    for i in &cli.install {
        writeln!(out, "# {} ({})\n{}", i.platform, i.via, i.command)?;
    }
    writeln!(out, "```\n\nExamples:\n\n```sh")?;
    for example in &cli.examples {
        writeln!(out, "{example}")?;
    }
    if let Some(tool) = crate::registry::tool("convert_time") {
        writeln!(out, "{}", cli.call_example(tool))?;
    }
    writeln!(out, "```\n")?;
    let [help, tools, utcp] = cli.discover.as_slice() else {
        return writeln!(out);
    };
    writeln!(
        out,
        "`{help}`: every command has `--help` with examples. `{tools}`: the tools and their \
         input schemas, for `meet call`. `{utcp}`: a UTCP manual that runs this binary. \
         [README]({}).\n",
        cli.docs
    )
}

fn write_tool(out: &mut String, tool: &ToolDef, origin: &str) -> std::fmt::Result {
    writeln!(out, "### {}\n", tool.name)?;
    writeln!(out, "{}\n", tool.description)?;
    let url = format!("{origin}{}", tool.rest.path);
    let example = tool.example_input();
    let curl = match tool.rest.input {
        RestInput::JsonBody => {
            format!("curl -s -X POST {url} -H 'content-type: application/json' -d '{example}'")
        }
        RestInput::Query { params, .. } => {
            let query: String = url::form_urlencoded::Serializer::new(String::new())
                .extend_pairs(params.iter().map(|p| (p.name, p.example)))
                .finish();
            format!("curl -s '{url}?{query}'")
        }
    };
    writeln!(
        out,
        "REST: `{} {}`\n",
        tool.rest.method.as_str(),
        tool.rest.path
    )?;
    writeln!(out, "```sh\n{curl}\n```\n")?;
    writeln!(
        out,
        "MCP `tools/call` arguments:\n\n```json\n{{\"name\": \"{}\", \"arguments\": {example}}}\n```\n",
        tool.name
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_every_tool_with_examples() {
        let text = llms_txt("https://meeting.example");
        assert!(text.starts_with("# meeting.mobayilo.com\n\n> "));
        for tool in &TOOLS {
            assert!(
                text.contains(&format!("### {}\n", tool.name)),
                "{}",
                tool.name
            );
        }
        assert!(text.contains("curl -s 'https://meeting.example/api/v1/cities?q=Kigali&count=5'"));
        assert!(text.contains("https://meeting.example/mcp"));
        assert!(!text.contains("null"));
        assert!(text.contains("\n## Local CLI (meet)\n"));
        let cli = cli_guide();
        for line in cli.install.iter().map(|i| &i.command).chain(&cli.examples) {
            assert!(text.contains(line.as_str()), "{line}");
        }
        assert!(text.contains("| meet call convert_time --input - --json\n"));
    }
}
