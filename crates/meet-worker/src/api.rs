//! `/api/v1`: the REST view of the tool registry.
//!
//! Every route is a registry tool (plus `openapi.json`). Responses use the
//! envelope, carry open CORS headers, and every call except a CORS preflight
//! counts against the rate limit. Every call to a tool route writes one
//! usage data point ([`crate::metrics`]); UTCP calls are told apart by the
//! header their call template sends.

use serde_json::Value;

use crate::error::{ApiError, IntoResponse, success};
use crate::host::Host;
use crate::http::{MAX_BODY_BYTES, Method, Request, Response};
use crate::metrics::{Interface, Timer, UTCP_HEADER, Usage};
use crate::openapi::openapi;
use crate::registry::{RestInput, TOOLS, ToolDef};

/// Path prefix of the versioned API.
pub const PREFIX: &str = "/api/v1";
/// Path of the OpenAPI document.
pub const OPENAPI_PATH: &str = "/api/v1/openapi.json";

/// Handle a request under [`PREFIX`].
pub async fn handle(host: &dyn Host, req: &Request) -> Response {
    let timer = Timer::start(host);
    let (outcome, res) = match dispatch(host, req).await {
        Ok(res) => ("ok", res),
        Err(err) => (err.code, err.into_response()),
    };
    // One data point per tool call: preflights and the OpenAPI document are not calls.
    let tool = route(req.url.path());
    if let (Some(tool), false) = (tool, req.method == Method::Options) {
        let usage = Usage {
            interface: Interface::of_rest_call(req),
            tool: tool.name,
            outcome: if res.status == 405 {
                "method_not_allowed"
            } else {
                outcome
            },
            client: None,
        };
        timer.record(host, req, &usage);
    }
    res.header("access-control-allow-origin", "*")
}

async fn dispatch(host: &dyn Host, req: &Request) -> Result<Response, ApiError> {
    if req.method == Method::Options {
        return Ok(preflight());
    }
    let key = req.client_ip.as_deref().unwrap_or("anonymous");
    // A rate-limiter failure lets the call through (the host logged it).
    if !host.rate_limit(key).await.unwrap_or(true) {
        return Err(ApiError::rate_limited());
    }
    let path = req.url.path();
    if path == OPENAPI_PATH {
        if req.method != Method::Get {
            return Ok(not_allowed(Method::Get));
        }
        let doc = openapi(&host.origin());
        return Ok(Response::json(200, &doc).header("cache-control", "public, max-age=3600"));
    }
    let tool = route(path).ok_or_else(|| ApiError::not_found(path))?;
    if req.method != tool.rest.method {
        return Ok(not_allowed(tool.rest.method));
    }
    let input = tool_input(tool, req)?;
    let data = tool.call(host, input).await?;
    Ok(success(data).header("cache-control", "no-store"))
}

/// The tool whose REST path is `path`.
#[must_use]
pub fn route(path: &str) -> Option<&'static ToolDef> {
    TOOLS.iter().find(|t| t.rest.path == path)
}

fn tool_input(tool: &ToolDef, req: &Request) -> Result<Value, ApiError> {
    match tool.rest.input {
        RestInput::Query { build, .. } => build(&req.query()),
        RestInput::JsonBody => {
            if req.body.len() > MAX_BODY_BYTES {
                return Err(ApiError::too_large(MAX_BODY_BYTES));
            }
            serde_json::from_slice(&req.body).map_err(|e| ApiError::invalid_json(&e))
        }
    }
}

fn not_allowed(allowed: Method) -> Response {
    ApiError::method_not_allowed(allowed.as_str())
        .into_response()
        .header("allow", format!("{}, OPTIONS", allowed.allow()))
}

fn preflight() -> Response {
    Response::empty(204)
        .header("access-control-allow-methods", "GET, POST, OPTIONS")
        .header(
            "access-control-allow-headers",
            format!("Content-Type, {UTCP_HEADER}"),
        )
        .header("access-control-max-age", "86400")
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use serde_json::{Value, json};

    use super::*;
    use crate::host::memory::MemoryHost;

    fn send(
        host: &MemoryHost,
        method: Method,
        path_and_query: &str,
        body: &str,
    ) -> (u16, Value, Response) {
        let url = format!("https://meeting.example{path_and_query}")
            .parse()
            .unwrap();
        let req = Request {
            body: body.as_bytes().to_vec(),
            client_ip: Some("203.0.113.9".into()),
            ..Request::new(method, url)
        };
        let res = pollster::block_on(handle(host, &req));
        let json = serde_json::from_slice(&res.body).unwrap_or(Value::Null);
        (res.status, json, res)
    }

    #[test]
    fn every_tool_route_answers_in_the_envelope() {
        let host = MemoryHost::default();
        let body = r#"{"participants":[{"tz":"Asia/Tokyo"}],"window":{"start":"2026-12-07T00:00:00Z","end":"2026-12-07T02:00:00Z"},"duration_minutes":60}"#;
        let (status, v, res) = send(&host, Method::Post, "/api/v1/meeting-times", body);
        assert_eq!((status, &v["success"]), (200, &json!(true)));
        assert_eq!(v["data"]["slots"][0]["start"], "2026-12-07T00:00:00Z");
        // Fields keep their struct order (start before end), envelope first.
        let text = String::from_utf8_lossy(&res.body);
        assert!(text.starts_with(r#"{"success":true,"data":{"slots":[{"start":"#));
        assert_eq!(res.header_value("access-control-allow-origin"), Some("*"));
        assert_eq!(res.header_value("cache-control"), Some("no-store"));

        let (status, v, _) = send(
            &host,
            Method::Get,
            "/api/v1/convert?from=UTC&to=Asia/Tokyo&at=2026-12-07T00:00",
            "",
        );
        assert_eq!(
            (status, &v["data"]["to"][0]["local_time"]),
            (200, &json!("2026-12-07T09:00:00+09:00"))
        );
        let (status, v, _) = send(&host, Method::Get, "/api/v1/time?tz=Europe/Paris", "");
        assert_eq!(
            (status, &v["data"]["times"][0]["abbreviation"]),
            (200, &json!("CET"))
        );
        let share = r#"{"cities":[{"id":"t","city":"Tokyo","country":"Japan","tz":"Asia/Tokyo","lat":35.6895,"lng":139.6917}]}"#;
        let (status, v, _) = send(&host, Method::Post, "/api/v1/share-links", share);
        assert_eq!((status, &v["data"]["id"]), (200, &json!("gSABXdW")));
    }

    #[test]
    fn errors_are_enveloped_with_codes() {
        let host = MemoryHost::default();
        let cases = [
            (
                Method::Post,
                "/api/v1/meeting-times",
                "{",
                400,
                "invalid_json",
            ),
            (
                Method::Post,
                "/api/v1/meeting-times",
                "",
                400,
                "invalid_json",
            ),
            (
                Method::Post,
                "/api/v1/meeting-times",
                "{}",
                400,
                "invalid_request",
            ),
            (
                Method::Get,
                "/api/v1/meeting-times",
                "",
                405,
                "method_not_allowed",
            ),
            (
                Method::Get,
                "/api/v1/convert?from=Mars&to=UTC&at=2026-01-01T00:00",
                "",
                400,
                "unknown_time_zone",
            ),
            (
                Method::Get,
                "/api/v1/cities?q=x",
                "",
                400,
                "invalid_request",
            ),
            (Method::Get, "/api/v1/nope", "", 404, "not_found"),
            (
                Method::Post,
                "/api/v1/openapi.json",
                "",
                405,
                "method_not_allowed",
            ),
        ];
        for (method, path, body, want_status, want_code) in cases {
            let (status, v, res) = send(&host, method, path, body);
            assert_eq!(
                (status, v["error"]["code"].as_str()),
                (want_status, Some(want_code)),
                "{path}"
            );
            assert_eq!(v["success"], false);
            assert!(v.get("data").is_none());
            assert_eq!(res.header_value("access-control-allow-origin"), Some("*"));
        }
        let (_, _, res) = send(&host, Method::Get, "/api/v1/share-links", "");
        assert_eq!(res.header_value("allow"), Some("POST, OPTIONS"));
        let big = format!("[{}]", "0,".repeat(MAX_BODY_BYTES));
        let (status, v, _) = send(&host, Method::Post, "/api/v1/share-links", &big);
        assert_eq!(
            (status, v["error"]["code"].as_str()),
            (413, Some("payload_too_large"))
        );
    }

    #[test]
    fn preflight_and_rate_limit() {
        let host = MemoryHost {
            calls_left: Cell::new(Some(1)),
            ..MemoryHost::default()
        };
        let (status, _, res) = send(&host, Method::Options, "/api/v1/meeting-times", "");
        assert_eq!(status, 204);
        assert_eq!(
            res.header_value("access-control-allow-methods"),
            Some("GET, POST, OPTIONS")
        );
        let (status, _, _) = send(&host, Method::Get, "/api/v1/time?tz=UTC", "");
        assert_eq!(status, 200);
        let (status, v, res) = send(&host, Method::Get, "/api/v1/time?tz=UTC", "");
        assert_eq!(
            (status, v["error"]["code"].as_str()),
            (429, Some("rate_limited"))
        );
        assert_eq!(res.header_value("retry-after"), Some("60"));
    }

    #[test]
    fn openapi_is_served() {
        let host = MemoryHost::default();
        let (status, v, res) = send(&host, Method::Get, OPENAPI_PATH, "");
        assert_eq!((status, v["openapi"].as_str()), (200, Some("3.1.0")));
        assert_eq!(
            res.header_value("cache-control"),
            Some("public, max-age=3600")
        );
    }
}
