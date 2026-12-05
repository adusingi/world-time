//! The one error type of the crate.

/// Everything that can go wrong in `meet-core`. Each variant has a stable,
/// machine-readable [`code`](Error::code) for the REST and MCP layers.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The name is not an IANA time zone in the bundled tz database.
    #[error("unknown time zone: {name:?}")]
    UnknownTimeZone {
        /// The name as given.
        name: String,
    },
    /// A date-time is outside the range the tz maths supports.
    #[error("date-time out of range: {detail}")]
    OutOfRange {
        /// What overflowed.
        detail: String,
    },
    /// A request field has an invalid value.
    #[error("invalid {field}: {reason}")]
    InvalidRequest {
        /// The JSON path of the field, for example `participants[2].work_end`.
        field: String,
        /// Why it is invalid, in plain words.
        reason: String,
    },
    /// The request is valid but would cost more CPU than one call may use.
    #[error("this search is too large for one call: {advice}")]
    RequestTooLarge {
        /// Estimated cost in work units.
        work: u64,
        /// The most work units one call may cost.
        limit: u64,
        /// Why, and how to make the request smaller, in plain words.
        advice: String,
    },
}

impl Error {
    /// A stable code: `unknown_time_zone`, `out_of_range`, `invalid_request`
    /// or `request_too_large`.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnknownTimeZone { .. } => "unknown_time_zone",
            Self::OutOfRange { .. } => "out_of_range",
            Self::InvalidRequest { .. } => "invalid_request",
            Self::RequestTooLarge { .. } => "request_too_large",
        }
    }

    pub(crate) fn invalid(field: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::InvalidRequest {
            field: field.into(),
            reason: reason.into(),
        }
    }

    pub(crate) fn range(err: &jiff::Error) -> Self {
        Self::OutOfRange {
            detail: err.to_string(),
        }
    }
}
