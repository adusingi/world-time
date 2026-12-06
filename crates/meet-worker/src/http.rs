//! Plain HTTP request and response values, free of the Workers runtime.
//!
//! The glue (`glue.rs`) converts a `worker::Request` into a [`Request`] and a
//! [`Reply`] back into a `worker::Response`, so every route is testable with
//! `cargo test` on the host.

use serde::Serialize;
use url::Url;

/// Largest request body the API and MCP routes accept (256 KiB). Parsing
/// JSON costs CPU (about 6 ms per MiB in a Worker), and the Free plan allows
/// 10 ms per request; the largest real request is far smaller.
pub const MAX_BODY_BYTES: usize = 256 * 1024;

/// The HTTP methods the Worker routes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// `GET`
    Get,
    /// `HEAD`: the router answers it like `GET`, without the body.
    Head,
    /// `POST`
    Post,
    /// `OPTIONS` (CORS preflight)
    Options,
    /// Anything else.
    Other,
}

impl Method {
    /// Parse a method name (case-sensitive, as HTTP defines it).
    #[must_use]
    pub fn parse(name: &str) -> Self {
        match name {
            "GET" => Self::Get,
            "HEAD" => Self::Head,
            "POST" => Self::Post,
            "OPTIONS" => Self::Options,
            _ => Self::Other,
        }
    }

    /// The method name, for the `Allow` header and OpenAPI.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Head => "HEAD",
            Self::Post => "POST",
            Self::Options => "OPTIONS",
            Self::Other => "OTHER",
        }
    }

    /// The `Allow` header value of a route that takes this method: a `GET`
    /// route also answers `HEAD`.
    #[must_use]
    pub fn allow(self) -> &'static str {
        match self {
            Self::Get => "GET, HEAD",
            other => other.as_str(),
        }
    }
}

/// Edge geolocation of the client (`request.cf`), as raw strings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Geo {
    /// City name, for example "Paris".
    pub city: Option<String>,
    /// ISO 3166-1 alpha-2 country code, for example "FR".
    pub country: Option<String>,
    /// IANA time zone, for example "Europe/Paris".
    pub timezone: Option<String>,
    /// Latitude as Cloudflare sends it (a decimal string).
    pub latitude: Option<String>,
    /// Longitude as Cloudflare sends it (a decimal string).
    pub longitude: Option<String>,
}

/// An incoming request, reduced to what the routes need.
#[derive(Debug, Clone)]
pub struct Request {
    /// The method.
    pub method: Method,
    /// The full request URL.
    pub url: Url,
    /// The body; empty unless the method is `POST`.
    pub body: Vec<u8>,
    /// The client IP (`CF-Connecting-IP`), the rate-limit key.
    pub client_ip: Option<String>,
    /// Edge geolocation; `None` outside Cloudflare.
    pub geo: Option<Geo>,
    /// Request headers, names in lower case.
    pub headers: Vec<(String, String)>,
}

impl Request {
    /// A request with an empty body and no client data (tests and tools).
    #[must_use]
    pub fn new(method: Method, url: Url) -> Self {
        Self {
            method,
            url,
            body: Vec::new(),
            client_ip: None,
            geo: None,
            headers: Vec::new(),
        }
    }

    /// The value of header `name` (any case).
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Add a header (tests).
    #[must_use]
    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        self.headers
            .push((name.to_ascii_lowercase(), value.to_owned()));
        self
    }

    /// The first value of query parameter `name`.
    #[must_use]
    pub fn query(&self, name: &str) -> Option<String> {
        self.url
            .query_pairs()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.into_owned())
    }

    /// Every value of query parameter `name`, in order.
    #[must_use]
    pub fn query_all(&self, name: &str) -> Vec<String> {
        self.url
            .query_pairs()
            .filter(|(k, _)| k == name)
            .map(|(_, v)| v.into_owned())
            .collect()
    }
}

/// A response the Worker builds itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    /// HTTP status code.
    pub status: u16,
    /// Header names (lower case) and values, in order.
    pub headers: Vec<(&'static str, String)>,
    /// The body bytes.
    pub body: Vec<u8>,
}

impl Response {
    /// A response with no headers and an empty body.
    #[must_use]
    pub fn empty(status: u16) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    /// A JSON response with `content-type: application/json`.
    #[must_use]
    pub fn json<T: Serialize>(status: u16, value: &T) -> Self {
        // Serializing our own types cannot fail; fall back to `null` anyway.
        let body = serde_json::to_vec(value).unwrap_or_else(|_| b"null".to_vec());
        Self::empty(status)
            .header("content-type", "application/json")
            .with_body(body)
    }

    /// Add a header.
    #[must_use]
    pub fn header(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.headers.push((name, value.into()));
        self
    }

    /// Replace the body.
    #[must_use]
    pub fn with_body(mut self, body: Vec<u8>) -> Self {
        self.body = body;
        self
    }

    /// The first value of header `name` (lower case).
    #[must_use]
    pub fn header_value(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| v.as_str())
    }
}

/// What the Worker does with a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// Send this response.
    Respond(Response),
    /// Not a Worker route: let the static assets (with SPA fallback) answer.
    Assets,
}
