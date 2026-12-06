//! The Workers runtime glue (wasm32 only): convert requests and responses,
//! and implement [`Host`] over KV, the Cache API, `fetch` and the rate limiter.
//! Kept small on purpose; the logic lives in plain, tested modules.

use async_trait::async_trait;
use meet_core::jiff::Timestamp;
use worker::js_sys::{self, Reflect};
use worker::wasm_bindgen::JsValue;
use worker::{
    AnalyticsEngineDataPointBuilder, Cache, Context, Env, Fetch, Headers, ResponseBuilder,
    console_error, event,
};

use crate::host::{Host, HostError, ToolHost};
use crate::http::{self, Geo, Method, Reply};
use crate::metrics::DataPoint;
use crate::router;

/// KV namespace of short links (same namespace as the old Pages project).
const KV_BINDING: &str = "SHARE_LINKS";
/// Rate Limiting binding for `/api/v1`.
const RATE_LIMIT_BINDING: &str = "API_RATE_LIMITER";
/// Static assets binding (`dist/`).
const ASSETS_BINDING: &str = "ASSETS";
/// Workers Analytics Engine dataset of usage data points.
const USAGE_BINDING: &str = "USAGE";

#[event(fetch)]
async fn fetch(
    mut req: worker::Request,
    env: Env,
    ctx: Context,
) -> worker::Result<worker::Response> {
    let url = req.url()?;
    let method = Method::parse(req.method().as_ref());
    // Only the API and MCP routes read a body; asset requests keep theirs intact.
    let body =
        if method == Method::Post && (url.path().starts_with("/api/") || url.path() == "/mcp") {
            req.bytes().await?
        } else {
            Vec::new()
        };
    let plain = http::Request {
        method,
        body,
        client_ip: req.headers().get("cf-connecting-ip")?,
        geo: geo(&req),
        headers: req.headers().entries().collect(),
        url,
    };
    let host = WorkerHost {
        env: &env,
        ctx: &ctx,
        origin: plain.url.origin().ascii_serialization(),
    };
    match router::handle(&host, &plain).await {
        Reply::Respond(res) => to_worker(res),
        Reply::Assets => env.assets(ASSETS_BINDING)?.fetch_request(req).await,
    }
}

/// `request.cf` geolocation, read raw (strings) so `/geo` matches the JS port.
fn geo(req: &worker::Request) -> Option<Geo> {
    let cf = Reflect::get(req.inner(), &JsValue::from_str("cf")).ok()?;
    if !cf.is_object() {
        return None;
    }
    let field = |name: &str| -> Option<String> {
        let v = Reflect::get(&cf, &JsValue::from_str(name)).ok()?;
        v.as_string().or_else(|| v.as_f64().map(|n| n.to_string()))
    };
    Some(Geo {
        city: field("city"),
        country: field("country"),
        timezone: field("timezone"),
        latitude: field("latitude"),
        longitude: field("longitude"),
    })
}

fn to_worker(res: http::Response) -> worker::Result<worker::Response> {
    let headers = Headers::new();
    for (name, value) in &res.headers {
        headers.set(name, value)?;
    }
    let builder = ResponseBuilder::new()
        .with_status(res.status)
        .with_headers(headers);
    // 204 and 302 must have a null body, not an empty one.
    Ok(if res.body.is_empty() {
        builder.empty()
    } else {
        builder.fixed(res.body)
    })
}

struct WorkerHost<'a> {
    env: &'a Env,
    ctx: &'a Context,
    origin: String,
}

/// Log the detail of a platform failure and return the opaque error.
fn fail(kind: HostError, what: &str, err: &dyn std::fmt::Display) -> HostError {
    console_error!("{what}: {err}");
    kind
}

#[async_trait(?Send)]
impl ToolHost for WorkerHost<'_> {
    fn now(&self) -> Timestamp {
        // Whole seconds: agents do not need milliseconds. ms since 1970 fit in i64.
        #[allow(clippy::cast_possible_truncation)]
        let ms = js_sys::Date::now() as i64;
        Timestamp::from_second(ms.div_euclid(1000)).unwrap_or(Timestamp::UNIX_EPOCH)
    }

    fn origin(&self) -> String {
        self.origin.clone()
    }

    async fn kv_get(&self, key: &str) -> Result<Option<String>, HostError> {
        let kv = self
            .env
            .kv(KV_BINDING)
            .map_err(|e| fail(HostError::Storage, "kv binding", &e))?;
        kv.get(key)
            .text()
            .await
            .map_err(|e| fail(HostError::Storage, "kv get", &e))
    }

    async fn kv_put(&self, key: &str, value: &str) -> Result<(), HostError> {
        let kv = self
            .env
            .kv(KV_BINDING)
            .map_err(|e| fail(HostError::Storage, "kv binding", &e))?;
        kv.put(key, value)
            .map_err(|e| fail(HostError::Storage, "kv put", &e))?
            .execute()
            .await
            .map_err(|e| fail(HostError::Storage, "kv put", &e))
    }

    async fn fetch_cached(&self, url: &str, ttl_seconds: u32) -> Result<String, HostError> {
        let cache = Cache::default();
        if let Ok(Some(mut hit)) = cache.get(url, false).await {
            if let Ok(text) = hit.text().await {
                return Ok(text);
            }
        }
        let parsed = url
            .parse()
            .map_err(|e| fail(HostError::Upstream, "url", &e))?;
        let mut res = Fetch::Url(parsed)
            .send()
            .await
            .map_err(|e| fail(HostError::Upstream, "fetch", &e))?;
        let status = res.status_code();
        if !(200..300).contains(&status) {
            return Err(fail(HostError::Upstream, "upstream status", &status));
        }
        let text = res
            .text()
            .await
            .map_err(|e| fail(HostError::Upstream, "upstream body", &e))?;
        // Store a copy after responding; a cache failure only costs a refetch.
        let copy = ResponseBuilder::new()
            .with_header("content-type", "application/json")
            .and_then(|b| b.with_header("cache-control", &format!("public, max-age={ttl_seconds}")))
            .map(|b| b.fixed(text.clone().into_bytes()));
        if let Ok(copy) = copy {
            let key = url.to_owned();
            self.ctx.wait_until(async move {
                if let Err(e) = cache.put(key.as_str(), copy).await {
                    console_error!("cache put: {e}");
                }
            });
        }
        Ok(text)
    }
}

#[async_trait(?Send)]
impl Host for WorkerHost<'_> {
    async fn rate_limit(&self, key: &str) -> Result<bool, HostError> {
        let limiter = self
            .env
            .rate_limiter(RATE_LIMIT_BINDING)
            .map_err(|e| fail(HostError::Storage, "rate limiter binding", &e))?;
        let outcome = limiter
            .limit(key.to_owned())
            .await
            .map_err(|e| fail(HostError::Storage, "rate limiter", &e))?;
        Ok(outcome.success)
    }

    fn clock_ms(&self) -> f64 {
        js_sys::Date::now()
    }

    fn record(&self, point: &DataPoint) {
        // writeDataPoint is synchronous and does not wait for the write. A
        // missing binding or a refused point costs a log line, never the call.
        let written = self.env.analytics_engine(USAGE_BINDING).and_then(|ds| {
            AnalyticsEngineDataPointBuilder::new()
                .indexes([point.index.as_str()])
                .blobs(point.blobs.iter().map(String::as_str))
                .doubles(point.doubles.iter().copied())
                .write_to(&ds)
        });
        if let Err(e) = written {
            console_error!("usage data point: {e}");
        }
    }

    fn var(&self, name: &str) -> Option<String> {
        // A secret and a plain variable are both strings in the runtime.
        self.env
            .secret(name)
            .map(|s| s.to_string())
            .or_else(|_| self.env.var(name).map(|v| v.to_string()))
            .ok()
            .filter(|v| !v.is_empty())
    }
}
