//! Short share links (`/s/<id>`): the id is derived from the `m` value.
//!
//! Byte-identical to the old Pages Function `functions/_lib/shortLinks.js`
//! (deleted in ticket 05; `git show 0d60289:functions/_lib/shortLinks.js`): SHA-256 of the value's
//! UTF-8 bytes, read as a big-endian integer, written in base62 least
//! significant digit first. A fresh id is the first 7 characters; when that id
//! already holds a different value, the store tries 8, 9, … up to 16.

use sha2::{Digest, Sha256};

/// Longest `m` value a short link stores (a 30-city link is about 2 KB).
pub const MAX_SHARE_VALUE_LEN: usize = 4096;
/// Length of a fresh short-link id.
pub const SHORT_ID_LEN: usize = 7;
/// Longest short-link id (the id grows one character per collision).
pub const SHORT_ID_MAX_LEN: usize = 16;
/// Shortest id the `/s/<id>` route accepts.
pub const SHORT_ID_MIN_LEN: usize = 6;

const BASE62: &[u8; 62] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// The full 16-character id hash of a share value. Every candidate id is a
/// prefix of it, see [`short_link_ids`].
#[must_use]
pub fn short_link_hash(value: &str) -> String {
    let mut n: [u8; 32] = Sha256::digest(value.as_bytes()).into();
    let mut out = String::with_capacity(SHORT_ID_MAX_LEN);
    for _ in 0..SHORT_ID_MAX_LEN {
        out.push(char::from(BASE62[usize::from(div_rem_62(&mut n))]));
    }
    out
}

/// The ids to try, in order, when storing `value`: 7 characters first, then
/// one more character per collision with a different stored value, up to 16.
#[must_use]
pub fn short_link_ids(value: &str) -> Vec<String> {
    let hash = short_link_hash(value);
    (SHORT_ID_LEN..=SHORT_ID_MAX_LEN)
        .map(|len| hash[..len].to_owned())
        .collect()
}

/// True when `value` may be stored as a short link: 1 to 4096 characters of
/// the `m` wire-format alphabet.
///
/// The alphabet is everything [`encode_share_value`](crate::encode_share_value)
/// can write: `A-Z a-z 0-9 % . _ ~ -` and also `! * ' ( )`, which
/// `encodeURIComponent` leaves unescaped. The JS check forgot those five, so
/// it refused names such as "Côte d'Ivoire"; this check accepts them.
#[must_use]
pub fn is_valid_share_value(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_SHARE_VALUE_LEN
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"%._~-!*'()".contains(&b))
}

/// True when `id` looks like a short-link id: 6 to 16 base62 characters.
#[must_use]
pub fn is_valid_short_id(id: &str) -> bool {
    (SHORT_ID_MIN_LEN..=SHORT_ID_MAX_LEN).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Divide the big-endian integer `n` by 62 in place; return the remainder.
fn div_rem_62(n: &mut [u8; 32]) -> u8 {
    let mut rem: u16 = 0;
    for byte in n.iter_mut() {
        let acc = rem << 8 | u16::from(*byte);
        // acc < 62 * 256, so the quotient fits in a byte.
        *byte = u8::try_from(acc / 62).unwrap_or(u8::MAX);
        rem = acc % 62;
    }
    u8::try_from(rem).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_prefixes_of_the_hash() {
        let ids = short_link_ids("a");
        assert_eq!(ids.len(), 10);
        assert_eq!(ids[0].len(), SHORT_ID_LEN);
        assert_eq!(ids[9], short_link_hash("a"));
        assert!(ids.iter().all(|id| is_valid_short_id(id)));
    }

    #[test]
    fn validation() {
        assert!(is_valid_share_value("A_B_UTC_1_2"));
        assert!(is_valid_share_value("C%C3%B4te%20d'Ivoire"));
        assert!(!is_valid_share_value(""));
        assert!(!is_valid_share_value("bad value"));
        assert!(!is_valid_share_value(&"x".repeat(4097)));
        assert!(!is_valid_short_id("abc12"));
        assert!(!is_valid_short_id("abc-123"));
    }
}
