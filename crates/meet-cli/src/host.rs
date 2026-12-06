//! The native [`Host`]: the local clock and blocking HTTPS (ureq + rustls).
//!
//! Tools that only compute never touch the network. Two things do, and only
//! when asked: Open-Meteo city search (`--online`, or a city that is not in
//! the bundled list) and the production API for share links.

use std::time::Duration;

use async_trait::async_trait;
use meet_core::jiff::Timestamp;
use meet_tools::{Host, HostError};
use serde::Deserialize;
use serde_json::Value;
use serde_json::value::RawValue;

use crate::error::CliError;

/// The production planner and API.
pub const DEFAULT_API_URL: &str = "https://meeting.mobayilo.com";

/// The local machine as a tool host.
pub struct NativeHost {
    api_url: String,
    agent: ureq::Agent,
    /// Set by `--offline`: every network call fails at once.
    offline: bool,
}

impl NativeHost {
    /// A host whose share links point at `api_url`.
    pub fn new(api_url: &str, offline: bool) -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .user_agent(concat!("meet-cli/", env!("CARGO_PKG_VERSION")))
            // Read error bodies too: the API explains a 4xx in its envelope.
            .http_status_as_error(false)
            .build()
            .new_agent();
        Self {
            api_url: api_url.trim_end_matches('/').to_owned(),
            agent,
            offline,
        }
    }

    /// The API base URL, without a trailing slash.
    pub fn api_url(&self) -> &str {
        &self.api_url
    }

    /// `POST` JSON to an `/api/v1` route and return the envelope's `data`.
    ///
    /// # Errors
    /// The API's own error (code and message) for a failed call; exit 5
    /// when the API cannot be reached.
    pub fn post_api(&self, path: &str, body: &Value) -> Result<Box<RawValue>, CliError> {
        let url = format!("{}{path}", self.api_url);
        if self.offline {
            return Err(offline_error(&url));
        }
        let mut res = self
            .agent
            .post(&url)
            .header("content-type", "application/json")
            .send(body.to_string())
            .map_err(|e| unreachable_api(&url, &e))?;
        let status = res.status().as_u16();
        let text = res
            .body_mut()
            .read_to_string()
            .map_err(|e| unreachable_api(&url, &e))?;
        let envelope: Envelope = serde_json::from_str(&text).map_err(|_| {
            CliError::network(format!("{url} answered HTTP {status} without JSON"))
                .hint("check --api-url; it must be a meeting.mobayilo.com deployment")
        })?;
        if let (true, Some(data)) = (envelope.success, envelope.data) {
            return Ok(data);
        }
        let error = envelope.error.unwrap_or_default();
        let code = error.code.as_deref().unwrap_or("upstream_error");
        let message = error
            .message
            .as_deref()
            .unwrap_or("the API refused the call");
        let api = meet_tools::ApiError::new(status, "upstream_error", message);
        Err(CliError {
            code: code.to_owned(),
            ..CliError::from(api)
        })
    }
}

/// The `/api/v1` envelope; `data` kept as sent (field order).
#[derive(Deserialize)]
struct Envelope {
    success: bool,
    data: Option<Box<RawValue>>,
    error: Option<EnvelopeError>,
}

#[derive(Default, Deserialize)]
struct EnvelopeError {
    code: Option<String>,
    message: Option<String>,
}

fn offline_error(url: &str) -> CliError {
    CliError::network(format!("--offline is set, so {url} was not called"))
        .hint("drop --offline to allow this network call")
}

fn unreachable_api(url: &str, err: &ureq::Error) -> CliError {
    CliError::network(format!("cannot reach {url}: {err}"))
        .hint("check the network, or --api-url; retry later")
}

#[async_trait(?Send)]
impl Host for NativeHost {
    fn now(&self) -> Timestamp {
        // Whole seconds, like the Worker: agents do not need milliseconds.
        let now = Timestamp::now();
        Timestamp::from_second(now.as_second()).unwrap_or(now)
    }

    fn origin(&self) -> String {
        self.api_url.clone()
    }

    /// Share links live in the production store; the CLI creates them
    /// through the API ([`NativeHost::post_api`]), never locally.
    async fn kv_get(&self, _key: &str) -> Result<Option<String>, HostError> {
        Err(HostError::Storage)
    }

    async fn kv_put(&self, _key: &str, _value: &str) -> Result<(), HostError> {
        Err(HostError::Storage)
    }

    async fn fetch_cached(&self, url: &str, _ttl_seconds: u32) -> Result<String, HostError> {
        if self.offline {
            return Err(HostError::Upstream);
        }
        let mut res = self
            .agent
            .get(url)
            .call()
            .map_err(|_| HostError::Upstream)?;
        if !res.status().is_success() {
            return Err(HostError::Upstream);
        }
        res.body_mut()
            .read_to_string()
            .map_err(|_| HostError::Upstream)
    }
}
