//! API errors and the `/api/v1` response envelope.
//!
//! Success: `{ "success": true, "data": … }`.
//! Failure: `{ "success": false, "error": { "code", "message" } }`.
//! Messages describe the caller's input only; internal details are logged by
//! the glue and never sent. [`ApiError`] itself lives in the tool registry
//! (`meet-tools`), which the CLI shares.

use schemars::JsonSchema;
use serde::Serialize;

pub use meet_tools::ApiError;

use crate::http::Response;

/// An [`ApiError`] as an `/api/v1` response.
pub trait IntoResponse {
    /// The envelope response for this error.
    fn into_response(self) -> Response;
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = Envelope::<()> {
            success: false,
            data: None,
            error: Some(ErrorBody {
                code: self.code,
                message: self.message,
            }),
        };
        let res = Response::json(self.status, &body).header("cache-control", "no-store");
        if self.status == 429 {
            res.header("retry-after", "60")
        } else {
            res
        }
    }
}

/// The `/api/v1` response envelope.
#[derive(Debug, Serialize)]
pub struct Envelope<T> {
    /// True when `data` is set, false when `error` is set.
    pub success: bool,
    /// The result, on success.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<T>,
    /// The error, on failure.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<ErrorBody>,
}

/// The `error` object of a failed call.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ErrorBody {
    /// Stable machine-readable code, for example "invalid_request",
    /// "unknown_time_zone", "rate_limited" or "upstream_error".
    pub code: &'static str,
    /// What went wrong, in plain words.
    pub message: String,
}

/// The envelope response for a successful call.
#[must_use]
pub fn success<T: Serialize>(data: T) -> Response {
    let body = Envelope {
        success: true,
        data: Some(data),
        error: None,
    };
    Response::json(200, &body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(res: &Response) -> serde_json::Value {
        serde_json::from_slice(&res.body).unwrap_or_default()
    }

    #[test]
    fn envelopes() {
        let ok = success(serde_json::json!({ "a": 1 }));
        assert_eq!(
            body(&ok),
            serde_json::json!({ "success": true, "data": { "a": 1 } })
        );
        let err = ApiError::rate_limited().into_response();
        assert_eq!(err.status, 429);
        assert_eq!(err.header_value("retry-after"), Some("60"));
        assert_eq!(body(&err)["error"]["code"], "rate_limited");
        assert_eq!(body(&err)["success"], false);
    }
}
