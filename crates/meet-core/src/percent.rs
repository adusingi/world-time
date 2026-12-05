//! `encodeURIComponent` / `decodeURIComponent`, as the share-link format uses them.

/// `encodeURIComponent(s)` with `_` and `~` escaped as well, so those two
/// characters only ever appear as share-link separators.
pub(crate) fn encode_field(s: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        // encodeURIComponent's unreserved set, minus "_" and "~".
        if b.is_ascii_alphanumeric() || b"-.!*'()".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push('%');
            out.push(char::from(HEX[usize::from(b >> 4)]));
            out.push(char::from(HEX[usize::from(b & 0xF)]));
        }
    }
    out
}

/// `decodeURIComponent(s)`, or `None` where JavaScript throws a `URIError`
/// (a `%` without two hex digits, or bytes that are not valid UTF-8).
pub(crate) fn decode_component(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hi = hex_value(*bytes.get(i + 1)?)?;
            let lo = hex_value(*bytes.get(i + 2)?)?;
            out.push(hi << 4 | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn hex_value(b: u8) -> Option<u8> {
    char::from(b)
        .to_digit(16)
        .and_then(|d| u8::try_from(d).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_like_encode_uri_component_plus_separators() {
        assert_eq!(encode_field("America/New_York"), "America%2FNew%5FYork");
        assert_eq!(encode_field("a~b c"), "a%7Eb%20c");
        assert_eq!(
            encode_field("Côte d'Ivoire!*()"),
            "C%C3%B4te%20d'Ivoire!*()"
        );
        assert_eq!(encode_field("🏙"), "%F0%9F%8F%99");
    }

    #[test]
    fn decodes_or_fails_like_decode_uri_component() {
        assert_eq!(decode_component("S%C3%A3o+x%5f").as_deref(), Some("São+x_"));
        assert_eq!(decode_component("%00").as_deref(), Some("\0"));
        for bad in ["%", "%Z1", "%C3", "%C3A", "%80", "%ED%A0%80", "%C0%AF"] {
            assert_eq!(decode_component(bad), None, "{bad}");
        }
    }
}
