//! An in-memory [`Host`] for the tool tests.

use std::cell::RefCell;
use std::collections::HashMap;

use async_trait::async_trait;
use meet_core::jiff::Timestamp;

use crate::host::{Host, HostError};

/// KV in a map, canned HTTP bodies and a fixed clock (2026-12-07T00:00:00Z).
#[derive(Default)]
pub struct MemoryHost {
    pub kv: RefCell<HashMap<String, String>>,
    pub http: HashMap<String, String>,
    pub fetched: RefCell<Vec<String>>,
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
}
