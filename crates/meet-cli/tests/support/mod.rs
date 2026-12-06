//! Run a registry tool directly, as the Worker's REST route does.

use async_trait::async_trait;
use meet_core::jiff::Timestamp;
use meet_tools::{Host, HostError};
use serde_json::Value;

/// A host with no storage and no network (enough for pure tools).
struct Bare;

#[async_trait(?Send)]
impl Host for Bare {
    fn now(&self) -> Timestamp {
        Timestamp::UNIX_EPOCH
    }
    fn origin(&self) -> String {
        "https://meeting.example".into()
    }
    async fn kv_get(&self, _: &str) -> Result<Option<String>, HostError> {
        Err(HostError::Storage)
    }
    async fn kv_put(&self, _: &str, _: &str) -> Result<(), HostError> {
        Err(HostError::Storage)
    }
    async fn fetch_cached(&self, _: &str, _: u32) -> Result<String, HostError> {
        Err(HostError::Upstream)
    }
}

/// The tool's output JSON text, exactly as the API puts it in `data`.
pub fn call(name: &str, input: Value) -> String {
    let def = meet_tools::tool(name).unwrap();
    let raw = pollster::block_on(def.call(&Bare, input)).unwrap();
    raw.get().to_owned()
}

/// `text` pretty-printed without reordering keys.
pub fn pretty(text: &str) -> String {
    let mut out = Vec::new();
    let mut de = serde_json::Deserializer::from_str(text);
    let mut ser = serde_json::Serializer::pretty(&mut out);
    serde_transcode::transcode(&mut de, &mut ser).unwrap();
    String::from_utf8(out).unwrap()
}
