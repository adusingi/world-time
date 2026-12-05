//! API errors and the `/api/v1` response envelope.
//!
//! Success: `{ "success": true, "data": … }`.
//! Failure: `{ "success": false, "error": { "code", "message" } }`.
//! Messages describe the caller's input only; internal details are logged by
//! the glue and never sent.

use schemars::JsonSchema;
use serde::Serialize;

use crate::http::Response;

/// A failed API call: an HTTP status, a stable code and a message for the caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiError {
    /// HTTP status code.
    pub status: u16,
    /// Stable, machine-readable code, for example `invalid_request`.
    pub code: &'static str,
    /// What went wrong, in plain words, for the caller.
    pub message: String,
}

impl ApiError {
    /// An error with this status, code and message.
    #[must_use]
    pub fn new(status: u16, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
        }
    }

    /// 400 `invalid_request`: a field is missing or has a bad value.
    #[must_use]
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(400, "invalid_request", message)
    }

    /// 400 `invalid_json`: the body is not JSON.
    #[must_use]
    pub fn invalid_json(err: &serde_json::Error) -> Self {
        Self::new(
            400,
            "invalid_json",
            format!("Body is not valid JSON: {err}"),
        )
    }

    /// 404 `not_found`: no such API route.
    #[must_use]
    pub fn not_found(path: &str) -> Self {
        Self::new(404, "not_found", format!("No API route at {path}"))
    }

    /// 405 `method_not_allowed`.
    #[must_use]
    pub fn method_not_allowed(allowed: &str) -> Self {
        Self::new(
            405,
            "method_not_allowed",
            format!("Use {allowed} for this route"),
        )
    }

    /// 413 `payload_too_large`.
    #[must_use]
    pub fn too_large(limit: usize) -> Self {
        Self::new(
            413,
            "payload_too_large",
            format!("Body is larger than {limit} bytes"),
        )
    }

    /// 429 `rate_limited`.
    #[must_use]
    pub fn rate_limited() -> Self {
        Self::new(
            429,
            "rate_limited",
            "Too many requests; retry after a minute",
        )
    }

    /// 502 `upstream_error`: a service the Worker depends on failed.
    #[must_use]
    pub fn upstream(what: &str) -> Self {
        Self::new(
            502,
            "upstream_error",
            format!("{what} is unavailable right now; retry later"),
        )
    }

    /// 500 `internal_error`, with no detail.
    #[must_use]
    pub fn internal() -> Self {
        Self::new(500, "internal_error", "Internal error; retry later")
    }

    /// The envelope response for this error.
    #[must_use]
    pub fn into_response(self) -> Response {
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

impl From<meet_core::Error> for ApiError {
    fn from(err: meet_core::Error) -> Self {
        Self::new(400, err.code(), err.to_string())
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

    #[test]
    fn core_errors_keep_their_code() {
        let err = ApiError::from(meet_core::Error::UnknownTimeZone { name: "JST".into() });
        assert_eq!((err.status, err.code), (400, "unknown_time_zone"));
        assert_eq!(err.message, "unknown time zone: \"JST\"");
    }
}
