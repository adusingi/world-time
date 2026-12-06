//! [`ApiError`]: a failed tool call.
//!
//! The REST API sends it in its envelope with `status` as the HTTP status;
//! MCP sends it as a tool error; the CLI maps `status` to an exit code.
//! Messages describe the caller's input only, never internal details.

/// A failed call: an HTTP status, a stable code and a message for the caller.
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

    /// 502 `upstream_error`: a service the tool depends on failed.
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
}

impl From<meet_core::Error> for ApiError {
    fn from(err: meet_core::Error) -> Self {
        Self::new(400, err.code(), err.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_errors_keep_their_code() {
        let err = ApiError::from(meet_core::Error::UnknownTimeZone { name: "JST".into() });
        assert_eq!((err.status, err.code), (400, "unknown_time_zone"));
        assert_eq!(err.message, "unknown time zone: \"JST\"");
    }
}
