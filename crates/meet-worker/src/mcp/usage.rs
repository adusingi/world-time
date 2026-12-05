//! What an MCP message records in the usage metrics ([`crate::metrics`]).

use serde_json::{Map, Value};

use crate::metrics::{Interface, Usage};
use crate::registry::tool;

/// Where a modern (2026-07-28) request names its client.
const META_CLIENT_INFO: &str = "io.modelcontextprotocol/clientInfo";

/// An MCP usage record; `client` is a `clientInfo` object, when sent.
pub fn mcp_usage(tool: &'static str, outcome: &'static str, client: Option<&Value>) -> Usage {
    let field = |c: &Value, k: &str| c.get(k).and_then(Value::as_str).map(str::to_owned);
    Usage {
        interface: Interface::Mcp,
        tool,
        outcome,
        client: client
            .and_then(|c| Some((field(c, "name")?, field(c, "version").unwrap_or_default()))),
    }
}

/// The usage record of a message, for `initialize` and `tools/call` only.
pub fn usage_of(method: &str, params: &Map<String, Value>) -> Option<Usage> {
    let meta = params.get("_meta").and_then(|m| m.get(META_CLIENT_INFO));
    match method {
        "initialize" => Some(mcp_usage("initialize", "ok", params.get("clientInfo"))),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str);
            let tool = name.and_then(tool).map_or("unknown", |t| t.name);
            Some(mcp_usage(tool, "ok", meta))
        }
        _ => None,
    }
}
