//! Usage metrics: one Workers Analytics Engine data point per tool call.
//!
//! The fields are fixed and small; no IP address, no request content and
//! no personal data is written. The layout (also in the worker README and
//! ARCHITECTURE.md §7):
//!
//! | Column | Field | Example |
//! |---|---|---|
//! | `index1` | tool (the sampling key) | `find_meeting_times` |
//! | `blob1` | interface | `rest`, `utcp`, `mcp` |
//! | `blob2` | tool, `initialize` (MCP handshake) or `unknown` | `convert_time` |
//! | `blob3` | outcome: `ok` or an error code | `ok`, `invalid_request`, `rate_limited` |
//! | `blob4` | latency bucket | `<50ms`, `50-200ms`, `200ms-1s`, `>1s` |
//! | `blob5` | country (`request.cf.country`) | `JP` |
//! | `blob6` | MCP client name, from `clientInfo` | `claude-code` |
//! | `blob7` | MCP client version | `2.1.0` |
//! | `double1` | latency in milliseconds | `12` |
//!
//! Writing goes through [`Host::record`], which never fails and never waits.

use crate::host::Host;
use crate::http::Request;

/// The request header the UTCP manual's call templates send, so UTCP calls
/// can be told apart from plain REST calls (both reach `/api/v1`).
pub const UTCP_HEADER: &str = "x-meeting-client";
/// The value of [`UTCP_HEADER`] in the UTCP manual.
pub const UTCP_HEADER_VALUE: &str = "utcp";
/// Longest client name or version kept, in bytes.
const MAX_CLIENT_FIELD: usize = 64;

/// One data point, in Analytics Engine terms.
#[derive(Debug, Clone, PartialEq)]
pub struct DataPoint {
    /// The sampling key (`index1`).
    pub index: String,
    /// `blob1`, `blob2`, … in order.
    pub blobs: Vec<String>,
    /// `double1`, … in order.
    pub doubles: Vec<f64>,
}

/// The interface a call came through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interface {
    /// `/api/v1` without the UTCP header.
    Rest,
    /// `/api/v1` with the UTCP header (a call template from `/utcp`).
    Utcp,
    /// `POST /mcp`.
    Mcp,
}

impl Interface {
    /// REST or UTCP, from the request headers.
    #[must_use]
    pub fn of_rest_call(req: &Request) -> Self {
        match req.header(UTCP_HEADER) {
            Some(v) if v.eq_ignore_ascii_case(UTCP_HEADER_VALUE) => Self::Utcp,
            _ => Self::Rest,
        }
    }

    /// The `blob1` value.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Rest => "rest",
            Self::Utcp => "utcp",
            Self::Mcp => "mcp",
        }
    }
}

/// One tool call, ready to record.
#[derive(Debug, Clone, PartialEq)]
pub struct Usage {
    /// The interface.
    pub interface: Interface,
    /// A registry tool name, `initialize` or `unknown`; never caller text.
    pub tool: &'static str,
    /// `ok` or a stable error code.
    pub outcome: &'static str,
    /// MCP `clientInfo` name and version, when the client sent them.
    pub client: Option<(String, String)>,
}

/// A timer for one call: start it when the request arrives, then
/// [`Timer::record`] the usage when the response is ready.
pub struct Timer {
    start_ms: f64,
}

impl Timer {
    /// Start timing now.
    #[must_use]
    pub fn start(host: &dyn Host) -> Self {
        Self {
            start_ms: host.clock_ms(),
        }
    }

    /// Record `usage` with the time since [`Timer::start`].
    pub fn record(self, host: &dyn Host, req: &Request, usage: &Usage) {
        let latency = (host.clock_ms() - self.start_ms).max(0.0);
        host.record(&data_point(usage, latency, req));
    }
}

/// Build the data point (pure, for tests).
#[must_use]
pub fn data_point(usage: &Usage, latency_ms: f64, req: &Request) -> DataPoint {
    let country = req
        .geo
        .as_ref()
        .and_then(|g| g.country.as_deref())
        .filter(|c| c.len() == 2 && c.bytes().all(|b| b.is_ascii_alphanumeric()))
        .unwrap_or_default();
    let (name, version) = usage
        .client
        .as_ref()
        .map(|(n, v)| (clean(n), clean(v)))
        .unwrap_or_default();
    DataPoint {
        index: usage.tool.to_owned(),
        blobs: vec![
            usage.interface.as_str().to_owned(),
            usage.tool.to_owned(),
            usage.outcome.to_owned(),
            latency_bucket(latency_ms).to_owned(),
            country.to_owned(),
            name,
            version,
        ],
        doubles: vec![latency_ms.round()],
    }
}

/// The latency bucket (`blob4`).
#[must_use]
pub fn latency_bucket(ms: f64) -> &'static str {
    match ms {
        m if m < 50.0 => "<50ms",
        m if m < 200.0 => "50-200ms",
        m if m < 1000.0 => "200ms-1s",
        _ => ">1s",
    }
}

/// A client name or version as stored: printable ASCII only, at most
/// [`MAX_CLIENT_FIELD`] bytes.
fn clean(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_graphic() || *c == ' ')
        .take(MAX_CLIENT_FIELD)
        .collect::<String>()
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests;
