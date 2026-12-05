//! `/mcp`: a stateless MCP server over Streamable HTTP, a thin adapter over
//! the tool registry (map decision D4).
//!
//! Dual-era, as the 2026-07-28 spec allows:
//! - **Modern** (2026-07-28): every request carries
//!   `params._meta["io.modelcontextprotocol/protocolVersion"]` and the
//!   `MCP-Protocol-Version`, `Mcp-Method` and (for `tools/call`) `Mcp-Name`
//!   headers, which must match the body. Results carry `resultType`.
//! - **Legacy** (2025-11-25, 2025-06-18, 2025-03-26): `initialize`, then
//!   plain requests. No session is minted; every request stands alone.
//!
//! One JSON-RPC message per POST, answered with one JSON object (no SSE);
//! notifications get 202. GET and DELETE get 405. Every POST counts against
//! the API rate limit. `initialize` and `tools/call` each write one usage
//! data point ([`crate::metrics`]), with the client's `clientInfo` when sent.

mod methods;
pub mod rpc;
mod usage;

use base64::Engine;
use serde_json::{Map, Value};
use url::Url;

use crate::host::Host;
use crate::http::{MAX_BODY_BYTES, Method, Request, Response};
use crate::metrics::{Timer, Usage};
use rpc::{HEADER_MISMATCH, INVALID_PARAMS, INVALID_REQUEST, PARSE_ERROR, RATE_LIMITED, RpcError};
use usage::{mcp_usage, usage_of};

pub use methods::tool_definition;

/// The modern protocol revision.
pub const MODERN_VERSION: &str = "2026-07-28";
/// Legacy revisions served after an `initialize` handshake, newest first.
pub const LEGACY_VERSIONS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];
/// Every revision this server speaks, newest first.
pub const PROTOCOL_VERSIONS: [&str; 4] = [MODERN_VERSION, "2025-11-25", "2025-06-18", "2025-03-26"];

const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const META_CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";

/// Which protocol generation a request follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Era {
    /// 2026-07-28: per-request `_meta`, no handshake.
    Modern,
    /// 2025-11-25 and older: `initialize` handshake.
    Legacy,
}

/// Handle a request to `/mcp`.
pub async fn handle(host: &dyn Host, req: &Request) -> Response {
    let origin = req.header("origin").map(str::to_owned);
    if let Some(o) = origin.as_deref() {
        if !origin_allowed(o, &host.origin()) {
            let err = RpcError::new(INVALID_REQUEST, format!("Origin {o} is not allowed"));
            return Response {
                status: 403,
                ..err.into_response(&Value::Null, Era::Modern)
            };
        }
    }
    let res = match req.method {
        Method::Options => Response::empty(204)
            .header("access-control-allow-methods", "POST, OPTIONS")
            .header(
                "access-control-allow-headers",
                "Content-Type, Accept, MCP-Protocol-Version, Mcp-Method, Mcp-Name, Authorization",
            )
            .header("access-control-max-age", "86400"),
        Method::Post => post(host, req).await,
        _ => Response::empty(405).header("allow", "POST, OPTIONS"),
    };
    // Only allowed origins get here, so CORS can name them.
    match origin {
        Some(o) => res
            .header("access-control-allow-origin", o)
            .header("vary", "Origin"),
        None => res,
    }
}

/// DNS-rebinding defence (the spec's MUST): a browser origin must be this
/// site or a local development tool (MCP Inspector and the like). Agents
/// outside a browser send no `Origin` and are not affected.
fn origin_allowed(origin: &str, own: &str) -> bool {
    if origin == own {
        return true;
    }
    Url::parse(origin).is_ok_and(|u| {
        matches!(u.scheme(), "http" | "https")
            && matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
    })
}

async fn post(host: &dyn Host, req: &Request) -> Response {
    let timer = Timer::start(host);
    let mut usage = None;
    let res = respond(host, req, &mut usage).await;
    if let Some(usage) = usage {
        timer.record(host, req, &usage);
    }
    res
}

/// Answer one POST; `usage` is set when the message is a call to record.
async fn respond(host: &dyn Host, req: &Request, usage: &mut Option<Usage>) -> Response {
    let key = req.client_ip.as_deref().unwrap_or("anonymous");
    if !host.rate_limit(key).await.unwrap_or(true) {
        // The body is not read, so the tool is not known.
        *usage = Some(mcp_usage("unknown", "rate_limited", None));
        let err = RpcError::new(RATE_LIMITED, "Too many requests; retry after a minute");
        return err.into_response(&Value::Null, Era::Modern);
    }
    if req.body.len() > MAX_BODY_BYTES {
        let err = RpcError::new(
            INVALID_REQUEST,
            format!("Body is larger than {MAX_BODY_BYTES} bytes"),
        );
        return Response {
            status: 413,
            ..err.into_response(&Value::Null, Era::Modern)
        };
    }
    match message(host, req, usage).await {
        Ok(res) => res,
        Err((id, era, err)) => {
            if let Some(u) = usage.as_mut() {
                u.outcome = err.code_name();
            }
            err.into_response(&id, era)
        }
    }
}

type Failure = (Value, Era, RpcError);

async fn message(
    host: &dyn Host,
    req: &Request,
    usage: &mut Option<Usage>,
) -> Result<Response, Failure> {
    let fail = |id: &Value, code, msg: &str| (id.clone(), Era::Modern, RpcError::new(code, msg));
    let null = Value::Null;
    let body: Value = serde_json::from_slice(&req.body)
        .map_err(|e| fail(&null, PARSE_ERROR, &format!("Parse error: {e}")))?;
    let Value::Object(msg) = body else {
        let what = if body.is_array() {
            "Batches are not supported; send one message per POST"
        } else {
            "Expected a JSON-RPC request object"
        };
        return Err(fail(&null, INVALID_REQUEST, what));
    };
    let id = msg.get("id").cloned();
    let id_ref = id.as_ref().unwrap_or(&null);
    let method = match (
        msg.get("jsonrpc").and_then(Value::as_str),
        msg.get("method"),
    ) {
        (Some("2.0"), Some(Value::String(m))) => m.as_str(),
        _ => {
            return Err(fail(
                id_ref,
                INVALID_REQUEST,
                "Expected {\"jsonrpc\": \"2.0\", \"method\": …}",
            ));
        }
    };
    let Some(id) = id else {
        // A notification (for example notifications/initialized): accepted, ignored.
        return Ok(Response::empty(202));
    };
    if !(id.is_string() || id.is_i64() || id.is_u64()) {
        return Err(fail(
            &null,
            INVALID_REQUEST,
            "id must be a string or an integer",
        ));
    }
    let empty = Map::new();
    let params = match msg.get("params") {
        None => &empty,
        Some(Value::Object(p)) => p,
        Some(_) => return Err(fail(&id, INVALID_PARAMS, "params must be an object")),
    };
    *usage = usage_of(method, params);
    let era = select_era(req, method, params).map_err(|(era, e)| (id.clone(), era, e))?;
    let mut outcome = "ok";
    let result = methods::call(host, era, method, params, &mut outcome)
        .await
        .map_err(|e| (id.clone(), era, e))?;
    if let Some(u) = usage.as_mut() {
        u.outcome = outcome;
    }
    Ok(rpc::result(&id, &result))
}

/// Pick the era from the body and check the modern header rules.
fn select_era(
    req: &Request,
    method: &str,
    params: &Map<String, Value>,
) -> Result<Era, (Era, RpcError)> {
    let modern = |code, msg: String| (Era::Modern, RpcError::new(code, msg));
    let header = req.header("mcp-protocol-version");
    let meta = params.get("_meta").and_then(Value::as_object);
    let Some(version) = meta.and_then(|m| m.get(META_VERSION)) else {
        return match header {
            _ if method == "initialize" => Ok(Era::Legacy),
            None => Ok(Era::Legacy), // assume 2025-03-26, as the spec allows
            Some(h) if LEGACY_VERSIONS.contains(&h) => Ok(Era::Legacy),
            Some(MODERN_VERSION) => Err(modern(
                INVALID_PARAMS,
                format!(
                    "A {MODERN_VERSION} request needs params._meta[\"{META_VERSION}\"] and [\"{META_CAPABILITIES}\"]"
                ),
            )),
            Some(h) => Err((Era::Modern, RpcError::unsupported_version(h))),
        };
    };
    let version = version.as_str().unwrap_or_default();
    if version != MODERN_VERSION {
        return Err((Era::Modern, RpcError::unsupported_version(version)));
    }
    if !meta
        .and_then(|m| m.get(META_CAPABILITIES))
        .is_some_and(Value::is_object)
    {
        return Err(modern(
            INVALID_PARAMS,
            format!("params._meta[\"{META_CAPABILITIES}\"] must be an object"),
        ));
    }
    let check = |name: &str, body: Option<&str>| -> Result<(), (Era, RpcError)> {
        match req.header(name).map(decode_header) {
            None => Err(modern(
                HEADER_MISMATCH,
                format!("Header {name} is required"),
            )),
            Some(h) if Some(h.as_str()) == body => Ok(()),
            Some(h) => Err(modern(
                HEADER_MISMATCH,
                format!(
                    "Header mismatch: {name} header value {h:?} does not match body value {:?}",
                    body.unwrap_or_default()
                ),
            )),
        }
    };
    check("MCP-Protocol-Version", Some(version))?;
    check("Mcp-Method", Some(method))?;
    if method == "tools/call" {
        check("Mcp-Name", params.get("name").and_then(Value::as_str))?;
    }
    Ok(Era::Modern)
}

/// Decode the `=?base64?…?=` header form of the spec; other values as-is.
fn decode_header(value: &str) -> String {
    value
        .strip_prefix("=?base64?")
        .and_then(|v| v.strip_suffix("?="))
        .and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok())
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_else(|| value.to_owned())
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_modern;
