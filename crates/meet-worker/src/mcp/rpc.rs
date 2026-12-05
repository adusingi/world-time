//! JSON-RPC 2.0 errors and responses, with the HTTP status each era wants.

use serde::Serialize;
use serde_json::value::RawValue;
use serde_json::{Value, json};

use super::Era;
use crate::http::Response;

/// Invalid JSON.
pub const PARSE_ERROR: i64 = -32700;
/// Not a valid JSON-RPC request (also: a batch).
pub const INVALID_REQUEST: i64 = -32600;
/// Unknown method.
pub const METHOD_NOT_FOUND: i64 = -32601;
/// Bad params, unknown tool, missing modern `_meta` fields.
pub const INVALID_PARAMS: i64 = -32602;
/// HTTP headers missing or not matching the body (MCP 2026-07-28).
pub const HEADER_MISMATCH: i64 = -32020;
/// Unsupported protocol version (MCP 2026-07-28).
pub const UNSUPPORTED_PROTOCOL_VERSION: i64 = -32022;
/// The server failed.
pub const INTERNAL_ERROR: i64 = -32603;
/// Too many requests (implementation-defined server error).
pub const RATE_LIMITED: i64 = -32000;

/// A JSON-RPC error response in the making.
#[derive(Debug, Clone, PartialEq)]
pub struct RpcError {
    /// The JSON-RPC error code.
    pub code: i64,
    /// What went wrong, for the client.
    pub message: String,
    /// Extra data, for example the supported protocol versions.
    pub data: Option<Value>,
}

impl RpcError {
    /// An error without data.
    pub fn new(code: i64, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            data: None,
        }
    }

    /// `-32022` with the versions this server speaks.
    pub fn unsupported_version(requested: &str) -> Self {
        Self {
            data: Some(json!({ "supported": super::PROTOCOL_VERSIONS, "requested": requested })),
            ..Self::new(
                UNSUPPORTED_PROTOCOL_VERSION,
                format!(
                    "Unsupported protocol version {requested:?}; this server supports {}",
                    super::PROTOCOL_VERSIONS.join(", ")
                ),
            )
        }
    }

    /// A stable name for the code, for usage metrics.
    #[must_use]
    pub fn code_name(&self) -> &'static str {
        match self.code {
            PARSE_ERROR => "parse_error",
            INVALID_REQUEST => "invalid_request",
            METHOD_NOT_FOUND => "method_not_found",
            INVALID_PARAMS => "invalid_params",
            HEADER_MISMATCH => "header_mismatch",
            UNSUPPORTED_PROTOCOL_VERSION => "unsupported_version",
            RATE_LIMITED => "rate_limited",
            _ => "internal_error",
        }
    }

    /// The HTTP status. Modern clients (2026-07-28) get the statuses the
    /// spec names (400, 404 for an unknown method). Legacy clients get
    /// method-level errors with 200, because their SDKs only read a
    /// JSON-RPC error from a successful HTTP response.
    #[must_use]
    pub fn status(&self, era: Era) -> u16 {
        match (self.code, era) {
            (RATE_LIMITED, _) => 429,
            (PARSE_ERROR | INVALID_REQUEST | HEADER_MISMATCH | UNSUPPORTED_PROTOCOL_VERSION, _) => {
                400
            }
            (METHOD_NOT_FOUND, Era::Modern) => 404,
            (INVALID_PARAMS, Era::Modern) => 400,
            (_, Era::Legacy) => 200,
            (_, Era::Modern) => 500,
        }
    }

    /// The response, for request `id` (`null` when unknown).
    #[must_use]
    pub fn into_response(self, id: &Value, era: Era) -> Response {
        let status = self.status(era);
        let mut error = json!({ "code": self.code, "message": self.message });
        if let Some(data) = self.data {
            error["data"] = data;
        }
        let res = Response::json(
            status,
            &json!({ "jsonrpc": "2.0", "id": id, "error": error }),
        );
        if status == 429 {
            res.header("retry-after", "60")
        } else {
            res
        }
    }
}

#[derive(Serialize)]
struct Success<'a> {
    jsonrpc: &'static str,
    id: &'a Value,
    result: &'a RawValue,
}

/// A successful response to request `id`.
#[must_use]
pub fn result(id: &Value, result: &RawValue) -> Response {
    let body = Success {
        jsonrpc: "2.0",
        id,
        result,
    };
    Response::json(200, &body)
}
