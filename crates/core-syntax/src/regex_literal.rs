//! Regular expression literals in JavaScript-like code that a byte scanner skips (the braces of a
//! template: `{url.replace(/^https?:\/\//, "")}` holds a `//` that is no comment).
//!
//! concept: regex-literal-skip
//! what: Where a JavaScript-like regular expression literal ends, read from the bytes before it: a `/` after an operator or an opening bracket opens one.
//! tools: none
//! reads: path:regex_literal::end

/// The index of the `/` that ends the regular expression literal opened by the `/` at `at`, when
/// that `/` is in operand position (the last byte before it that is no blank is an operator or an
/// opening bracket, never a name, a number or a closing bracket, and no `//` or `/*` follows);
/// `None` otherwise or when the line ends first. A class `[/]` and escapes do not end it.
pub fn end(bytes: &[u8], at: usize) -> Option<usize> {
    let next = bytes.get(at + 1).copied().unwrap_or(0);
    let prev = bytes[..at].iter().rev().find(|c| !c.is_ascii_whitespace());
    if next == b'/' || next == b'*' || !prev.is_some_and(|c| b"(,=:[!&|?;+-*%<>~^".contains(c)) {
        return None;
    }
    let (mut i, mut class) = (at + 1, false);
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 1,
            b'[' => class = true,
            b']' => class = false,
            b'/' if !class => return Some(i),
            b'\n' => return None,
            _ => {}
        }
        i += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::end;

    #[test]
    fn a_slash_in_operand_position_opens_a_regex_that_a_class_or_escape_does_not_end() {
        let s = br#"a(/^https?:\/\/[/]x/, 1)"#;
        assert_eq!(end(s, 2), Some(s.len() - 5));
        // a division, a comment and a line that ends first
        assert_eq!(end(b"a / b / c", 2), None);
        assert_eq!(end(b"(//x\n/)", 1), None);
        assert_eq!(end(b"(/abc\n/)", 1), None);
    }
}
