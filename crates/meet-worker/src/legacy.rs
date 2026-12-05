//! The three routes ported from the Pages Functions, with their old shapes:
//! `GET /geo`, `POST /api/share` and `GET /s/:id`. No envelope, no CORS.

use meet_core::is_valid_share_value;
use serde::Serialize;
use serde_json::Value;

use crate::host::Host;
use crate::http::{Geo, Request, Response};
use crate::shortlinks::{resolve_link, save_link};

/// `GET /geo`: the visitor's approximate location from edge geolocation.
/// Any field may be null.
#[must_use]
pub fn geo(req: &Request) -> Response {
    #[derive(Serialize)]
    struct Body {
        city: Option<String>,
        country: Option<String>,
        timezone: Option<String>,
        latitude: Option<f64>,
        longitude: Option<f64>,
    }
    let geo = req.geo.clone().unwrap_or_default();
    let Geo {
        city,
        country,
        timezone,
        latitude,
        longitude,
    } = geo;
    let body = Body {
        city: non_empty(city),
        country: non_empty(country),
        timezone: non_empty(timezone),
        latitude: number(latitude),
        longitude: number(longitude),
    };
    Response::json(200, &body).header("cache-control", "no-store")
}

/// JS `cf.x || null`: an empty string is null.
fn non_empty(v: Option<String>) -> Option<String> {
    v.filter(|s| !s.is_empty())
}

/// JS `v == null || v === "" ? null : Number(v)`, and `JSON.stringify` turns
/// NaN into null.
fn number(v: Option<String>) -> Option<f64> {
    v.and_then(|s| s.trim().parse::<f64>().ok())
        .filter(|n| n.is_finite())
}

fn share_json(status: u16, body: &Value) -> Response {
    Response::json(status, body).header("cache-control", "no-store")
}

/// `POST /api/share`: `{ "m": "<value>" }` → `{ "id", "path" }`, or 400 `{ "error" }`.
pub async fn api_share(host: &dyn Host, req: &Request) -> Response {
    let Ok(body) = serde_json::from_slice::<Value>(&req.body) else {
        let error = "Body must be JSON: {\"m\": \"...\"}";
        return share_json(400, &serde_json::json!({ "error": error }));
    };
    let Some(value) = body
        .get("m")
        .and_then(Value::as_str)
        .filter(|m| is_valid_share_value(m))
    else {
        let error = "Field \"m\" is missing or not a meeting-link value";
        return share_json(400, &serde_json::json!({ "error": error }));
    };
    match save_link(host, value).await {
        Ok(id) => share_json(
            200,
            &serde_json::json!({ "id": id, "path": format!("/s/{id}") }),
        ),
        Err(_) => share_json(
            500,
            &serde_json::json!({ "error": "Could not save the link" }),
        ),
    }
}

/// `GET /s/:id`: 302 to `/?m=<value>`, or to `/` for an unknown id.
pub async fn short_redirect(host: &dyn Host, req: &Request, id: &str) -> Response {
    // A KV failure is treated like an unknown id: the visitor lands on the app.
    let value = resolve_link(host, id).await.ok().flatten();
    let target = match &value {
        Some(v) => req.url.join(&format!("/?m={v}")),
        None => req.url.join("/"),
    };
    let location = target.map_or_else(|_| "/".to_owned(), String::from);
    let cache = if value.is_some() {
        "public, max-age=86400"
    } else {
        "no-store"
    };
    Response::empty(302)
        .header("location", location)
        .header("cache-control", cache)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::memory::MemoryHost;
    use crate::http::Method;
    use pollster::block_on;

    fn post(body: &str) -> Request {
        let url = "https://meeting.example/api/share".parse().unwrap();
        Request {
            body: body.as_bytes().to_vec(),
            ..Request::new(Method::Post, url)
        }
    }

    fn text(res: &Response) -> &str {
        std::str::from_utf8(&res.body).unwrap()
    }

    #[test]
    fn geo_matches_the_js_shape() {
        let mut req = Request::new(Method::Get, "https://x.example/geo".parse().unwrap());
        assert_eq!(
            text(&geo(&req)),
            r#"{"city":null,"country":null,"timezone":null,"latitude":null,"longitude":null}"#
        );
        req.geo = Some(Geo {
            city: Some("Paris".into()),
            country: Some("FR".into()),
            timezone: Some("Europe/Paris".into()),
            latitude: Some("48.85660".into()),
            longitude: Some(String::new()),
        });
        let res = geo(&req);
        assert_eq!(
            text(&res),
            r#"{"city":"Paris","country":"FR","timezone":"Europe/Paris","latitude":48.8566,"longitude":null}"#
        );
        assert_eq!(res.header_value("cache-control"), Some("no-store"));
        assert_eq!(res.header_value("content-type"), Some("application/json"));
    }

    #[test]
    fn share_round_trip_and_errors() {
        let host = MemoryHost::default();
        let value = "Tokyo_Japan_Asia%2FTokyo_35.6895_139.6917";
        let res = block_on(api_share(&host, &post(&format!(r#"{{"m":"{value}"}}"#))));
        assert_eq!(res.status, 200);
        assert_eq!(text(&res), r#"{"id":"gSABXdW","path":"/s/gSABXdW"}"#);

        let bad_json = block_on(api_share(&host, &post("nope")));
        assert_eq!(bad_json.status, 400);
        assert_eq!(
            text(&bad_json),
            r#"{"error":"Body must be JSON: {\"m\": \"...\"}"}"#
        );
        for body in ["null", "[]", r#"{"m":1}"#, r#"{"m":"a b"}"#, r#"{"m":""}"#] {
            let res = block_on(api_share(&host, &post(body)));
            assert_eq!(res.status, 400, "{body}");
            assert!(text(&res).contains("Field \\\"m\\\" is missing"), "{body}");
        }

        let get = |path: &str| {
            let req = Request::new(
                Method::Get,
                format!("https://meeting.example{path}").parse().unwrap(),
            );
            block_on(short_redirect(&host, &req, path.trim_start_matches("/s/")))
        };
        let hit = get("/s/gSABXdW");
        assert_eq!(hit.status, 302);
        assert_eq!(
            hit.header_value("location"),
            Some(format!("https://meeting.example/?m={value}").as_str())
        );
        assert_eq!(
            hit.header_value("cache-control"),
            Some("public, max-age=86400")
        );
        for miss in ["/s/zzzzzzz", "/s/bad!id"] {
            let res = get(miss);
            assert_eq!(
                res.header_value("location"),
                Some("https://meeting.example/")
            );
            assert_eq!(res.header_value("cache-control"), Some("no-store"));
        }
    }

    #[test]
    fn kv_failure_is_a_500_without_detail() {
        let host = MemoryHost {
            broken_kv: true,
            ..MemoryHost::default()
        };
        let res = block_on(api_share(&host, &post(r#"{"m":"A_B_UTC_1_2"}"#)));
        assert_eq!(res.status, 500);
        assert_eq!(text(&res), r#"{"error":"Could not save the link"}"#);
    }
}
