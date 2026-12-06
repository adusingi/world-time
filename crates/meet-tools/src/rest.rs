//! The REST vocabulary a tool definition needs: the HTTP method of its
//! binding and the query string of a `GET` call.

/// HTTP methods. Tools bind to `GET` or `POST`; the Worker routes on all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// `GET`
    Get,
    /// `HEAD`: the Worker answers it like `GET`, without the body.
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

/// The decoded query parameters of a `GET` call, in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    pairs: Vec<(String, String)>,
}

impl Query {
    /// Parse a query string (`a=1&b=2`, without the `?`), form-urlencoded.
    #[must_use]
    pub fn parse(query: &str) -> Self {
        let pairs = url::form_urlencoded::parse(query.as_bytes())
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
        Self { pairs }
    }

    /// The first value of parameter `name`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<String> {
        self.pairs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
    }

    /// Every value of parameter `name`, in order.
    #[must_use]
    pub fn all(&self, name: &str) -> Vec<String> {
        self.pairs
            .iter()
            .filter(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_decodes_and_keeps_order() {
        let q = Query::parse("tz=Asia%2FTokyo&x=1&tz=S%C3%A3o+Paulo");
        assert_eq!(q.get("tz").as_deref(), Some("Asia/Tokyo"));
        assert_eq!(q.all("tz"), ["Asia/Tokyo", "São Paulo"]);
        assert_eq!(q.get("nope"), None);
        assert_eq!(Method::parse("HEAD").allow(), "HEAD");
        assert_eq!(Method::Get.allow(), "GET, HEAD");
    }
}
