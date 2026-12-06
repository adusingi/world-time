//! The official MCP Registry: HTTP domain verification and `server.json`.
//!
//! Production uses DNS verification instead (a TXT record on mobayilo.com
//! grants `com.mobayilo/*`; see docs/RUNBOOK.md). This route stays as the
//! fallback: it answers 404 while the secret below is unset.
//!
//! `mcp-publisher login http --domain meeting.mobayilo.com` makes the
//! registry fetch `GET /.well-known/mcp-registry-auth` and check the public
//! key in it (one line, `v=MCPv1; k=ed25519; p=<base64 public key>`). That
//! proves control of the domain and grants the `com.mobayilo.meeting/*`
//! namespace. The owner keeps the private key; the Worker serves only the
//! public line, from the Worker variable or secret [`AUTH_VAR`]. Unset, the
//! route answers 404, so nothing is claimed by accident.
//!
//! The registry wants exactly `200` and `text/plain`: no redirect, no HTML.

use crate::host::Host;
use crate::http::{Method, Request, Response};

/// Path the registry fetches.
pub const AUTH_PATH: &str = "/.well-known/mcp-registry-auth";
/// Worker variable (or secret) holding the verification line.
pub const AUTH_VAR: &str = "MCP_REGISTRY_AUTH";
/// The registry reads at most this many bytes.
const MAX_BYTES: usize = 4096;

/// Answer [`AUTH_PATH`]; `None` for other paths.
#[must_use]
pub fn auth(host: &dyn Host, req: &Request) -> Option<Response> {
    if req.url.path() != AUTH_PATH {
        return None;
    }
    if req.method != Method::Get {
        return Some(Response::empty(405).header("allow", Method::Get.allow()));
    }
    let value = host
        .var(AUTH_VAR)
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty() && v.len() <= MAX_BYTES);
    Some(match value {
        Some(line) => Response::empty(200)
            .header("content-type", "text/plain; charset=utf-8")
            .header("cache-control", "no-store")
            .with_body(format!("{line}\n").into_bytes()),
        None => Response::empty(404)
            .header("content-type", "text/plain; charset=utf-8")
            .with_body(b"Not found\n".to_vec()),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::agents::{MCP_PATH, SERVICE_VERSION};
    use crate::host::memory::MemoryHost;

    fn get(host: &MemoryHost, method: Method, path: &str) -> Option<Response> {
        let url = format!("https://meeting.example{path}").parse().unwrap();
        auth(host, &Request::new(method, url))
    }

    const LINE: &str = "v=MCPv1; k=ed25519; p=MCowBQYDK2VwAyEAexample";

    #[test]
    fn serves_the_line_only_when_set() {
        let unset = MemoryHost::default();
        assert_eq!(get(&unset, Method::Get, AUTH_PATH).unwrap().status, 404);
        let empty = MemoryHost {
            vars: [(AUTH_VAR.into(), "  ".into())].into(),
            ..MemoryHost::default()
        };
        assert_eq!(get(&empty, Method::Get, AUTH_PATH).unwrap().status, 404);

        let set = MemoryHost {
            vars: [(AUTH_VAR.into(), format!("{LINE}\n"))].into(),
            ..MemoryHost::default()
        };
        let res = get(&set, Method::Get, AUTH_PATH).unwrap();
        assert_eq!(res.status, 200);
        assert_eq!(
            res.header_value("content-type"),
            Some("text/plain; charset=utf-8")
        );
        assert_eq!(res.body, format!("{LINE}\n").into_bytes());
        assert_eq!(get(&set, Method::Post, AUTH_PATH).unwrap().status, 405);
        assert!(get(&set, Method::Get, "/.well-known/other").is_none());
    }

    /// `server.json` (repo root) names this Worker's endpoint and version.
    /// The schema itself is checked by `scripts/registry/validate-server-json.mjs`.
    #[test]
    fn server_json_matches_the_worker() {
        let doc: Value = serde_json::from_str(include_str!("../../../server.json")).unwrap();
        assert_eq!(doc["name"], "com.mobayilo/meeting");
        assert_eq!(doc["version"], SERVICE_VERSION);
        let remote = &doc["remotes"][0];
        assert_eq!(remote["type"], "streamable-http");
        assert_eq!(
            remote["url"],
            format!("https://meeting.mobayilo.com{MCP_PATH}")
        );
        assert!(doc["description"].as_str().unwrap().len() <= 100);
    }
}
