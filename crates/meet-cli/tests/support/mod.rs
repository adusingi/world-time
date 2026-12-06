//! Shared by the process tests: run `meet` with no network, and run a
//! registry tool directly, as the Worker's REST route does. Each test file
//! uses a part of it.

#![allow(dead_code)]

use assert_cmd::Command;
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

/// `meet`, with `MEET_API_URL` on a closed local port: a test that reached
/// the network by mistake fails instead of calling production.
pub fn meet() -> Command {
    let mut cmd = Command::cargo_bin("meet").unwrap();
    cmd.env("MEET_API_URL", "http://127.0.0.1:9")
        .env_remove("NO_COLOR");
    cmd
}

/// Run `meet args… --json`; (exit code, stdout JSON, stderr JSON).
pub fn json(args: &[&str], stdin: Option<&str>) -> (i32, Value, Value) {
    let mut cmd = meet();
    cmd.args(args).arg("--json");
    if let Some(input) = stdin {
        cmd.write_stdin(input);
    }
    let out = cmd.output().unwrap();
    let parse = |b: &[u8]| serde_json::from_slice(b).unwrap_or(Value::Null);
    (
        out.status.code().unwrap_or(-1),
        parse(&out.stdout),
        parse(&out.stderr),
    )
}
