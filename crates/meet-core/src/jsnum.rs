//! The JavaScript number <-> string rules the share-link wire format depends on.
//!
//! The TS code writes coordinates with `` `${n}` `` (Number::toString), reads
//! them back with `Number(s)` and keys cities with `n.toFixed(2)`. Old links
//! must parse to the same cities, so these follow the ECMAScript spec, not
//! Rust's own formatting.

/// `Number.prototype.toString()` for any `f64`.
pub(crate) fn to_js_string(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if x == 0.0 {
        return "0".into(); // also for -0
    }
    let abs = x.abs();
    if (1e-6..1e21).contains(&abs) {
        // Rust's Display is the shortest round-trip form, without an exponent.
        return format!("{x}");
    }
    // Exponent form: Rust gives "1.5e-7" / "1.5e21", JS "1.5e-7" / "1.5e+21".
    let s = format!("{x:e}");
    match s.split_once('e') {
        Some((mantissa, exp)) if !exp.starts_with('-') => format!("{mantissa}e+{exp}"),
        _ => s,
    }
}

/// `Number.prototype.toFixed(2)`. JS rounds an exact tie away from zero
/// (0.125 -> "0.13"); Rust's `{:.2}` rounds it to even, so ties are handled here.
pub(crate) fn to_fixed_2(x: f64) -> String {
    if !x.is_finite() || x.abs() >= 1e21 {
        return to_js_string(x);
    }
    let abs = x.abs();
    // A double is exactly halfway between two cents only when it is an odd
    // multiple of 1/8 (k/200 with a power-of-two denominator). Scaling by 8 is exact.
    let scaled = abs * 8.0;
    let is_tie = scaled.fract() == 0.0 && (abs * 4.0).fract() != 0.0;
    let digits = if is_tie {
        format!("{:.2}", abs + 0.001)
    } else {
        format!("{abs:.2}")
    };
    // JS only adds the sign for x < 0, so -0 gives "0.00" but -0.001 gives "-0.00".
    if x < 0.0 {
        format!("-{digits}")
    } else {
        digits
    }
}

/// ECMAScript `Number(string)` (StringToNumber).
pub(crate) fn from_js_string(s: &str) -> f64 {
    let t = s.trim_matches(is_js_whitespace);
    if t.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [
        ("0x", 16),
        ("0X", 16),
        ("0o", 8),
        ("0O", 8),
        ("0b", 2),
        ("0B", 2),
    ] {
        if let Some(digits) = t.strip_prefix(prefix) {
            return parse_radix(digits, radix);
        }
    }
    let unsigned = t.strip_prefix(['+', '-']).unwrap_or(t);
    if unsigned == "Infinity" {
        return if t.starts_with('-') {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    if !is_decimal_literal(unsigned) {
        return f64::NAN;
    }
    t.parse().unwrap_or(f64::NAN)
}

fn parse_radix(digits: &str, radix: u32) -> f64 {
    if digits.is_empty() {
        return f64::NAN;
    }
    let mut n = 0.0_f64;
    for c in digits.chars() {
        match c.to_digit(radix) {
            Some(d) => n = n * f64::from(radix) + f64::from(d),
            None => return f64::NAN,
        }
    }
    n
}

/// `digits [. digits?] | . digits`, then an optional exponent.
fn is_decimal_literal(s: &str) -> bool {
    let (mantissa, exponent) = match s.find(['e', 'E']) {
        Some(i) => (&s[..i], Some(&s[i + 1..])),
        None => (s, None),
    };
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let all_digits = |p: &str| p.bytes().all(|b| b.is_ascii_digit());
    let mantissa_ok = all_digits(int) && all_digits(frac) && !(int.is_empty() && frac.is_empty());
    let exponent_ok = exponent.is_none_or(|e| {
        let e = e.strip_prefix(['+', '-']).unwrap_or(e);
        !e.is_empty() && all_digits(e)
    });
    mantissa_ok && exponent_ok
}

/// ECMAScript WhiteSpace and LineTerminator code points.
fn is_js_whitespace(c: char) -> bool {
    matches!(
        c,
        '\u{9}'..='\u{D}'
            | ' '
            | '\u{A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
            | '\u{FEFF}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_js_string_matches_ecmascript() {
        let cases = [
            (0.0, "0"),
            (-0.0, "0"),
            (13.4, "13.4"),
            (-0.13, "-0.13"),
            (1e-7, "1e-7"),
            (-1.5e-7, "-1.5e-7"),
            (0.000001, "0.000001"),
            (1e21, "1e+21"),
            (123_456_789_012_345_680_000.0, "123456789012345680000"),
            (27.717_245_000_000_002, "27.717245000000002"),
            (f64::NAN, "NaN"),
            (f64::NEG_INFINITY, "-Infinity"),
        ];
        for (x, want) in cases {
            assert_eq!(to_js_string(x), want, "{x:?}");
        }
    }

    #[test]
    fn to_fixed_2_rounds_ties_away_from_zero() {
        let cases = [
            (0.125, "0.13"),
            (-0.125, "-0.13"),
            (0.375, "0.38"),
            (2.675, "2.67"), // not a tie: 2.675 is 2.67499999… as a double
            (1.005, "1.00"),
            (-0.0, "0.00"),
            (-0.001, "-0.00"),
            (90.0, "90.00"),
        ];
        for (x, want) in cases {
            assert_eq!(to_fixed_2(x), want, "{x:?}");
        }
    }

    #[test]
    fn from_js_string_matches_ecmascript() {
        let cases = [
            ("", 0.0),
            ("  12\u{A0}", 12.0),
            ("0x10", 16.0),
            ("0b101", 5.0),
            ("1e1", 10.0),
            ("+5", 5.0),
            (".5", 0.5),
            ("5.", 5.0),
            ("-2.50", -2.5),
            ("-Infinity", f64::NEG_INFINITY),
        ];
        for (s, want) in cases {
            assert_eq!(from_js_string(s).to_bits(), want.to_bits(), "{s:?}");
        }
        for s in [
            "abc", ".", "e5", "1e", "-0x10", "inf", "NaN", "1_000", "%2012", "1e+",
        ] {
            assert!(from_js_string(s).is_nan(), "{s:?}");
        }
    }
}
