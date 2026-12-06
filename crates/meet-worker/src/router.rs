//! Top-level routing: Worker routes first, everything else to static assets.
//!
//! The wrangler config sends only `/api/*`, `/geo`, `/s/*`, `/mcp`, `/utcp`,
//! `/llms.txt`, `/.well-known/agent-card.json` and
//! `/.well-known/mcp-registry-auth` to the Worker before assets (`run_worker_first`).
//! Because that list exists (static routing), the assets answer every other
//! path themselves and never invoke the Worker: a missing file such as
//! `/favicon.png` gets the SPA's `index.html` (200, `text/html`). So every
//! file that clients ask for by convention must exist in `public/`
//! (`/favicon.ico`, tested below). Should another path reach the Worker, it
//! goes back to the assets.
//!
//! `HEAD` is `GET` without a body on every Worker route (RFC 9110, 9.3.2):
//! link unfurlers check `/s/:id` with `HEAD` before they fetch it.

use crate::host::Host;
use crate::http::{Method, Reply, Request, Response};
use crate::legacy;
use crate::{agents, api, mcp, mcp_registry};

/// Decide what to do with `req`.
pub async fn handle(host: &dyn Host, req: &Request) -> Reply {
    if req.method != Method::Head {
        return route(host, req).await;
    }
    let get = Request {
        method: Method::Get,
        ..req.clone()
    };
    match route(host, &get).await {
        Reply::Respond(res) => Reply::Respond(res.with_body(Vec::new())),
        Reply::Assets => Reply::Assets,
    }
}

async fn route(host: &dyn Host, req: &Request) -> Reply {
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

/// `Some(405)` unless the request uses `method` (a `GET` route also answers `HEAD`).
fn only(req: &Request, method: Method) -> Option<Response> {
    (req.method != method).then(|| Response::empty(405).header("allow", method.allow()))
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

    /// Browsers, crawlers and link unfurlers fetch `/favicon.ico` whatever
    /// the page links; without the file the SPA fallback answers with HTML.
    #[test]
    fn favicon_ico_is_a_real_icon() {
        let ico = include_bytes!("../../../public/favicon.ico");
        assert_eq!(&ico[..4], [0, 0, 1, 0], "ICO header");
        assert!(ico[4] >= 1, "at least one image");
        assert_eq!(reply(Method::Get, "/favicon.ico"), Reply::Assets);
    }

    fn response(r: Reply) -> Response {
        match r {
            Reply::Respond(res) => res,
            Reply::Assets => Response::empty(0),
        }
    }

    #[test]
    fn head_is_get_without_a_body() {
        let host = MemoryHost::default();
        let value = "Tokyo_Japan_Asia%2FTokyo_35.6895_139.6917";
        host.kv.borrow_mut().insert("gSABXdW".into(), value.into());
        let send = |method, path: &str| {
            let url = format!("https://meeting.example{path}").parse().unwrap();
            response(pollster::block_on(handle(
                &host,
                &Request::new(method, url),
            )))
        };
        let paths = [
            "/s/gSABXdW",
            "/s/zzzzzzz",
            "/geo",
            "/utcp",
            "/api/v1/time?tz=UTC",
        ];
        for path in paths {
            let (get, head) = (send(Method::Get, path), send(Method::Head, path));
            assert!(!get.body.is_empty() || get.status == 302, "{path}");
            assert!(head.body.is_empty(), "{path}");
            assert_eq!((head.status, &head.headers), (get.status, &get.headers));
        }
        let hit = send(Method::Head, "/s/gSABXdW");
        assert_eq!(hit.status, 302);
        assert_eq!(
            hit.header_value("location"),
            Some(format!("https://meeting.example/?m={value}").as_str())
        );
        let not_allowed = send(Method::Post, "/s/gSABXdW");
        assert_eq!(not_allowed.header_value("allow"), Some("GET, HEAD"));
        assert_eq!(send(Method::Head, "/mcp").status, 405);
        assert_eq!(reply(Method::Head, "/planner"), Reply::Assets);
    }
}
