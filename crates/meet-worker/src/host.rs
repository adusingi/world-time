//! What the routes need from the platform: clock, KV, cached HTTP, rate limit.
//!
//! The Worker implements [`Host`] over the Workers runtime (`glue.rs`); tests
//! use an in-memory host. Implementations log the detail of a failure
//! themselves and return an opaque [`HostError`], so details never reach a
//! response.

use async_trait::async_trait;
use meet_core::jiff::Timestamp;

/// A platform failure. The detail was already logged by the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostError {
    /// The KV store failed.
    Storage,
    /// An upstream HTTP service failed or sent a non-2xx status.
    Upstream,
}

/// The platform services one request may use. Single-threaded, like a Worker.
#[async_trait(?Send)]
pub trait Host {
    /// The current instant.
    fn now(&self) -> Timestamp;

    /// The public origin of this request, for example `https://meeting.mobayilo.com`.
    fn origin(&self) -> String;

    /// Read a short-link value from the `SHARE_LINKS` KV namespace.
    async fn kv_get(&self, key: &str) -> Result<Option<String>, HostError>;

    /// Write a short-link value to the `SHARE_LINKS` KV namespace (no expiry).
    async fn kv_put(&self, key: &str, value: &str) -> Result<(), HostError>;

    /// `GET` a URL and return its body as text, served from the edge cache
    /// when a copy younger than `ttl_seconds` exists.
    async fn fetch_cached(&self, url: &str, ttl_seconds: u32) -> Result<String, HostError>;

    /// Count one API call for `key`; false when the caller is over the limit.
    async fn rate_limit(&self, key: &str) -> Result<bool, HostError>;
}

#[cfg(test)]
pub(crate) mod memory {
    //! An in-memory [`Host`] for tests.

    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;

    use super::{Host, HostError, Timestamp, async_trait};

    /// KV in a map, canned HTTP bodies, a fixed clock, a call budget.
    #[derive(Default)]
    pub struct MemoryHost {
        pub kv: RefCell<HashMap<String, String>>,
        pub http: HashMap<String, String>,
        pub fetched: RefCell<Vec<String>>,
        pub calls_left: Cell<Option<u32>>,
        pub broken_kv: bool,
    }

    #[async_trait(?Send)]
    impl Host for MemoryHost {
        fn now(&self) -> Timestamp {
            "2026-12-07T00:00:00Z"
                .parse()
                .unwrap_or(Timestamp::UNIX_EPOCH)
        }

        fn origin(&self) -> String {
            "https://meeting.example".into()
        }

        async fn kv_get(&self, key: &str) -> Result<Option<String>, HostError> {
            if self.broken_kv {
                return Err(HostError::Storage);
            }
            Ok(self.kv.borrow().get(key).cloned())
        }

        async fn kv_put(&self, key: &str, value: &str) -> Result<(), HostError> {
            if self.broken_kv {
                return Err(HostError::Storage);
            }
            self.kv.borrow_mut().insert(key.into(), value.into());
            Ok(())
        }

        async fn fetch_cached(&self, url: &str, _ttl: u32) -> Result<String, HostError> {
            self.fetched.borrow_mut().push(url.into());
            self.http.get(url).cloned().ok_or(HostError::Upstream)
        }

        async fn rate_limit(&self, _key: &str) -> Result<bool, HostError> {
            match self.calls_left.get() {
                None => Ok(true),
                Some(0) => Ok(false),
                Some(n) => {
                    self.calls_left.set(Some(n - 1));
                    Ok(true)
                }
            }
        }
    }
}
