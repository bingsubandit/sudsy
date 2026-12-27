//! The fix of `printf-string-formatting` and `f-string`: the string and its arguments move into
//! the other notation, when every part of the string has an exact spelling there. A string with a
//! part that has none (a `*` width, a named field with a keyword that is not in order, a `\N{..}`
//! escape, a comment inside the expression) gets no fix.
//!
//! concept: format-string-checks
//! what: Format strings that do not fit their arguments, by flavor (percent, brace).
//! tools: ruff F501-F509 F521-F525, pyupgrade UP031 UP032
//! reads: grammar:format

use super::shape::{Reader, Rhs};
use crate::Edit;
use crate::tree::significant_range;
use core_syntax::{FormatVia, SyntaxNode};

/// The prefix that makes a string interpolate.
const INTERPOLATED: &str = "f";

/// A string literal as written: its prefix letters, quote and the text between the quotes.
struct Literal<'a> {
    prefix: &'a str,
    quote: &'a str,
    body: &'a str,
}

impl Literal<'_> {
    fn raw(&self) -> bool {
        self.prefix.contains(['r', 'R'])
    }

    /// Escapes that cannot be told apart from a field or a placeholder by reading the text.
    fn has_named_escape(&self) -> bool {
        !self.raw() && self.body.contains("\\N{")
    }
}

/// The one plain or `r` or `u` string token of `node`.
fn literal<'a>(r: &Reader<'_>, node: &SyntaxNode, text: &'a str) -> Option<Literal<'a>> {
    let strings = node
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| r.g.has_tag(t.kind(), "string"))
        .count();
    if strings != 1 {
        return None;
    }
    let source = &text[significant_range(node, r.g)];
    let at = source.find(['\'', '"'])?;
    let (prefix, rest) = source.split_at(at);
    if !prefix.chars().all(|c| "rRuU".contains(c)) {
        return None;
    }
    let quote = match rest.get(..3) {
        Some(q @ ("\"\"\"" | "'''")) => q,
        _ => &rest[..1],
    };
    let body = rest.get(quote.len()..rest.len().checked_sub(quote.len())?)?;
    (rest.ends_with(quote) && rest.len() >= 2 * quote.len()).then_some(Literal {
        prefix,
        quote,
        body,
    })
}

/// Does any comment stand inside `node`?
fn has_comment(r: &Reader<'_>, node: &SyntaxNode) -> bool {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .any(|t| r.g.has_tag(t.kind(), "comment"))
}

/// `"..." % x` as `"...".format(x)`.
pub(super) fn percent_to_brace(r: &Reader<'_>, b: &SyntaxNode, text: &str) -> Option<Edit> {
    let method =
        r.g.formats
            .iter()
            .find(|f| f.via == FormatVia::Method && f.flavor == "brace")?;
    let left = r.field(b, "left")?;
    let lit = literal(r, &left, text)?;
    if lit.has_named_escape() || has_comment(r, b) {
        return None;
    }
    let right = r.field(b, "right")?;
    let args: Vec<&str> = match r.classify(&right) {
        Rhs::Tuple(items) => {
            if items
                .iter()
                .any(|e| r.tag(&core_syntax::roles::un(e), "rest"))
            {
                return None;
            }
            items
                .iter()
                .map(|e| text[significant_range(e, r.g)].trim())
                .collect()
        }
        Rhs::Single | Rhs::Unknown => vec![text[significant_range(&right, r.g)].trim()],
        _ => return None,
    };
    let (body, convs) = percent_body(&lit)?;
    if convs.len() != args.len() || args.iter().any(|a| a.is_empty()) {
        return None;
    }
    // `%d` truncates a float and `{:d}` raises on one: only an integer literal is known to fit.
    if convs
        .iter()
        .zip(&args)
        .any(|(c, a)| matches!(c, 'd' | 'i' | 'u') && !is_integer_literal(a))
    {
        return None;
    }
    let new = format!(
        "{}{q}{body}{q}.{}({})",
        lit.prefix,
        method.name,
        args.join(", "),
        q = lit.quote
    );
    Some(Edit::replace(significant_range(b, r.g), new))
}

/// An integer written in digits (`3`, `-1`, `1_000`).
fn is_integer_literal(a: &str) -> bool {
    let digits = a.strip_prefix(['+', '-']).unwrap_or(a);
    digits.starts_with(|c: char| c.is_ascii_digit())
        && digits.chars().all(|c| c.is_ascii_digit() || c == '_')
}

/// The body of a percent string written for `.format`, and the conversion letter of each of its
/// placeholders; `None` for a placeholder that has no exact spelling.
fn percent_body(lit: &Literal<'_>) -> Option<(String, Vec<char>)> {
    let (mut out, mut convs) = (String::new(), Vec::new());
    let mut chars = lit.body.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' | '}' => {
                out.push(c);
                out.push(c);
            }
            '\\' if !lit.raw() => {
                out.push(c);
                if let Some(n) = chars.next_if(|n| !matches!(n, '{' | '}' | '%')) {
                    out.push(n);
                }
            }
            '%' if chars.next_if_eq(&'%').is_some() => out.push('%'),
            '%' => {
                let (field, conv) = percent_field(&mut chars)?;
                out.push_str(&field);
                convs.push(conv);
            }
            c => out.push(c),
        }
    }
    Some((out, convs))
}

/// `%-5.2f` (after the `%`) as `{:<5.2f}`, and its conversion letter.
fn percent_field(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Option<(String, char)> {
    let mut flags = String::new();
    while let Some(f) = chars.next_if(|c| "#0- +".contains(*c)) {
        flags.push(f);
    }
    let mut width = String::new();
    while let Some(d) = chars.next_if(char::is_ascii_digit) {
        width.push(d);
    }
    let precision = if chars.next_if_eq(&'.').is_some() {
        let mut p = String::new();
        while let Some(d) = chars.next_if(char::is_ascii_digit) {
            p.push(d);
        }
        Some(p)
    } else {
        None
    };
    while chars.next_if(|c| "hlL".contains(*c)).is_some() {}
    let conv = chars.next()?;
    let has = |f: char| flags.contains(f);
    let left = has('-');
    // A width or precision of `%s` converts to text first: `{:.3}` of a float counts digits and
    // `{:>5}` of `None` raises.
    let padded = !width.is_empty() || precision.is_some();
    let (bang, kind, text) = match conv {
        's' => (if padded { "!s" } else { "" }, String::new(), true),
        'r' => ("!r", String::new(), true),
        'a' => ("!a", String::new(), true),
        'd' | 'i' | 'u' => ("", "d".to_string(), false),
        'x' | 'X' | 'o' | 'e' | 'E' | 'f' | 'F' | 'g' | 'G' => ("", conv.to_string(), false),
        _ => return None,
    };
    let mut spec = String::new();
    if text {
        // Strings only pad with spaces and the `%` form aligns them right.
        if flags.chars().any(|f| f != '-') {
            return None;
        }
        if !width.is_empty() {
            spec.push(if left { '<' } else { '>' });
        }
    } else {
        if left {
            spec.push('<');
        }
        if has('+') {
            spec.push('+');
        } else if has(' ') {
            spec.push(' ');
        }
        if has('#') {
            if !matches!(conv, 'x' | 'X' | 'o') {
                return None;
            }
            spec.push('#');
        }
        if has('0') && !left {
            spec.push('0');
        }
        if precision.is_some() && matches!(conv, 'd' | 'i' | 'u' | 'x' | 'X' | 'o') {
            return None;
        }
    }
    spec.push_str(&width);
    if let Some(p) = &precision {
        spec.push('.');
        // `%.f` is a precision of 0; `{:.f}` is an error.
        spec.push_str(if p.is_empty() { "0" } else { p });
    }
    spec.push_str(&kind);
    let field = if spec.is_empty() {
        format!("{{{bang}}}")
    } else {
        format!("{{{bang}:{spec}}}")
    };
    Some((field, conv))
}

/// `"...".format(x)` as `f"...{x}..."`.
pub(super) fn brace_to_interpolation(
    r: &Reader<'_>,
    call: &SyntaxNode,
    text: &str,
) -> Option<Edit> {
    let callee = r.field(call, "callee")?;
    let string = r.field(&callee, "object")?;
    let lit = literal(r, &string, text)?;
    if lit.has_named_escape() || has_comment(r, call) {
        return None;
    }
    let (mut args, mut keywords) = (Vec::new(), Vec::new());
    for c in r.g.slot(call, "arguments")?.into_node()?.children() {
        if r.tag(&c, "rest") || r.tag(&core_syntax::roles::un(&c), "rest") {
            return None;
        }
        if r.tag(&c, "key-value") {
            let key = r.g.slot(&c, "key")?.into_node()?;
            let value = r.g.slot(&c, "value")?.into_node()?;
            keywords.push((
                text[significant_range(&key, r.g)].trim(),
                text[significant_range(&value, r.g)].trim(),
            ));
        } else {
            args.push(text[significant_range(&c, r.g)].trim());
        }
    }
    let at = significant_range(call, r.g).start();
    if text[..usize::from(at)]
        .chars()
        .next_back()
        .is_some_and(|c| c.is_alphanumeric() || c == '_')
    {
        return None; // `else"{}".format(x)` would read `elsef"..."`
    }
    let body = interpolated_body(&lit, &args, &keywords)?;
    let prefix: String = lit.prefix.chars().filter(|c| !"uU".contains(*c)).collect();
    let new = format!("{prefix}{INTERPOLATED}{q}{body}{q}", q = lit.quote);
    Some(Edit::replace(significant_range(call, r.g), new))
}

/// The body with each field written as the expression of its argument.
fn interpolated_body(
    lit: &Literal<'_>,
    args: &[&str],
    keywords: &[(&str, &str)],
) -> Option<String> {
    let (mut out, mut used) = (String::new(), 0);
    // Positional fields: `{}` take the arguments in order, `{1}` by index (the two do not mix).
    let (mut uses, mut next, mut auto, mut explicit) = (vec![0usize; args.len()], 0, false, false);
    let by_name = args.is_empty();
    if by_name == keywords.is_empty() {
        return None;
    }
    let mut rest = lit.body;
    while let Some(i) = rest.find(['{', '}']) {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        if tail.starts_with("{{") || tail.starts_with("}}") {
            out.push_str(&tail[..2]);
            rest = &tail[2..];
            continue;
        }
        let end = tail.find('}')?;
        let field = &tail[1..end];
        if tail.starts_with('}') || field.contains('{') {
            return None;
        }
        let (head, conv_spec) = match field.find(['!', ':']) {
            Some(at) => field.split_at(at),
            None => (field, ""),
        };
        let name_end = head.find(['.', '[']).unwrap_or(head.len());
        let (name, accessor) = head.split_at(name_end);
        let expr = if by_name {
            let (key, value) = keywords.get(used)?;
            used += 1;
            (*key == name && !name.is_empty() && !name.starts_with(|c: char| c.is_ascii_digit()))
                .then_some(*value)?
        } else {
            let index = if name.is_empty() {
                if explicit {
                    return None;
                }
                (auto, next) = (true, next + 1);
                next - 1
            } else if name.chars().all(|c| c.is_ascii_digit()) {
                if auto {
                    return None;
                }
                explicit = true;
                name.parse().ok()?
            } else {
                return None;
            };
            *uses.get_mut(index)? += 1;
            args[index]
        };
        if !plain_expression(expr, lit.quote) || !numeric_indexes(accessor) {
            return None;
        }
        if accessor.is_empty() || is_name_path(expr) {
            out.push_str(&format!("{{{expr}{accessor}{conv_spec}}}"));
        } else {
            out.push_str(&format!("{{({expr}){accessor}{conv_spec}}}"));
        }
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    // Every argument is read, and one read twice is a name (it is not evaluated again).
    let all_read = if by_name {
        used == keywords.len()
    } else {
        args.iter()
            .zip(&uses)
            .all(|(a, &n)| n == 1 || (n > 1 && is_name_path(a)))
    };
    all_read.then_some(out)
}

/// A name or attribute chain (`a`, `self.b`).
fn is_name_path(e: &str) -> bool {
    e.starts_with(|c: char| c.is_alphabetic() || c == '_')
        && e.chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '.')
}

/// Does every `[..]` of a field's accessor hold digits? `{d[k]}` of `.format` reads the key `'k'`
/// and an f-string reads the variable `k`.
fn numeric_indexes(accessor: &str) -> bool {
    accessor.split('[').skip(1).all(|part| {
        part.split_once(']').is_some_and(|(i, _)| {
            !i.is_empty()
                && i.chars().all(|c| c.is_ascii_digit())
                && (i == "0" || !i.starts_with('0'))
        })
    })
}

/// An expression that can stand in a replacement field: no quote of the string, no backslash,
/// brace, comment or line break, and no `:` or `!` outside brackets (a format spec or a
/// conversion would start there).
fn plain_expression(e: &str, quote: &str) -> bool {
    if e.is_empty() || e.contains(['\\', '{', '}', '#', '\n', '\r']) || e.contains(&quote[..1]) {
        return false;
    }
    let mut depth = 0i32;
    let bytes = e.as_bytes();
    for (i, b) in bytes.iter().enumerate() {
        match b {
            b'(' | b'[' => depth += 1,
            b')' | b']' => depth -= 1,
            b':' if depth == 0 => return false,
            // A bare generator argument (`"{}".format(a for a in b)`) is not an f-string expression.
            b' ' if depth == 0 && bytes[i..].starts_with(b" for ") => return false,
            b'!' if depth == 0 && bytes.get(i + 1) != Some(&b'=') => return false,
            _ => {}
        }
    }
    depth == 0
}
