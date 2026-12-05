//! The MCP methods: `initialize` (legacy), `server/discover`, `ping`,
//! `tools/list` and `tools/call`. Tools come from the registry and are
//! called through [`ToolDef::call`](crate::registry::ToolDef::call), the
//! same validation path as the REST API.

use serde::Serialize;
use serde_json::value::RawValue;
use serde_json::{Map, Value, json};

use super::rpc::{INTERNAL_ERROR, INVALID_PARAMS, METHOD_NOT_FOUND, RpcError};
use super::{Era, LEGACY_VERSIONS, MODERN_VERSION, PROTOCOL_VERSIONS};
use crate::agents::{INSTRUCTIONS, SERVICE_NAME, SERVICE_VERSION};
use crate::host::Host;
use crate::registry::{TOOLS, ToolDef, tool};

/// How long a client may cache `tools/list` and `server/discover` (1 hour).
const TTL_MS: u64 = 3_600_000;

/// Run `method` and return its result, serialized. A tool's own failure
/// (a result with `isError`) sets `outcome` to its error code.
pub async fn call(
    host: &dyn Host,
    era: Era,
    method: &str,
    params: &Map<String, Value>,
    outcome: &mut &'static str,
) -> Result<Box<RawValue>, RpcError> {
    let mut result = match (method, era) {
        ("initialize", Era::Legacy) => initialize(host, params),
        ("server/discover", _) => discover(host, era),
        ("ping", _) => json!({}),
        ("tools/list", _) => tools_list(era),
        ("tools/call", _) => return tools_call(host, era, params, outcome).await,
        _ => {
            return Err(RpcError::new(
                METHOD_NOT_FOUND,
                format!("Method not found: {method}"),
            ));
        }
    };
    if let (Some(Value::Object(extra)), Some(r)) =
        (modern_fields(host, era), result.as_object_mut())
    {
        r.extend(extra);
    }
    raw(&result)
}

/// The fields every modern result carries; `None` for legacy.
fn modern_fields(host: &dyn Host, era: Era) -> Option<Value> {
    (era == Era::Modern).then(|| {
        json!({
            "resultType": "complete",
            "_meta": { "io.modelcontextprotocol/serverInfo": server_info(host) },
        })
    })
}

fn raw(value: &impl Serialize) -> Result<Box<RawValue>, RpcError> {
    serde_json::value::to_raw_value(value)
        .map_err(|_| RpcError::new(INTERNAL_ERROR, "Internal error; retry later"))
}

/// A `tools/call` result. The tool output is serialized once, by the tool,
/// and embedded as is (a large result is megabytes; re-parsing it would
/// cost more CPU than the search).
#[derive(Serialize)]
struct CallResult<'a> {
    content: [TextContent<'a>; 1],
    #[serde(rename = "structuredContent", skip_serializing_if = "Option::is_none")]
    structured: Option<&'a RawValue>,
    #[serde(rename = "isError", skip_serializing_if = "std::ops::Not::not")]
    is_error: bool,
    #[serde(rename = "resultType", skip_serializing_if = "Option::is_none")]
    result_type: Option<&'static str>,
    #[serde(rename = "_meta", skip_serializing_if = "Option::is_none")]
    meta: Option<Value>,
}

#[derive(Serialize)]
struct TextContent<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    text: &'a str,
}

fn server_info(host: &dyn Host) -> Value {
    json!({
        "name": "meeting-mobayilo",
        "title": SERVICE_NAME,
        "version": SERVICE_VERSION,
        "description": "Meeting times across time zones, time conversion and city time zones.",
        "websiteUrl": host.origin(),
    })
}

fn capabilities() -> Value {
    json!({ "tools": { "listChanged": false } })
}

/// Legacy handshake: answer with the client's version when we speak it,
/// else our newest legacy version.
fn initialize(host: &dyn Host, params: &Map<String, Value>) -> Value {
    let asked = params.get("protocolVersion").and_then(Value::as_str);
    let version = asked
        .filter(|v| LEGACY_VERSIONS.contains(v))
        .unwrap_or(LEGACY_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": capabilities(),
        "serverInfo": server_info(host),
        "instructions": INSTRUCTIONS,
    })
}

fn discover(host: &dyn Host, era: Era) -> Value {
    let mut result = json!({
        "supportedVersions": PROTOCOL_VERSIONS,
        "capabilities": capabilities(),
        "instructions": INSTRUCTIONS,
        "ttlMs": TTL_MS,
        "cacheScope": "public",
    });
    if era == Era::Legacy {
        result["serverInfo"] = server_info(host);
    }
    debug_assert_eq!(PROTOCOL_VERSIONS[0], MODERN_VERSION);
    result
}

/// One registry tool as an MCP tool definition.
#[must_use]
pub fn tool_definition(t: &ToolDef) -> Value {
    json!({
        "name": t.name,
        "title": t.title,
        "description": t.description,
        "inputSchema": t.input_schema(),
        "outputSchema": t.output_schema(),
        "annotations": {
            "title": t.title,
            "readOnlyHint": t.effects.read_only,
            "destructiveHint": false,
            "idempotentHint": t.effects.idempotent,
            "openWorldHint": t.effects.open_world,
        },
    })
}

fn tools_list(era: Era) -> Value {
    let tools: Vec<Value> = TOOLS.iter().map(tool_definition).collect();
    let mut result = json!({ "tools": tools });
    if era == Era::Modern {
        result["ttlMs"] = json!(TTL_MS);
        result["cacheScope"] = json!("public");
    }
    result
}

/// Protocol errors (no tool name, unknown tool, arguments not an object)
/// are JSON-RPC errors; everything the tool reports, input validation
/// included, is a result with `isError: true`, so the model can fix it.
async fn tools_call(
    host: &dyn Host,
    era: Era,
    params: &Map<String, Value>,
    outcome: &mut &'static str,
) -> Result<Box<RawValue>, RpcError> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| RpcError::new(INVALID_PARAMS, "params.name must be a tool name"))?;
    let def = tool(name).ok_or_else(|| {
        let names: Vec<&str> = TOOLS.iter().map(|t| t.name).collect();
        RpcError::new(
            INVALID_PARAMS,
            format!("Unknown tool: {name}. Tools: {}", names.join(", ")),
        )
    })?;
    let arguments = match params.get("arguments") {
        None | Some(Value::Null) => json!({}),
        Some(v @ Value::Object(_)) => v.clone(),
        Some(_) => {
            return Err(RpcError::new(
                INVALID_PARAMS,
                "params.arguments must be an object",
            ));
        }
    };
    let modern = modern_fields(host, era);
    let result_type = modern.as_ref().map(|_| "complete");
    let meta = modern.and_then(|mut m| m.get_mut("_meta").map(Value::take));
    match def.call(host, arguments).await {
        Ok(output) => raw(&CallResult {
            content: [TextContent {
                kind: "text",
                text: output.get(),
            }],
            structured: Some(&output),
            is_error: false,
            result_type,
            meta,
        }),
        Err(err) => {
            *outcome = err.code;
            raw(&CallResult {
                content: [TextContent {
                    kind: "text",
                    text: &format!("{}: {}", err.code, err.message),
                }],
                structured: None,
                is_error: true,
                result_type,
                meta,
            })
        }
    }
}
