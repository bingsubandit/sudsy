//! Paths of `::` segments ordered by what a segment is: `self`, `super`, `crate`, names (snake
//! case before camel case before screaming case), `*`, then `{...}` lists; a path that is the start
//! of another comes first. Also the order of the items of a `{...}` list.
//!
//! concept: sorted-imports
//! what: Import statements ordered by group, name and case, with blank lines between groups.
//! tools: isort, google-java-format, ktlint import-ordering, StyleCop SA1210, PHP-CS-Fixer ordered_imports, buf format
//! reads: family:imports, grammar:imports

use std::cmp::Ordering;

#[derive(Debug, PartialEq, Eq)]
enum Seg {
    Slf,
    Super,
    Crate,
    Name(String, Option<String>),
    Glob,
    List(Vec<Vec<Seg>>),
}

/// The text up to `sep` at bracket depth 0, repeatedly.
fn split_top<'a>(text: &'a str, sep: &str) -> Vec<&'a str> {
    let (mut out, mut depth, mut from) = (Vec::new(), 0i32, 0);
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'{' | b'(' | b'[' => depth += 1,
            b'}' | b')' | b']' => depth -= 1,
            _ if depth == 0 && text[i..].starts_with(sep) => {
                out.push(&text[from..i]);
                i += sep.len();
                from = i;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(&text[from..]);
    out
}

fn parse(text: &str, classes: bool) -> Vec<Seg> {
    split_top(text.trim(), "::")
        .into_iter()
        .filter(|s| !s.trim().is_empty())
        .map(|s| {
            let s = s.trim();
            match s {
                "self" => Seg::Slf,
                "super" => Seg::Super,
                "crate" => Seg::Crate,
                "*" => Seg::Glob,
                _ if s.starts_with('{') => {
                    let inner = s.trim_start_matches('{').trim_end_matches('}');
                    let mut items: Vec<Vec<Seg>> = split_top(inner, ",")
                        .into_iter()
                        .filter(|i| !i.trim().is_empty())
                        .map(|i| parse(i, classes))
                        .collect();
                    items.sort_by(|a, b| cmp_path(a, b, classes));
                    Seg::List(items)
                }
                _ => match s.split_once(" as ") {
                    Some((n, a)) => Seg::Name(n.trim().into(), Some(a.trim().into())),
                    None => Seg::Name(s.into(), None),
                },
            }
        })
        .collect()
}

fn screaming(s: &str) -> bool {
    s.chars()
        .all(|c| c.is_uppercase() || c == '_' || c.is_numeric())
}

fn rank(s: &Seg) -> u8 {
    match s {
        Seg::Slf => 0,
        Seg::Super => 1,
        Seg::Crate => 2,
        Seg::Name(..) => 3,
        Seg::Glob => 4,
        Seg::List(_) => 5,
    }
}

fn cmp_seg(a: &Seg, b: &Seg, classes: bool) -> Ordering {
    match (a, b) {
        (Seg::Name(x, xa), Seg::Name(y, ya)) => {
            if !classes {
                return version(x, y).then_with(|| xa.cmp(ya));
            }
            let first = |s: &str| s.chars().next();
            let (xu, yu) = (
                first(x).is_some_and(char::is_uppercase),
                first(y).is_some_and(char::is_uppercase),
            );
            let (xl, yl) = (
                first(x).is_some_and(char::is_lowercase),
                first(y).is_some_and(char::is_lowercase),
            );
            if xu && yl {
                return Ordering::Greater;
            }
            if xl && yu {
                return Ordering::Less;
            }
            screaming(x)
                .cmp(&screaming(y))
                .then_with(|| x.cmp(y))
                .then_with(|| xa.cmp(ya))
        }
        (Seg::List(x), Seg::List(y)) => x
            .iter()
            .zip(y)
            .map(|(p, q)| cmp_path(p, q, classes))
            .find(|o| o.is_ne())
            .unwrap_or_else(|| x.len().cmp(&y.len())),
        _ => rank(a).cmp(&rank(b)),
    }
}

fn cmp_path(a: &[Seg], b: &[Seg], classes: bool) -> Ordering {
    a.iter()
        .zip(b)
        .map(|(x, y)| cmp_seg(x, y, classes))
        .find(|o| o.is_ne())
        .unwrap_or_else(|| a.len().cmp(&b.len()))
}

/// Code points, with runs of digits compared as numbers.
fn version(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(p), Some(q)) if p.is_ascii_digit() && q.is_ascii_digit() => {
                let num = |it: &mut std::iter::Peekable<std::str::Chars<'_>>| {
                    let mut n = String::new();
                    while let Some(d) = it.next_if(char::is_ascii_digit) {
                        n.push(d);
                    }
                    let t = n.trim_start_matches('0').to_string();
                    (t.len(), t)
                };
                let o = num(&mut x).cmp(&num(&mut y));
                if o.is_ne() {
                    return o;
                }
            }
            (Some(p), Some(q)) => {
                if p != q {
                    return p.cmp(&q);
                }
                x.next();
                y.next();
            }
        }
    }
}

/// Compares two paths written with `::` (blanks around the words are ignored). With `classes`
/// names order by snake case, camel case, screaming case; without, by code points.
pub fn compare(a: &str, b: &str, classes: bool) -> Ordering {
    cmp_path(&parse(a, classes), &parse(b, classes), classes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_order_by_case_class_and_prefixes_come_first() {
        assert_eq!(compare("a::*", "a::B", true), Ordering::Greater);
        assert_eq!(compare("arg", "ArgMatches", true), Ordering::Less);
        assert_eq!(compare("Z", "FOO", true), Ordering::Greater);
        assert_eq!(compare("a", "a::b", true), Ordering::Less);
        assert_eq!(compare("self", "crate", true), Ordering::Less);
        assert_eq!(compare("Signal", "raise", false), Ordering::Less);
        assert_eq!(compare("a2", "a10", false), Ordering::Less);
        assert_eq!(compare("a::b", "a::{b}", true), Ordering::Less);
    }
}
