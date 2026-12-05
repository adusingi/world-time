//! `/mcp`: the 2026-07-28 rules and the HTTP transport.

use std::cell::Cell;

use serde_json::json;

use super::tests::{find_args, modern, post, send};
use super::*;
use crate::host::memory::MemoryHost;

#[test]
fn modern_requests() {
    let host = MemoryHost::default();
    let (status, v, _) = send(&host, modern("server/discover", json!({})));
    assert_eq!(status, 200);
    let r = &v["result"];
    assert_eq!(r["resultType"], "complete");
    assert_eq!(r["supportedVersions"][0], MODERN_VERSION);
    assert_eq!(
        (r["ttlMs"].as_u64(), r["cacheScope"].as_str()),
        (Some(3_600_000), Some("public"))
    );
    assert_eq!(
        r["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "meeting-mobayilo"
    );

    let (_, v, _) = send(&host, modern("tools/list", json!({})));
    assert_eq!(
        v["result"]["tools"][4]["annotations"]["readOnlyHint"],
        false
    );
    assert_eq!(v["result"]["cacheScope"], "public");

    let call = json!({ "name": "find_meeting_times", "arguments": find_args() });
    let (status, v, _) = send(&host, modern("tools/call", call.clone()));
    assert_eq!(
        (status, &v["result"]["resultType"]),
        (200, &json!("complete"))
    );
    assert_eq!(
        v["result"]["structuredContent"]["candidates_evaluated"],
        5 * 96 - 1
    );

    // Header rules.
    let no_name = Request {
        headers: vec![],
        ..modern("tools/call", call.clone())
    }
    .with_header("MCP-Protocol-Version", MODERN_VERSION)
    .with_header("Mcp-Method", "tools/call");
    let (status, v, _) = send(&host, no_name);
    assert_eq!((status, &v["error"]["code"]), (400, &json!(-32020)));
    let encoded = Request {
        headers: vec![],
        ..modern("tools/call", call)
    }
    .with_header("MCP-Protocol-Version", MODERN_VERSION)
    .with_header("Mcp-Method", "tools/call")
    .with_header("Mcp-Name", "=?base64?ZmluZF9tZWV0aW5nX3RpbWVz?=");
    assert_eq!(send(&host, encoded).0, 200);
    let wrong_method = Request {
        headers: vec![],
        ..modern("tools/list", json!({}))
    }
    .with_header("MCP-Protocol-Version", MODERN_VERSION)
    .with_header("Mcp-Method", "ping");
    assert_eq!(send(&host, wrong_method).1["error"]["code"], -32020);

    // Unknown method: 404; unknown tool: 400; bad version: 400 + supported.
    let (status, v, _) = send(&host, modern("resources/list", json!({})));
    assert_eq!((status, &v["error"]["code"]), (404, &json!(-32601)));
    let (status, v, _) = send(&host, modern("tools/call", json!({ "name": "nope" })));
    assert_eq!((status, &v["error"]["code"]), (400, &json!(-32602)));
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2030-01-01","io.modelcontextprotocol/clientCapabilities":{}}}}"#;
    let (status, v, _) = send(
        &host,
        post(body).with_header("MCP-Protocol-Version", "2030-01-01"),
    );
    assert_eq!((status, &v["error"]["code"]), (400, &json!(-32022)));
    assert_eq!(v["error"]["data"]["requested"], "2030-01-01");
    assert_eq!(v["error"]["data"]["supported"], json!(PROTOCOL_VERSIONS));
    // Modern header without _meta, and an unknown header version.
    let plain = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
    let (status, v, _) = send(
        &host,
        post(plain).with_header("MCP-Protocol-Version", MODERN_VERSION),
    );
    assert_eq!((status, &v["error"]["code"]), (400, &json!(-32602)));
    let (status, v, _) = send(
        &host,
        post(plain).with_header("MCP-Protocol-Version", "1999-01-01"),
    );
    assert_eq!((status, &v["error"]["code"]), (400, &json!(-32022)));
    // initialize does not exist in the modern era.
    assert_eq!(send(&host, modern("initialize", json!({}))).0, 404);
}

#[test]
fn transport_rules() {
    let host = MemoryHost::default();
    let url: Url = "https://meeting.example/mcp".parse().unwrap();
    for method in [Method::Get, Method::Other] {
        let (status, _, res) = send(&host, Request::new(method, url.clone()));
        assert_eq!(
            (status, res.header_value("allow")),
            (405, Some("POST, OPTIONS"))
        );
    }
    let ping = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
    let (status, v, _) = send(
        &host,
        post(ping).with_header("Origin", "https://evil.example"),
    );
    assert_eq!((status, &v["error"]["code"]), (403, &json!(-32600)));
    for ok in [
        "https://meeting.example",
        "http://localhost:6274",
        "http://127.0.0.1:8787",
    ] {
        let (status, _, res) = send(&host, post(ping).with_header("Origin", ok));
        assert_eq!(
            (status, res.header_value("access-control-allow-origin")),
            (200, Some(ok))
        );
    }
    let preflight =
        Request::new(Method::Options, url).with_header("Origin", "http://localhost:6274");
    assert_eq!(send(&host, preflight).0, 204);
    let big = post(&" ".repeat(MAX_BODY_BYTES + 1));
    assert_eq!(send(&host, big).0, 413);

    let limited = MemoryHost {
        calls_left: Cell::new(Some(1)),
        ..MemoryHost::default()
    };
    assert_eq!(send(&limited, post(ping)).0, 200);
    let (status, v, res) = send(&limited, post(ping));
    assert_eq!((status, &v["error"]["code"]), (429, &json!(-32000)));
    assert_eq!(res.header_value("retry-after"), Some("60"));
}
