//! CLI errors: a stable code, a message, how to fix it, and an exit code.
//!
//! Exit codes are part of the interface (listed in `meet --help`):
//!
//! | code | meaning |
//! |------|---------|
//! | 0 | success |
//! | 1 | internal error (a bug; please report it) |
//! | 2 | usage error: unknown command or flag, missing value |
//! | 3 | invalid input: bad time, zone, window, JSON or tool input |
//! | 4 | place not found, or ambiguous (the error lists candidates) |
//! | 5 | network or upstream service failed (only `share`, `--online`, or a city that is not in the bundled list) |

use meet_tools::ApiError;
use serde::Serialize;

/// Exit code: success.
pub const EXIT_OK: u8 = 0;
/// Exit code: internal error.
pub const EXIT_INTERNAL: u8 = 1;
/// Exit code: usage error (clap uses 2 too).
pub const EXIT_USAGE: u8 = 2;
/// Exit code: invalid input.
pub const EXIT_INPUT: u8 = 3;
/// Exit code: place not found or ambiguous.
pub const EXIT_PLACE: u8 = 4;
/// Exit code: network or upstream failure.
pub const EXIT_NETWORK: u8 = 5;

/// A failed command.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CliError {
    /// Stable machine-readable code, for example `ambiguous_place`.
    pub code: String,
    /// What went wrong.
    pub message: String,
    /// How to fix it, with a command to run when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// For `ambiguous_place`: the candidates, most populous first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub candidates: Vec<String>,
    /// The process exit code.
    #[serde(skip)]
    pub exit: u8,
}

impl CliError {
    /// An error with this exit code, code and message.
    pub fn new(exit: u8, code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_owned(),
            message: message.into(),
            hint: None,
            candidates: Vec::new(),
            exit,
        }
    }

    /// Exit 3, `invalid_request`.
    pub fn input(message: impl Into<String>) -> Self {
        Self::new(EXIT_INPUT, "invalid_request", message)
    }

    /// Exit 5, `network_error`.
    pub fn network(message: impl Into<String>) -> Self {
        Self::new(EXIT_NETWORK, "network_error", message)
    }

    /// Exit 1, `internal_error`.
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(EXIT_INTERNAL, "internal_error", message)
    }

    /// A meet-core error, mapped like the tools map it (exit 3).
    pub fn from_core(err: meet_core::Error) -> Self {
        Self::from(ApiError::from(err))
    }

    /// Add how to fix it.
    #[must_use]
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

impl From<ApiError> for CliError {
    /// Tool errors keep their code. 4xx is the caller's input (exit 3),
    /// 502 an upstream service (exit 5), anything else a bug (exit 1).
    fn from(err: ApiError) -> Self {
        let exit = match err.status {
            429 => EXIT_NETWORK,
            400..=499 => EXIT_INPUT,
            502..=504 => EXIT_NETWORK,
            _ => EXIT_INTERNAL,
        };
        let hint = match err.code {
            "unknown_time_zone" => Some(
                "use an IANA zone such as Asia/Tokyo, or a city name: meet cities <name>"
                    .to_owned(),
            ),
            "request_too_large" => {
                Some("shorten the window, raise --step or use fewer people".to_owned())
            }
            "invalid_request" | "invalid_json" => {
                Some("see the input schema: meet tools --json".to_owned())
            }
            _ => None,
        };
        Self {
            hint,
            ..Self::new(exit, err.code, err.message)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_errors_map_to_exit_codes() {
        let input = CliError::from(ApiError::invalid("x"));
        assert_eq!(
            (input.exit, input.code.as_str()),
            (EXIT_INPUT, "invalid_request")
        );
        assert_eq!(CliError::from(ApiError::upstream("x")).exit, EXIT_NETWORK);
        assert_eq!(CliError::from(ApiError::internal()).exit, EXIT_INTERNAL);
        let tz = CliError::from(ApiError::new(400, "unknown_time_zone", "x"));
        assert!(tz.hint.is_some_and(|h| h.contains("meet cities")));
    }
}
