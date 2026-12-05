//! Top-level routing: Worker routes first, everything else to static assets.
//!
//! The wrangler config sends only `/api/*`, `/geo`, `/s/*`, `/mcp`, `/utcp`,
//! `/llms.txt`, `/.well-known/agent-card.json` and
//! `/.well-known/mcp-registry-auth` to the Worker before assets (`run_worker_first`); other paths reach it only when no
//! asset matches, and then go back to the assets for the SPA fallback.

use crate::host::Host;
use crate::http::{Method, Reply, Request, Response};
use crate::legacy;
use crate::{agents, api, mcp, mcp_registry};

/// Decide what to do with `req`.
pub async fn handle(host: &dyn Host, req: &Request) -> Reply {
    let path = req.url.path();
    if path == api::PREFIX || path.starts_with("/api/v1/") {
        return Reply::Respond(api::handle(host, req).await);
    }
    if path == agents::MCP_PATH {
        return Reply::Respond(mcp::handle(host, req).await);
    }
    if let Some(res) = agents::document(host, req) {
        return Reply::Respond(res);
    }
    if let Some(res) = mcp_registry::auth(host, req) {
        return Reply::Respond(res);
    }
    let res = match path {
        "/geo" => only(req, Method::Get).unwrap_or_else(|| legacy::geo(req)),
        "/api/share" => match only(req, Method::Post) {
            Some(res) => res,
            None => legacy::api_share(host, req).await,
        },
        _ => match short_id(path) {
            Some(id) => match only(req, Method::Get) {
                Some(res) => res,
                None => legacy::short_redirect(host, req, id).await,
            },
            None => return Reply::Assets,
        },
    };
    Reply::Respond(res)
}

/// `Some(405)` unless the request uses `method`.
fn only(req: &Request, method: Method) -> Option<Response> {
    (req.method != method).then(|| Response::empty(405).header("allow", method.as_str()))
}

/// The `:id` of `/s/:id` (one non-empty path segment).
fn short_id(path: &str) -> Option<&str> {
    path.strip_prefix("/s/")
        .filter(|id| !id.is_empty() && !id.contains('/'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::memory::MemoryHost;

    fn reply(method: Method, path: &str) -> Reply {
        let url = format!("https://meeting.example{path}").parse().unwrap();
        pollster::block_on(handle(&MemoryHost::default(), &Request::new(method, url)))
    }

    fn status(r: &Reply) -> Option<u16> {
        match r {
            Reply::Respond(res) => Some(res.status),
            Reply::Assets => None,
        }
    }

    #[test]
    fn routes() {
        assert_eq!(status(&reply(Method::Get, "/geo")), Some(200));
        assert_eq!(status(&reply(Method::Post, "/geo")), Some(405));
        assert_eq!(status(&reply(Method::Post, "/api/share")), Some(400));
        assert_eq!(status(&reply(Method::Get, "/api/share")), Some(405));
        assert_eq!(status(&reply(Method::Get, "/s/abcdefg")), Some(302));
        assert_eq!(status(&reply(Method::Get, "/api/v1")), Some(404));
        assert_eq!(
            status(&reply(Method::Get, "/api/v1/time?tz=UTC")),
            Some(200)
        );
        assert_eq!(status(&reply(Method::Get, "/mcp")), Some(405));
        assert_eq!(status(&reply(Method::Post, "/mcp")), Some(400));
        for doc in ["/utcp", "/llms.txt", "/.well-known/agent-card.json"] {
            assert_eq!(status(&reply(Method::Get, doc)), Some(200), "{doc}");
        }
        // No MCP_REGISTRY_AUTH in the test host: 404, not the SPA.
        assert_eq!(
            status(&reply(Method::Get, "/.well-known/mcp-registry-auth")),
            Some(404)
        );
        for asset in [
            "/",
            "/index.html",
            "/s/",
            "/s/a/b",
            "/geo/",
            "/api/other",
            "/planner/deep/link",
            "/agents",
            "/mcp/",
            "/.well-known/other",
        ] {
            assert_eq!(reply(Method::Get, asset), Reply::Assets, "{asset}");
        }
    }
}
