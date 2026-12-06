//! What a tool needs from the platform: a clock, the short-link store and
//! cached HTTP.
//!
//! Implementations log the detail of a failure themselves and return an
//! opaque [`HostError`], so details never reach a caller.

use async_trait::async_trait;
use meet_core::jiff::Timestamp;

/// A platform failure. The detail was already logged by the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostError {
    /// The short-link store failed.
    Storage,
    /// An upstream HTTP service failed or sent a non-2xx status.
    Upstream,
}

/// The platform services one tool call may use. Single-threaded, like a Worker.
#[async_trait(?Send)]
pub trait Host {
    /// The current instant.
    fn now(&self) -> Timestamp;

    /// The public origin of the planner, for example `https://meeting.mobayilo.com`.
    fn origin(&self) -> String;

    /// Read a short-link value from the store (the `SHARE_LINKS` KV namespace).
    async fn kv_get(&self, key: &str) -> Result<Option<String>, HostError>;

    /// Write a short-link value to the store (no expiry).
    async fn kv_put(&self, key: &str, value: &str) -> Result<(), HostError>;

    /// `GET` a URL and return its body as text, served from a cache when a
    /// copy younger than `ttl_seconds` exists.
    async fn fetch_cached(&self, url: &str, ttl_seconds: u32) -> Result<String, HostError>;
}
