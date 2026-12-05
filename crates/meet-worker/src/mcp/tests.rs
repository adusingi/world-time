//! The JSON-RPC layer of `/mcp`, both eras.

use serde_json::{Value, json};

use super::*;
use crate::host::memory::MemoryHost;

pub(super) fn send(host: &MemoryHost, req: Request) -> (u16, Value, Response) {
    let res = pollster::block_on(handle(host, &req));
    let v = serde_json::from_slice(&res.body).unwrap_or(Value::Null);
    (res.status, v, res)
}

pub(super) fn post(body: &str) -> Request {
    let url = "https://meeting.example/mcp".parse().unwrap();
    Request {
        body: body.as_bytes().to_vec(),
        client_ip: Some("203.0.113.9".into()),
        ..Request::new(Method::Post, url)
    }
}

fn legacy(body: Value) -> (u16, Value) {
    let (status, v, _) = send(&MemoryHost::default(), post(&body.to_string()));
    (status, v)
}

/// A modern request with matching headers.
pub(super) fn modern(method: &str, mut params: Value) -> Request {
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": MODERN_VERSION,
        "io.modelcontextprotocol/clientCapabilities": {},
    });
    let name = params["name"].as_str().map(str::to_owned);
    let body = json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params });
    let mut req = post(&body.to_string())
        .with_header("MCP-Protocol-Version", MODERN_VERSION)
        .with_header("Mcp-Method", method);
    if let Some(name) = name {
        req = req.with_header("Mcp-Name", &name);
    }
    req
}

pub(super) fn find_args() -> Value {
    json!({
        "participants": [{ "tz": "Asia/Tokyo" }, { "tz": "Europe/Paris" }, { "tz": "America/New_York" }],
        "window": { "start": "2026-12-07T00:00:00Z", "end": "2026-12-12T00:00:00Z" },
        "duration_minutes": 30, "max_results": 2
    })
}

#[test]
fn legacy_handshake_and_tools() {
    let (status, v) = legacy(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "t", "version": "1" } } }));
    assert_eq!(status, 200);
    assert_eq!(v["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(v["result"]["capabilities"]["tools"]["listChanged"], false);
    assert_eq!(v["result"]["serverInfo"]["name"], "meeting-mobayilo");
    assert!(
        v["result"]["instructions"]
            .as_str()
            .unwrap()
            .contains("search_cities")
    );
    let (_, v) = legacy(
        json!({ "jsonrpc": "2.0", "id": 2, "method": "initialize", "params": { "protocolVersion": "2099-01-01" } }),
    );
    assert_eq!(v["result"]["protocolVersion"], "2025-11-25");

    let (status, _, res) = send(
        &MemoryHost::default(),
        post(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#),
    );
    assert_eq!((status, res.body.is_empty()), (202, true));

    let (_, v) = legacy(json!({ "jsonrpc": "2.0", "id": "p", "method": "ping" }));
    assert_eq!((&v["id"], &v["result"]), (&json!("p"), &json!({})));

    let (_, v) = legacy(json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list" }));
    let tools = v["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), crate::registry::TOOLS.len());
    assert_eq!(tools[0]["inputSchema"]["type"], "object");
    assert_eq!(tools[0]["annotations"]["readOnlyHint"], true);
    assert!(v["result"].get("resultType").is_none());

    let (status, v) = legacy(json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call",
        "params": { "name": "find_meeting_times", "arguments": find_args() } }));
    assert_eq!(status, 200);
    let r = &v["result"];
    assert_eq!(
        r["structuredContent"]["slots"].as_array().map(Vec::len),
        Some(2)
    );
    let text: Value = serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(text, r["structuredContent"]);
    assert!(r.get("isError").is_none());
}

#[test]
fn tool_errors_are_results_and_protocol_errors_are_errors() {
    // Bad input: a tool execution error the model can fix.
    let (status, v) = legacy(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "find_meeting_times", "arguments": { "participants": [{ "tz": "Tokyo" }] } } }));
    assert_eq!((status, &v["result"]["isError"]), (200, &json!(true)));
    assert!(
        v["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .starts_with("invalid_request: ")
    );
    let mut big = find_args();
    big["participants"] = json!((0..100).map(|_| json!({ "tz": "UTC" })).collect::<Vec<_>>());
    big["window"]["end"] = json!("2027-01-07T00:00:00Z");
    big["step_minutes"] = json!(5);
    let (_, v) = legacy(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "find_meeting_times", "arguments": big } }));
    let text = v["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.starts_with("request_too_large: "), "{text}");
    assert!(text.contains("step_minutes"), "{text}");

    let cases = [
        (
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "nope" } }),
            -32602,
            200,
        ),
        (
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {} }),
            -32602,
            200,
        ),
        (
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "search_cities", "arguments": [] } }),
            -32602,
            200,
        ),
        (
            json!({ "jsonrpc": "2.0", "id": 1, "method": "resources/list" }),
            -32601,
            200,
        ),
        (
            json!({ "jsonrpc": "1.0", "id": 1, "method": "ping" }),
            -32600,
            400,
        ),
        (
            json!({ "jsonrpc": "2.0", "id": null, "method": "ping" }),
            -32600,
            400,
        ),
        (
            json!([{ "jsonrpc": "2.0", "id": 1, "method": "ping" }]),
            -32600,
            400,
        ),
    ];
    for (body, code, want_status) in cases {
        let (status, v) = legacy(body.clone());
        assert_eq!(
            (status, &v["error"]["code"]),
            (want_status, &json!(code)),
            "{body}"
        );
    }
    let (_, v) = legacy(
        json!({ "jsonrpc": "2.0", "id": 9, "method": "tools/call", "params": { "name": "nope" } }),
    );
    assert_eq!(v["id"], 9);
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("Unknown tool: nope. Tools: find_meeting_times")
    );
    let (status, v, _) = send(&MemoryHost::default(), post("{"));
    assert_eq!(
        (status, &v["error"]["code"], &v["id"]),
        (400, &json!(-32700), &Value::Null)
    );
}
