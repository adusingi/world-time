//! The A2A agent card (`GET /.well-known/agent-card.json`), A2A 1.0.
//!
//! Skills are the registry tools. The service speaks REST, UTCP and MCP,
//! not the A2A message protocol, so `supportedInterfaces` is empty (it may
//! only list real A2A endpoints) and the other interfaces are linked as
//! optional card extensions, the hook the A2A spec gives for this. The
//! local `meet` CLI is one more extension, with its install commands.

use serde_json::{Value, json};

use super::cli::cli_guide;
use super::{INSTRUCTIONS, SERVICE_NAME, SERVICE_VERSION, UTCP_VERSION};
use crate::api::OPENAPI_PATH;
use crate::mcp::PROTOCOL_VERSIONS;
use crate::registry::TOOLS;

/// Base of the extension URIs this card declares (stable, not per origin).
const EXTENSION_BASE: &str = "https://meeting.mobayilo.com/a2a/extensions";

/// The agent card, with links on `origin`.
#[must_use]
pub fn agent_card(origin: &str) -> Value {
    let skills: Vec<Value> = TOOLS
        .iter()
        .map(|t| {
            json!({
                "id": t.name,
                "name": t.title,
                "description": t.description,
                "tags": t.tags,
                "examples": [format!("{} {}", t.name, t.example_input())],
                "inputModes": ["application/json"],
                "outputModes": ["application/json"],
            })
        })
        .collect();
    let cli = cli_guide();
    let install: Vec<Value> = cli
        .install
        .iter()
        .map(|i| json!({ "platform": i.platform, "via": i.via, "command": i.command }))
        .collect();
    json!({
        "name": SERVICE_NAME,
        "description": INSTRUCTIONS,
        "supportedInterfaces": [],
        "provider": { "organization": "Mobayilo", "url": "https://mobayilo.com" },
        "version": SERVICE_VERSION,
        "documentationUrl": format!("{origin}{}", super::LLMS_PATH),
        "capabilities": {
            "streaming": false,
            "pushNotifications": false,
            "extensions": [
                extension("mcp", "The skills as MCP tools (Streamable HTTP, stateless).", json!({
                    "url": format!("{origin}{}", super::MCP_PATH),
                    "protocolVersions": PROTOCOL_VERSIONS,
                })),
                extension("utcp", "The skills as a UTCP manual of HTTP call templates.", json!({
                    "url": format!("{origin}{}", super::UTCP_PATH),
                    "utcpVersion": UTCP_VERSION,
                })),
                extension("openapi", "The skills as a REST API, described by OpenAPI 3.1.", json!({
                    "url": format!("{origin}{OPENAPI_PATH}"),
                })),
                extension("cli", "The skills as `meet`, a local command-line program that \
                    runs offline; `meet utcp-manual` prints a UTCP manual for it.", json!({
                    "url": cli.docs,
                    "releases": cli.releases,
                    "install": install,
                })),
            ],
        },
        "defaultInputModes": ["application/json"],
        "defaultOutputModes": ["application/json"],
        "skills": skills,
    })
}

fn extension(name: &str, description: &str, params: Value) -> Value {
    json!({
        "uri": format!("{EXTENSION_BASE}/{name}/v1"),
        "description": description,
        "required": false,
        "params": params,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_has_the_required_fields() {
        let card = agent_card("https://meeting.example");
        for field in [
            "name",
            "description",
            "supportedInterfaces",
            "version",
            "capabilities",
            "defaultInputModes",
            "defaultOutputModes",
            "skills",
        ] {
            assert!(card.get(field).is_some(), "{field}");
        }
        let skill = &card["skills"][0];
        for field in ["id", "name", "description", "tags"] {
            assert!(skill.get(field).is_some(), "{field}");
        }
        let ext = &card["capabilities"]["extensions"];
        assert_eq!(ext[0]["params"]["url"], "https://meeting.example/mcp");
        assert_eq!(ext[1]["params"]["url"], "https://meeting.example/utcp");
        assert_eq!(
            ext[2]["params"]["url"],
            "https://meeting.example/api/v1/openapi.json"
        );
        assert_eq!(ext[3]["uri"], format!("{EXTENSION_BASE}/cli/v1"));
        assert_eq!(
            ext[3]["params"]["install"][0]["command"],
            "brew install adusingi/tap/meet"
        );
    }
}
