//! Guards around the work of one file: a file that cannot be handled becomes one failure and the
//! run goes on with the other files.
//!
//! - [`check_nesting`] runs before every parse. Parsers written by others (oxc, ruff, mago,
//!   tree-sitter walks) recurse on the stack of the calling thread, and a stack overflow
//!   cannot be caught, so the limit has to come before the parser. It is language-neutral: the
//!   deepest nesting of `(`, `[` and `{` in the text, strings and comments included (a closer
//!   with nothing open is ignored). Code deeper than [`MAX_NESTING`] does not exist outside
//!   generated or hostile input.
//! - [`catch`] turns a panic of a parser, formatter or rule into a message; the engine's queries
//!   catch around their whole body (the engine's own cancellation unwind passes through).
//!
//! concept: parse-guards
//! what: Nesting, size and panic guards around the parse of one file.
//! tools: none (robustness)
//! reads: grammar:language

use crate::provider::{LanguageProvider, ParseResult, ProviderError, SourceFile};
use core_syntax::grammar::CommentSyntax;
use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// The deepest bracket nesting a file may have.
pub const MAX_NESTING: usize = 1000;

/// Whether `text` nests brackets deeper than [`MAX_NESTING`]; the message names the position of
/// the first bracket past the limit.
///
/// Most text is never near the limit, so it is read in blocks of 128 bytes by counting
/// brackets, which the compiler vectorizes (12 GB/s, ten times faster than reading the bytes in
/// turn). `bound` is an upper bound of the depth at the end of a block: the depth before it plus
/// its net count, or its openers if a closer met an empty depth (`max(bound + opens - closes,
/// opens)`). Only a block that could pass the limit is read byte by byte, from the last place
/// the depth was known exactly.
pub fn check_nesting(text: &str) -> Result<(), String> {
    check_nesting_outside(text, &[], &CommentSyntax::default())
}

/// [`check_nesting`] that, when the plain count is over the limit, counts again without the
/// brackets inside strings quoted by one of `quotes` (a backslash escapes the next byte) and
/// inside the comments of `comments`: a JSON notebook holds long outputs of `[` in its strings,
/// a test file the terminal output it expects (`\x1b[0m`, an opener nothing closes).
pub fn check_nesting_outside(
    text: &str,
    quotes: &[u8],
    comments: &CommentSyntax,
) -> Result<(), String> {
    match plain_nesting(text) {
        Err(_) if !quotes.is_empty() => structural_nesting(text, quotes, comments),
        found => found,
    }
}

/// The count of [`check_nesting_outside`] that skips strings and comments.
fn structural_nesting(text: &str, quotes: &[u8], comments: &CommentSyntax) -> Result<(), String> {
    let bytes = text.as_bytes();
    let line = comments.line.as_deref().map(str::as_bytes);
    let block = comments
        .block
        .as_ref()
        .map(|(open, close)| (open.as_bytes(), close.as_bytes()));
    let (mut depth, mut quote, mut escaped) = (0usize, None, false);
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        match (quote, b) {
            (Some(_), _) if escaped => escaped = false,
            (Some(_), b'\\') => escaped = true,
            (Some(q), _) if b == q => quote = None,
            (Some(_), _) => {}
            (None, _) if quotes.contains(&b) => quote = Some(b),
            (None, _) if line.is_some_and(|m| bytes[i..].starts_with(m)) => {
                i += bytes[i..]
                    .iter()
                    .position(|&c| c == b'\n')
                    .unwrap_or(bytes.len() - i);
                continue;
            }
            (None, _) if block.is_some_and(|(open, _)| bytes[i..].starts_with(open)) => {
                let (open, close) = block.unwrap_or_default();
                let rest = &bytes[i + open.len()..];
                let len = (0..rest.len()).find(|&j| rest[j..].starts_with(close));
                i += open.len() + len.map_or(rest.len(), |j| j + close.len());
                continue;
            }
            (None, b'(' | b'[' | b'{') => depth += 1,
            (None, b')' | b']' | b'}') => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth > MAX_NESTING {
            return Err(format!(
                "nesting is deeper than {MAX_NESTING} levels (at byte {i})"
            ));
        }
        i += 1;
    }
    Ok(())
}

fn plain_nesting(text: &str) -> Result<(), String> {
    const BLOCK: usize = 128;
    let bytes = text.as_bytes();
    let (mut bound, mut known_at, mut known) = (0usize, 0usize, 0usize);
    for (n, block) in bytes.chunks(BLOCK).enumerate() {
        // Byte counters: a block is under 256 bytes, and eight bits per lane vectorize best.
        let opens = block
            .iter()
            .fold(0u8, |n, &b| n + matches!(b, b'(' | b'[' | b'{') as u8)
            as usize;
        let closes = block
            .iter()
            .fold(0u8, |n, &b| n + matches!(b, b')' | b']' | b'}') as u8)
            as usize;
        if bound + opens <= MAX_NESTING {
            bound = (bound + opens).saturating_sub(closes).max(opens);
            continue;
        }
        let end = (n * BLOCK + block.len()).min(bytes.len());
        let mut depth = known;
        for (i, &b) in bytes[known_at..end].iter().enumerate() {
            match b {
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => depth = depth.saturating_sub(1),
                _ => {}
            }
            if depth > MAX_NESTING {
                return Err(format!(
                    "nesting is deeper than {MAX_NESTING} levels (at byte {})",
                    known_at + i
                ));
            }
        }
        (bound, known_at, known) = (depth, end, depth);
    }
    Ok(())
}

/// `provider.parse(file)` after the nesting check and with panics caught: the entry every
/// engine query parses through.
pub fn parse(
    provider: &dyn LanguageProvider,
    file: &SourceFile,
) -> Result<ParseResult, ProviderError> {
    check_nesting_outside(
        &file.text,
        provider.string_quotes(),
        &provider.grammar().comments,
    )
    .map_err(ProviderError::Unparsable)?;
    match catch(|| provider.parse(file)) {
        Ok(result) => result,
        Err(message) => Err(ProviderError::Unparsable(message)),
    }
}

/// Runs `work`, turning a panic into its message.
pub fn catch<T>(work: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(work)).map_err(|payload| panic_message(&*payload))
}

/// What a panic said, as a failure message.
pub fn panic_message(payload: &(dyn Any + Send)) -> String {
    let text = payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
        .unwrap_or("unknown cause");
    format!("internal error (a panic): {text}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nesting_counts_open_brackets_and_ignores_stray_closers() {
        let nested = |n: usize| format!("{}x", "([{".repeat(n / 3));
        assert!(check_nesting(&nested(MAX_NESTING)).is_ok());
        assert!(check_nesting(&nested(MAX_NESTING + 3)).is_err());
        assert!(check_nesting(&format!("{}{}", ")".repeat(5000), "(".repeat(MAX_NESTING))).is_ok());
        assert!(check_nesting(&"()".repeat(50_000)).is_ok());
        let wave = format!("{}{}", "(".repeat(900), ")".repeat(900));
        assert!(check_nesting(&wave.repeat(20)).is_ok());
        let late = format!(
            "{}{}{}",
            "x".repeat(1000),
            "[".repeat(1001),
            "]".repeat(1001)
        );
        assert!(
            check_nesting(&late)
                .unwrap_err()
                .ends_with("(at byte 2000)")
        );
        assert!(check_nesting(&format!("{wave}{}{wave}", "{".repeat(101))).is_err());
    }

    /// `cargo test --release -p provider-api --lib -- --ignored nesting_cost --nocapture`
    #[test]
    #[ignore = "a measurement"]
    fn nesting_cost() {
        let chunk = "function f(a, b) { return [a(b), {x: (1 + 2)}]; }\n// comment text\n";
        let text = chunk.repeat(200_000);
        let best = (0..10)
            .map(|_| {
                let start = std::time::Instant::now();
                assert!(check_nesting(std::hint::black_box(&text)).is_ok());
                start.elapsed()
            })
            .min()
            .unwrap();
        let mb = text.len() as f64 / 1e6;
        println!(
            "{mb:.1} MB in {best:?}: {:.0} MB/s",
            mb / best.as_secs_f64()
        );
    }

    #[test]
    fn quoted_brackets_do_not_count_where_strings_are_declared() {
        let text = format!(
            "{{\"o\": \"{}\\\"{}\", \"a\": [1]}}",
            "[".repeat(2000),
            "(".repeat(10)
        );
        assert!(check_nesting(&text).is_err());
        assert!(check_nesting_outside(&text, b"\"", &CommentSyntax::default()).is_ok());
        let deep = format!("\"x\"{}", "[".repeat(MAX_NESTING + 1));
        assert!(check_nesting_outside(&deep, b"\"", &CommentSyntax::default()).is_err());
    }

    #[test]
    fn brackets_in_comments_and_quotes_of_the_language_do_not_count() {
        let hash = CommentSyntax {
            line: Some("#".into()),
            block: None,
        };
        let c = CommentSyntax {
            line: Some("//".into()),
            block: Some(("/*".into(), "*/".into())),
        };
        let opens = "[".repeat(2000);
        // (an apostrophe in a comment opens no string; a quote in a string is not its end)
        let text = format!("x = \"{opens}\" # it's {opens}\ny = '{opens}'\n");
        assert!(check_nesting(&text).is_err());
        assert!(check_nesting_outside(&text, b"\"'", &hash).is_ok());
        let text = format!("a(); /* {opens} */ // {opens}\nb = `{opens}`;");
        assert!(check_nesting_outside(&text, b"\"'`", &c).is_ok());
        let deep = format!("# '\n{}", "(".repeat(MAX_NESTING + 1));
        assert!(check_nesting_outside(&deep, b"\"'", &hash).is_err());
    }

    #[test]
    fn a_panic_is_a_message() {
        let caught = catch(|| -> u8 { panic!("boom") });
        assert_eq!(caught, Err("internal error (a panic): boom".into()));
    }
}
