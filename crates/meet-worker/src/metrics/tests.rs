//! Metrics: the data point, and the calls that write one.

use std::cell::Cell;

use serde_json::{Value, json};

use super::*;
use crate::host::memory::MemoryHost;
use crate::http::{Geo, Method, Reply};
use crate::mcp::MODERN_VERSION;

fn req() -> Request {
    let url = "https://meeting.example/api/v1/time?tz=UTC"
        .parse()
        .unwrap();
    Request {
        client_ip: Some("203.0.113.9".into()),
        geo: Some(Geo {
            country: Some("JP".into()),
            city: Some("Tokyo".into()),
            ..Geo::default()
        }),
        ..Request::new(Method::Get, url)
    }
}

#[test]
fn the_point_has_the_documented_fields_and_nothing_personal() {
    let usage = Usage {
        interface: Interface::Mcp,
        tool: "convert_time",
        outcome: "ok",
        client: Some(("claude-code\u{0}\n".into(), "2.1.0".into())),
    };
    let p = data_point(&usage, 12.4, &req());
    assert_eq!(p.index, "convert_time");
    assert_eq!(
        p.blobs,
        [
            "mcp",
            "convert_time",
            "ok",
            "<50ms",
            "JP",
            "claude-code",
            "2.1.0"
        ]
    );
    assert_eq!(p.doubles, [12.0]);
    let all = format!("{p:?}");
    assert!(!all.contains("203.0.113.9") && !all.contains("Tokyo"));
}

#[test]
fn utcp_is_told_apart_by_its_header() {
    assert_eq!(Interface::of_rest_call(&req()), Interface::Rest);
    let utcp = req().with_header("X-Meeting-Client", "utcp");
    assert_eq!(Interface::of_rest_call(&utcp), Interface::Utcp);
    let other = req().with_header("X-Meeting-Client", "something");
    assert_eq!(Interface::of_rest_call(&other), Interface::Rest);
}

#[test]
fn buckets_countries_and_long_client_names() {
    let b: Vec<_> = [0.0, 49.9, 50.0, 199.0, 200.0, 999.0, 1000.0]
        .into_iter()
        .map(latency_bucket)
        .collect();
    assert_eq!(
        b,
        [
            "<50ms", "<50ms", "50-200ms", "50-200ms", "200ms-1s", "200ms-1s", ">1s"
        ]
    );
    let mut r = req();
    r.geo = Some(Geo {
        country: Some("<script>".into()),
        ..Geo::default()
    });
    let usage = Usage {
        interface: Interface::Rest,
        tool: "unknown",
        outcome: "not_found",
        client: Some(("x".repeat(500), String::new())),
    };
    let p = data_point(&usage, 0.0, &r);
    assert_eq!(p.blobs[4], "");
    assert_eq!(p.blobs[5].len(), MAX_CLIENT_FIELD);
    r.geo = None;
    assert_eq!(data_point(&usage, 0.0, &r).blobs[4], "");
}

// ── Wiring: every interface writes one point per call, through the Host ──

fn host() -> MemoryHost {
    MemoryHost {
        clock_step_ms: 30.0,
        ..MemoryHost::default()
    }
}

fn call(host: &MemoryHost, req: Request) -> u16 {
    match pollster::block_on(crate::router::handle(host, &req)) {
        Reply::Respond(res) => res.status,
        Reply::Assets => 0,
    }
}

fn req_to(method: Method, path: &str) -> Request {
    Request {
        url: format!("https://meeting.example{path}").parse().unwrap(),
        method,
        ..req()
    }
}

fn post(path: &str, body: &Value) -> Request {
    Request {
        body: body.to_string().into_bytes(),
        ..req_to(Method::Post, path)
    }
}

/// `(interface, tool, outcome, client name)` of every recorded point.
fn recorded(host: &MemoryHost) -> Vec<[String; 4]> {
    host.recorded
        .borrow()
        .iter()
        .map(|p| {
            assert_eq!(p.blobs.len(), 7);
            assert_eq!(p.index, p.blobs[1]);
            [0, 1, 2, 5].map(|i| p.blobs[i].clone())
        })
        .collect()
}

fn row(interface: &str, tool: &str, outcome: &str, client: &str) -> [String; 4] {
    [interface, tool, outcome, client].map(str::to_owned)
}

#[test]
fn rest_and_utcp_calls_are_recorded() {
    let host = host();
    assert_eq!(call(&host, req_to(Method::Get, "/api/v1/time?tz=UTC")), 200);
    let utcp = req_to(Method::Get, "/api/v1/time?tz=Mars").with_header(UTCP_HEADER, "utcp");
    assert_eq!(call(&host, utcp), 400);
    assert_eq!(call(&host, req_to(Method::Get, "/api/v1/share-links")), 405);
    // Not tool calls: a preflight, the OpenAPI document, an unknown route.
    call(&host, req_to(Method::Options, "/api/v1/time"));
    call(&host, req_to(Method::Get, "/api/v1/openapi.json"));
    call(&host, req_to(Method::Get, "/api/v1/nope"));
    assert_eq!(
        recorded(&host),
        [
            row("rest", "get_current_time", "ok", ""),
            row("utcp", "get_current_time", "unknown_time_zone", ""),
            row("rest", "create_share_link", "method_not_allowed", ""),
        ]
    );
    let first = &host.recorded.borrow()[0];
    assert_eq!((first.doubles[0], first.blobs[3].as_str()), (30.0, "<50ms"));
    assert_eq!(first.blobs[4], "JP");
}

#[test]
fn rate_limited_calls_are_recorded() {
    let host = MemoryHost {
        calls_left: Cell::new(Some(0)),
        ..host()
    };
    assert_eq!(call(&host, req_to(Method::Get, "/api/v1/time?tz=UTC")), 429);
    let ping = json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" });
    assert_eq!(call(&host, post("/mcp", &ping)), 429);
    assert_eq!(
        recorded(&host),
        [
            row("rest", "get_current_time", "rate_limited", ""),
            row("mcp", "unknown", "rate_limited", ""),
        ]
    );
}

#[test]
fn mcp_initialize_and_tool_calls_are_recorded() {
    let host = host();
    let init = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-11-25", "capabilities": {},
        "clientInfo": { "name": "claude-ai", "version": "0.1.0" } } });
    assert_eq!(call(&host, post("/mcp", &init)), 200);
    // Legacy tools/call: no clientInfo in the request.
    let legacy = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call",
        "params": { "name": "get_current_time", "arguments": { "tzs": ["UTC"] } } });
    assert_eq!(call(&host, post("/mcp", &legacy)), 200);
    // Modern tools/call: clientInfo in _meta; a tool error is an isError result.
    let modern = json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {
        "name": "get_current_time", "arguments": { "tzs": ["Mars"] },
        "_meta": {
            "io.modelcontextprotocol/protocolVersion": MODERN_VERSION,
            "io.modelcontextprotocol/clientCapabilities": {},
            "io.modelcontextprotocol/clientInfo": { "name": "cursor", "version": "3.0" } } } });
    let modern_req = post("/mcp", &modern)
        .with_header("MCP-Protocol-Version", MODERN_VERSION)
        .with_header("Mcp-Method", "tools/call")
        .with_header("Mcp-Name", "get_current_time");
    assert_eq!(call(&host, modern_req), 200);
    // An unknown tool is a JSON-RPC error; its name is not stored.
    let unknown = json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call",
        "params": { "name": "made-up name", "arguments": {} } });
    call(&host, post("/mcp", &unknown));
    // Other methods are not recorded.
    for method in ["tools/list", "ping"] {
        let msg = json!({ "jsonrpc": "2.0", "id": 5, "method": method });
        call(&host, post("/mcp", &msg));
    }
    assert_eq!(
        recorded(&host),
        [
            row("mcp", "initialize", "ok", "claude-ai"),
            row("mcp", "get_current_time", "ok", ""),
            row("mcp", "get_current_time", "unknown_time_zone", "cursor"),
            row("mcp", "unknown", "invalid_params", ""),
        ]
    );
    assert_eq!(host.recorded.borrow()[2].blobs[6], "3.0");
}
