//! The agent discovery documents: the UTCP manual (`/utcp`), the A2A agent
//! card (`/.well-known/agent-card.json`) and `/llms.txt`. Each is a view of
//! the tool registry ([`TOOLS`](crate::registry::TOOLS)); none describes a
//! tool by hand. The MCP server (`crate::mcp`) is the fourth view.

mod card;
#[cfg(test)]
mod drift;
mod llms;
mod utcp;

pub use card::agent_card;
pub use llms::llms_txt;
pub use utcp::{UTCP_VERSION, utcp_manual};

use serde_json::{Map, Value};

use crate::host::Host;
use crate::http::{Method, Request, Response};

/// Path of the UTCP manual.
pub const UTCP_PATH: &str = "/utcp";
/// Path of the A2A agent card.
pub const AGENT_CARD_PATH: &str = "/.well-known/agent-card.json";
/// Path of the plain-text guide for agents.
pub const LLMS_PATH: &str = "/llms.txt";
/// Path of the MCP endpoint.
pub const MCP_PATH: &str = "/mcp";

/// Name of the service, for agents.
pub const SERVICE_NAME: &str = "meeting.mobayilo.com";
/// Version of the agent interface (the crate version).
pub const SERVICE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// What the service does and how an agent uses it. The MCP `instructions`
/// and the top of `/llms.txt`; the tool descriptions add the details.
pub const INSTRUCTIONS: &str = "Time-zone tools for scheduling across countries. \
    Typical flow: (1) search_cities turns each city name into an IANA time zone (`tz`); \
    pick the right match by country and region. (2) get_current_time tells you today's date \
    for each person, so you can turn \"next week\" into a window of RFC 3339 instants. \
    (3) find_meeting_times ranks slots in that window: give one participant per person with \
    their `tz` (and working hours or busy times if you know them), the window and the meeting \
    length; the best slot is first, with every participant's local time. (4) create_share_link \
    gives a short link to a planner page that shows the cities side by side, for the humans. \
    convert_time answers \"what time is 15:00 in Tokyo for Paris and New York\". All times \
    are DST-correct. Errors carry a stable code and a message that says how to fix the input; \
    request_too_large means the search is too big for one call: shorten the window, raise \
    step_minutes or split the participants. No API key; about 60 calls per minute per client.";

/// Answer a discovery document route (`GET` or a CORS preflight).
#[must_use]
pub fn document(host: &dyn Host, req: &Request) -> Option<Response> {
    let path = req.url.path();
    if ![UTCP_PATH, AGENT_CARD_PATH, LLMS_PATH].contains(&path) {
        return None;
    }
    let res = match req.method {
        Method::Options => Response::empty(204)
            .header("access-control-allow-methods", "GET, OPTIONS")
            .header("access-control-allow-headers", "Content-Type")
            .header("access-control-max-age", "86400"),
        Method::Get => {
            let origin = host.origin();
            let res = match path {
                UTCP_PATH => Response::json(200, &utcp_manual(&origin)),
                AGENT_CARD_PATH => Response::json(200, &agent_card(&origin)),
                _ => Response::empty(200)
                    .header("content-type", "text/plain; charset=utf-8")
                    .with_body(llms_txt(&origin).into_bytes()),
            };
            res.header("cache-control", "public, max-age=3600")
        }
        _ => Response::empty(405).header("allow", "GET, HEAD, OPTIONS"),
    };
    Some(res.header("access-control-allow-origin", "*"))
}

/// Put a self-contained JSON Schema (`$schema` and `$defs` at its root)
/// inside a larger schema built by `wrap`, keeping its `$ref`s valid: the
/// `$defs` move to the root of the result, where `#/$defs/…` points.
#[must_use]
pub fn nest_schema(schema: &schemars::Schema, wrap: impl FnOnce(Value) -> Value) -> Value {
    let mut inner = schema.as_value().clone();
    let defs = inner.as_object_mut().and_then(|o| {
        o.remove("$schema");
        o.remove("$defs")
    });
    let mut outer = wrap(inner);
    if let (Some(defs), Some(obj)) = (defs, outer.as_object_mut()) {
        obj.insert("$defs".into(), defs);
    }
    outer
}

/// A query-string schema for a `GET` binding: every parameter is a string.
#[must_use]
pub fn query_schema(params: &[crate::registry::QueryParam]) -> Value {
    let mut properties = Map::new();
    for p in params {
        properties.insert(
            p.name.into(),
            serde_json::json!({
                "type": "string", "description": p.description, "examples": [p.example],
            }),
        );
    }
    let required: Vec<&str> = params
        .iter()
        .filter(|p| p.required)
        .map(|p| p.name)
        .collect();
    serde_json::json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::memory::MemoryHost;

    fn get(method: Method, path: &str) -> Option<Response> {
        let url = format!("https://meeting.example{path}").parse().unwrap();
        document(&MemoryHost::default(), &Request::new(method, url))
    }

    #[test]
    fn serves_the_documents() {
        for (path, kind) in [
            (UTCP_PATH, "application/json"),
            (AGENT_CARD_PATH, "application/json"),
            (LLMS_PATH, "text/plain; charset=utf-8"),
        ] {
            let res = get(Method::Get, path).unwrap();
            assert_eq!(res.status, 200, "{path}");
            assert_eq!(res.header_value("content-type"), Some(kind));
            assert_eq!(res.header_value("access-control-allow-origin"), Some("*"));
            assert_eq!(get(Method::Options, path).unwrap().status, 204);
            assert_eq!(get(Method::Post, path).unwrap().status, 405);
        }
        assert!(get(Method::Get, "/other").is_none());
    }

    #[test]
    fn nesting_keeps_refs_valid() {
        let tool = crate::registry::tool("find_meeting_times").unwrap();
        let v = nest_schema(
            &tool.input_schema(),
            |s| serde_json::json!({ "type": "object", "properties": { "body": s } }),
        );
        assert!(v["$defs"]["Participant"].is_object());
        assert!(v["properties"]["body"].get("$defs").is_none());
        assert!(v["properties"]["body"].get("$schema").is_none());
        let text = v.to_string();
        for part in text.split("\"$ref\":\"#/").skip(1) {
            let pointer = part.split('"').next().unwrap_or_default();
            assert!(v.pointer(&format!("/{pointer}")).is_some(), "{pointer}");
        }
    }
}
