//! The scan of a numeric literal in a hand-written lexer: radix prefixes, `_` separators, the
//! fraction, the exponent, hex floats and the suffix, as the facts of a [`NumberSpec`].
//!
//! concept: number-literal-scan
//! what: Extent of an integer or floating-point literal from its first byte, read with the language's radix prefixes, dot rule, exponent and suffix.
//! tools: none

/// The facts of a language's numeric literals.
pub struct NumberSpec {
    /// Prefix letters after `0` whose digits are hex digits (`x`).
    pub hex: &'static [u8],
    /// Prefix letters after `0` whose digits are decimal digits (`b`, `o`).
    pub other_radix: &'static [u8],
    /// A hex literal may have a fraction and a `p` exponent.
    pub hex_float: bool,
    /// Bytes that may follow the `.` of a fraction although they start a name (`e`, `f`: `1.e5`).
    pub dot_follow: &'static [u8],
    /// A byte that starts a name: `1.name` is a field or method, not a fraction.
    pub name_start: fn(u8) -> bool,
    /// A byte of the suffix.
    pub suffix: fn(u8) -> bool,
    /// The most bytes of a suffix.
    pub suffix_max: usize,
}

/// The end of the literal that starts at `i`, and whether it is a floating-point literal.
pub fn scan_number(b: &[u8], i: usize, s: &NumberSpec) -> (usize, bool) {
    let at = |k: usize| b.get(k).copied().unwrap_or(0);
    let digits = |mut k: usize, ok: fn(u8) -> bool| {
        while ok(at(k)) || at(k) == b'_' {
            k += 1;
        }
        k
    };
    let dec: fn(u8) -> bool = |c| c.is_ascii_digit();
    let hex: fn(u8) -> bool = |c| c.is_ascii_hexdigit();
    let mut k = i;
    let mut float = false;
    if at(k) == b'0' && s.hex.contains(&at(k + 1)) {
        k = digits(k + 2, hex);
        if s.hex_float {
            if at(k) == b'.' && (at(k + 1).is_ascii_hexdigit() || matches!(at(k + 1), b'p' | b'P'))
            {
                k = digits(k + 1, hex);
                float = true;
            }
            if matches!(at(k), b'p' | b'P') {
                k += 1;
                if matches!(at(k), b'+' | b'-') {
                    k += 1;
                }
                k = digits(k, dec);
                float = true;
            }
        }
    } else if at(k) == b'0' && s.other_radix.contains(&at(k + 1)) {
        k = digits(k + 2, dec);
    } else {
        k = digits(k, dec);
        let next = at(k + 1);
        if at(k) == b'.'
            && next != b'.'
            && (next.is_ascii_digit() || s.dot_follow.contains(&next) || !(s.name_start)(next))
        {
            k = digits(k + 1, dec);
            float = true;
        }
        if matches!(at(k), b'e' | b'E') {
            let sign = usize::from(matches!(at(k + 1), b'+' | b'-'));
            if at(k + 1 + sign).is_ascii_digit() || (sign == 0 && at(k + 1) == b'_') {
                k = digits(k + 1 + sign, dec);
                float = true;
            }
        }
    }
    let mut n = 0;
    while n < s.suffix_max && (s.suffix)(at(k)) {
        k += 1;
        n += 1;
    }
    (k, float)
}

#[cfg(test)]
mod tests {
    use super::*;

    const JAVA: NumberSpec = NumberSpec {
        hex: b"xX",
        other_radix: b"bBoO",
        hex_float: true,
        dot_follow: b"eEfFdD",
        name_start: |c| c.is_ascii_alphabetic() || c == b'_' || c == b'$' || c >= 0x80,
        suffix: |c| matches!(c, b'l' | b'L' | b'f' | b'F' | b'd' | b'D'),
        suffix_max: 1,
    };
    const RUST: NumberSpec = NumberSpec {
        hex: b"xob",
        other_radix: b"",
        hex_float: false,
        dot_follow: b"",
        name_start: |c| c.is_ascii_alphabetic() || c == b'_' || c >= 0x80,
        suffix: |c| c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80,
        suffix_max: usize::MAX,
    };

    fn scan(s: &NumberSpec, t: &str) -> (usize, bool) {
        scan_number(t.as_bytes(), 0, s)
    }

    #[test]
    fn java_literals() {
        assert_eq!(scan(&JAVA, "0x1F.8p3f;"), (9, true));
        assert_eq!(scan(&JAVA, "1_000L+1"), (6, false));
        assert_eq!(scan(&JAVA, "1.e5f"), (5, true));
        assert_eq!(scan(&JAVA, "1.max"), (1, false));
        assert_eq!(scan(&JAVA, "1..2"), (1, false));
        assert_eq!(scan(&JAVA, "0b101;"), (5, false));
        assert_eq!(scan(&JAVA, "2e+9d"), (5, true));
        assert_eq!(scan(&JAVA, "3.;"), (2, true));
    }

    #[test]
    fn rust_literals() {
        assert_eq!(scan(&RUST, "0xfe_u8 "), (7, false));
        assert_eq!(scan(&RUST, "1.0f32"), (6, true));
        assert_eq!(scan(&RUST, "1.e5"), (1, false));
        assert_eq!(scan(&RUST, "1.max"), (1, false));
        assert_eq!(scan(&RUST, "1..2"), (1, false));
        assert_eq!(scan(&RUST, "1. "), (2, true));
        assert_eq!(scan(&RUST, "1e_5usize"), (9, true));
    }
}
