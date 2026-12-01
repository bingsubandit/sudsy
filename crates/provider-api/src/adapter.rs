//! What an adapter from a parser with its own AST and tokens (oxc, ruff) shares: the lossless
//! tree from the parser's tokens, the spans of its AST nodes and the text between tokens.
//!
//! The parser has no punctuation nodes and no trivia. The adapter takes its tokens (every token
//! of the file, with its span), the spans of the AST nodes in pre-order, and [`replay`] does the
//! rest: a node opens before the first token that starts in it and closes after its last, so a
//! token belongs to the innermost node that contains it; the text between two tokens holds only
//! whitespace, comments and what the language's `scan` recognizes, and is split into trivia
//! tokens that follow the shared attachment rule (`core_syntax::trivia`), the way
//! `core-treesitter` does.
//!
//! concept: adapter-replay
//! what: The lossless tree from the tokens and AST spans of an external parser, with the text between tokens.
//! tools: none (adapters to oxc, ruff, mago, prism)
//! reads: grammar:trivia

use crate::provider::{ParseError, ParseResult};
use core_syntax::scan::Limits;
use core_syntax::trivia::is_line_break;
use core_syntax::{Grammar, SyntaxKind, SyntaxNode, TreeBuilder};
use std::borrow::Cow;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// A token of the parser: our kind and its span.
#[derive(Clone, Copy)]
pub struct Tok {
    pub kind: SyntaxKind,
    pub start: u32,
    pub end: u32,
}

/// An AST node: its span and our kind. A node with no text is an empty node.
pub struct Node {
    pub start: u32,
    pub end: u32,
    pub kind: SyntaxKind,
}

/// The kinds `replay` itself emits.
#[derive(Clone, Copy)]
pub struct Kinds {
    pub root: SyntaxKind,
    /// The zero-width token that ends the root and owns the trivia of the tail.
    pub eof: SyntaxKind,
    pub unknown: SyntaxKind,
    pub whitespace: SyntaxKind,
    pub newline: SyntaxKind,
}

impl Kinds {
    /// The kinds of a grammar: its first node is the root, and its tokens are called `Eof` (or
    /// `EndOfFile`), `Unknown`, `Whitespace` and `Newline`.
    pub fn of(grammar: &Grammar) -> Kinds {
        let named = |names: &[&str]| {
            (names.iter().find_map(|n| grammar.kind_by_name(n)))
                .unwrap_or_else(|| panic!("grammar {} has no token {}", grammar.language, names[0]))
        };
        Kinds {
            root: grammar.root(),
            eof: named(&["Eof", "EndOfFile"]),
            unknown: named(&["Unknown"]),
            whitespace: named(&["Whitespace"]),
            newline: named(&["Newline"]),
        }
    }
}

/// Our kinds for the parser's, found by name in the grammar on first use. `index` is the parser's
/// kind as a number (`kind as usize`).
pub struct KindNames {
    grammar: &'static Grammar,
    /// Kinds of the parser that have no row in the grammar on purpose.
    exempt: fn(&str) -> bool,
    slots: Vec<Option<Option<SyntaxKind>>>,
}

impl KindNames {
    pub fn new(grammar: &'static Grammar, kinds: usize, exempt: fn(&str) -> bool) -> Self {
        KindNames {
            grammar,
            exempt,
            slots: vec![None; kinds],
        }
    }

    /// The token (`token`) or node kind of the grammar called `name`; `None` when it has none. A
    /// name the grammar lacks is a bug in debug builds (a new parser version) unless `exempt`
    /// allows it.
    pub fn get(
        &mut self,
        index: usize,
        token: bool,
        name: impl FnOnce() -> String,
    ) -> Option<SyntaxKind> {
        let (grammar, exempt) = (self.grammar, self.exempt);
        *self.slots[index].get_or_insert_with(|| {
            let name = name();
            let found = grammar
                .kind_by_name(&name)
                .filter(|k| k.is_token() == token);
            debug_assert!(
                found.is_some() || exempt(&name),
                "{name} has no {} in the grammar",
                if token { "token" } else { "node" }
            );
            found
        })
    }
}

/// The trivia attachment loop shared with `core-treesitter`: each real token takes the trivia
/// before it, itself, and the trivia after it up to the end of its line; the rest of the gap is
/// carried to the next token. `lex(a, b, out)` splits the text `a..b` between two tokens into
/// trivia tokens.
pub struct Attach<'a> {
    src: &'a str,
    carry: Vec<Tok>,
    gap: Vec<Tok>,
}

impl<'a> Attach<'a> {
    pub fn new(src: &'a str) -> Self {
        Attach {
            src,
            carry: Vec::new(),
            gap: Vec::new(),
        }
    }

    /// Everything before the first real token is its leading trivia.
    pub fn begin(&mut self, first: u32, mut lex: impl FnMut(u32, u32, &mut Vec<Tok>)) {
        lex(0, first, &mut self.carry);
    }

    /// Emits the carried trivia, `t`, and its trailing trivia before the token that starts at
    /// `next` (none after the last).
    pub fn token(
        &mut self,
        b: &mut TreeBuilder,
        t: Tok,
        next: Option<u32>,
        mut lex: impl FnMut(u32, u32, &mut Vec<Tok>),
    ) {
        let src = self.src;
        let emit =
            |b: &mut TreeBuilder, t: &Tok| b.token(t.kind, &src[t.start as usize..t.end as usize]);
        self.carry.drain(..).for_each(|c| emit(b, &c));
        emit(b, &t);
        if let Some(next) = next {
            self.gap.clear();
            lex(t.end, next, &mut self.gap);
            // ASCII last bytes decide without decoding.
            let ends_line = |c: &Tok| match src.as_bytes()[c.end as usize - 1] {
                b'\n' | b'\r' => true,
                0..=0x7f => false,
                _ => src[..c.end as usize]
                    .chars()
                    .next_back()
                    .is_some_and(is_line_break),
            };
            // (a comment on the last line of a continued text, after its `\`, goes on with the line before)
            let is_cont = |c: &Tok| src.as_bytes()[c.start as usize] == b'\\';
            let continued = |i: usize| {
                let rest = &self.gap[i + 1..];
                let line = rest.iter().position(|c| ends_line(c) || is_cont(c));
                is_cont(&self.gap[i])
                    && line.is_some_and(|n| ends_line(&rest[n]) && !is_cont(&rest[n]))
                    && rest[..line.unwrap_or(0)].iter().any(|c| {
                        let t = &src[c.start as usize..];
                        t.starts_with("/*") || t.starts_with("//")
                    })
            };
            let cut = (0..self.gap.len())
                .find(|&i| ends_line(&self.gap[i]) && !continued(i))
                .map_or(self.gap.len(), |i| i + 1);
            self.gap[..cut].iter().for_each(|c| emit(b, c));
            self.carry.extend_from_slice(&self.gap[cut..]);
        }
    }
}

/// The trivia of a parser that builds the tree itself and reports its real tokens in order: each
/// token takes the trivia before it and its trailing trivia ([`Attach`]), and the text between two
/// tokens is split by [`Lexer`]. The parser keeps its own [`TreeBuilder`] for the nodes.
pub struct Stream<'a, S> {
    attach: Attach<'a>,
    /// Splits the gaps; holds the errors of text no token or trivia covers.
    pub gap: Lexer<'a, S>,
    eof: Tok,
    first: u32,
}

/// What recognizes the trivia at the start of the text between two tokens: `scan(rest, pos)` is
/// the kind and length of the comment (or other non-blank trivia) there. Closures are scans.
pub trait Scan {
    fn scan(&self, rest: &str, pos: usize) -> Option<(SyntaxKind, usize)>;
}

impl<F: Fn(&str, usize) -> Option<(SyntaxKind, usize)>> Scan for F {
    fn scan(&self, rest: &str, pos: usize) -> Option<(SyntaxKind, usize)> {
        self(rest, pos)
    }
}

/// The scan of the trivia rows of a grammar.
pub struct GrammarScan<'a> {
    src: &'a str,
    grammar: &'a Grammar,
}

impl Scan for GrammarScan<'_> {
    #[inline]
    fn scan(&self, rest: &str, pos: usize) -> Option<(SyntaxKind, usize)> {
        self.grammar.trivia.scan(self.src, rest, pos)
    }
}

/// Comments that start with `prefix` and run to the end of the line: for a parser that has the
/// kinds as constants and no need of the grammar at parse time.
pub struct LineComments {
    pub prefix: &'static str,
    pub kind: SyntaxKind,
}

impl Scan for LineComments {
    #[inline]
    fn scan(&self, rest: &str, _: usize) -> Option<(SyntaxKind, usize)> {
        rest.starts_with(self.prefix)
            .then(|| (self.kind, rest.find(['\n', '\r']).unwrap_or(rest.len())))
    }
}

impl<'a> Stream<'a, GrammarScan<'a>> {
    /// A stream with the kinds and the `trivia` rows of `grammar`.
    pub fn of(src: &'a str, grammar: &'a Grammar, first: u32) -> Self {
        Stream::new(src, Kinds::of(grammar), GrammarScan { src, grammar }, first)
    }
}

impl<'a, S: Scan> Stream<'a, S> {
    /// `first` is the start of the first real token (the end of the text when there is none).
    pub fn new(src: &'a str, kinds: Kinds, scan: S, first: u32) -> Self {
        let len = src.len() as u32;
        let mut stream = Stream {
            attach: Attach::new(src),
            gap: Lexer::new(src, kinds, scan),
            eof: Tok {
                kind: kinds.eof,
                start: len,
                end: len,
            },
            first,
        };
        let gap = &mut stream.gap;
        stream.attach.begin(first, |a, b, out| gap.gap(a, b, out));
        stream
    }

    /// A tab continues a run of spaces in one `Whitespace` token (YAML); the default is two.
    pub fn joining_tabs(mut self) -> Self {
        self.gap.tabs = true;
        // The text before the first token was split already: split it again.
        self.gap.errors.clear();
        self.attach = Attach::new(self.gap.src);
        let (gap, first) = (&mut self.gap, self.first);
        self.attach.begin(first, |a, b, out| gap.gap(a, b, out));
        self
    }

    /// Emits `t` with its trivia; `next` is the start of the token after it.
    pub fn token(&mut self, b: &mut TreeBuilder, t: Tok, next: u32) {
        let gap = &mut self.gap;
        let next = Some(next);
        self.attach
            .token(b, t, next, |a, b, out| gap.gap(a, b, out));
    }

    /// Emits the `Eof` token with the trivia of the tail.
    pub fn finish(&mut self, b: &mut TreeBuilder) {
        let gap = &mut self.gap;
        self.attach
            .token(b, self.eof, None, |a, b, out| gap.gap(a, b, out));
    }
}

/// A file the parser gave up on: one `Unknown` token under the root, with the reason as the error.
pub fn whole_file(src: &str, kinds: Kinds, message: impl Into<String>) -> ParseResult {
    let mut builder = TreeBuilder::new();
    builder.start_node(kinds.root);
    if !src.is_empty() {
        builder.token(kinds.unknown, src);
    }
    builder.token(kinds.eof, "");
    builder.finish_node();
    ParseResult {
        tree: SyntaxNode::new_root(builder.finish()),
        errors: vec![ParseError::syntax(0, src.len() as u32, message)],
    }
}

/// Builds the tree and the errors of the text the tokens do not cover. `scan(rest, pos)` reads
/// the language's own trivia (comments, line continuations) at the start of `rest`, which is the
/// text from `pos` to the next token; whitespace and line breaks are recognized here. `retag` may
/// change a token's kind given the kind of the innermost open node.
pub fn replay(
    src: &str,
    kinds: Kinds,
    tokens: &[Tok],
    nodes: &[Node],
    scan: impl Fn(&str, usize) -> Option<(SyntaxKind, usize)>,
    retag: impl Fn(Tok, Option<SyntaxKind>) -> Tok,
) -> ParseResult {
    let mut lex = Lexer::new(src, kinds, scan);
    let mut builder = TreeBuilder::new();
    run(&mut lex, &mut builder, tokens, nodes, retag);
    ParseResult {
        tree: SyntaxNode::new_root(builder.finish()),
        errors: lex.errors,
    }
}

/// [`replay`] with the kinds and the trivia rows (`trivia`) of the grammar.
pub fn replay_grammar(
    src: &str,
    grammar: &Grammar,
    tokens: &[Tok],
    nodes: &[Node],
    retag: impl Fn(Tok, Option<SyntaxKind>) -> Tok,
) -> ParseResult {
    replay_with(src, grammar, false, tokens, nodes, retag)
}

/// [`replay_grammar`]; `continued`: a line comment goes on over a `\` that ends a line (C/C++).
pub fn replay_with(
    src: &str,
    grammar: &Grammar,
    continued: bool,
    tokens: &[Tok],
    nodes: &[Node],
    retag: impl Fn(Tok, Option<SyntaxKind>) -> Tok,
) -> ParseResult {
    let scan = |rest: &str, pos: usize| grammar.trivia.scan_with(src, rest, pos, continued);
    replay(src, Kinds::of(grammar), tokens, nodes, scan, retag)
}

/// Runs `parse` as the language's [`Limits`] (`limits:` of its `lang.yaml`) allow: a file over the
/// size limit or nested deeper than the depth limit is refused, a panic is a refusal, and a `stack` runs the parser
/// on a thread with it (`parse` returns what the parser found, to be replayed). A refused file is
/// one `Unknown` token and one error.
pub fn guarded<R: Send>(
    src: &str,
    grammar: &Grammar,
    limits: &Limits,
    parse: impl FnOnce() -> R + Send,
) -> Result<R, ParseResult> {
    let stack = limits.stack_mb;
    let thread = |parse| {
        std::thread::scope(|s| {
            let thread = std::thread::Builder::new().stack_size(stack << 20);
            thread
                .spawn_scoped(s, || catch_unwind(AssertUnwindSafe(parse)))
                .ok()?
                .join()
                .ok()?
                .ok()
        })
    };
    refusing(src, grammar, limits, parse, |parse| {
        if stack == 0 {
            catch(parse)
        } else {
            thread(parse)
        }
    })
}

/// [`guarded`] on the caller's thread with no limits, for a result that cannot cross threads.
pub fn guarded_local<R>(
    src: &str,
    grammar: &Grammar,
    parse: impl FnOnce() -> R,
) -> Result<R, ParseResult> {
    refusing(src, grammar, &Limits::default(), parse, catch)
}

fn catch<R>(parse: impl FnOnce() -> R) -> Option<R> {
    catch_unwind(AssertUnwindSafe(parse)).ok()
}

fn refusing<P, R>(
    src: &str,
    grammar: &Grammar,
    limits: &Limits,
    parse: P,
    exec: impl FnOnce(P) -> Option<R>,
) -> Result<R, ParseResult> {
    let refuse = |why: String| whole_file(src, Kinds::of(grammar), why);
    if let Some(why) = limits.refuse(src) {
        return Err(refuse(why));
    }
    exec(parse).ok_or_else(|| refuse(format!("the {} parser failed on this file", grammar.title)))
}

/// The text with `\r\n` as `\n`, for a parser that wants no `\r`, and the way back to offsets in
/// the original.
pub struct Lf<'a> {
    pub text: Cow<'a, str>,
    /// The offsets in `text` where a `\r` was removed.
    crs: Vec<u32>,
}

impl<'a> Lf<'a> {
    pub fn new(src: &'a str) -> Self {
        if !src.contains("\r\n") {
            return Lf {
                text: src.into(),
                crs: Vec::new(),
            };
        }
        let (mut out, mut crs) = (String::with_capacity(src.len()), Vec::new());
        let mut rest = src;
        while let Some(i) = rest.find("\r\n") {
            out.push_str(&rest[..i]);
            crs.push(out.len() as u32);
            rest = &rest[i + 1..];
        }
        out.push_str(rest);
        Lf {
            text: out.into(),
            crs,
        }
    }

    /// The offset in the original of the offset `n` in `text`.
    pub fn to_src(&self, n: usize) -> u32 {
        (n + self.crs.partition_point(|&p| (p as usize) < n)) as u32
    }
}

/// Replays tokens and nodes: each token takes its leading trivia, itself and its trailing
/// trivia, inside the innermost node that contains it.
fn run<S: Scan>(
    lex: &mut Lexer<'_, S>,
    builder: &mut TreeBuilder,
    tokens: &[Tok],
    nodes: &[Node],
    retag: impl Fn(Tok, Option<SyntaxKind>) -> Tok,
) {
    let len = lex.src.len() as u32;
    builder.start_node(lex.kinds.root);
    let eof = Tok {
        kind: lex.kinds.eof,
        start: len,
        end: len,
    };
    let mut nodes = nodes.iter().peekable();
    // The end and kind of each open node, innermost last.
    let mut open: Vec<(u32, SyntaxKind)> = Vec::new();
    let mut attach = Attach::new(lex.src);
    attach.begin(tokens.first().map_or(len, |t| t.start), |a, b, out| {
        lex.gap(a, b, out)
    });
    let mut real = tokens.iter().copied().chain(Some(eof)).peekable();
    while let Some(t) = real.next() {
        while open.last().is_some_and(|&(end, _)| end <= t.start) {
            open.pop();
            builder.finish_node();
        }
        while let Some(n) = nodes.next_if(|n| n.start <= t.start) {
            if n.start == n.end {
                builder.start_node(n.kind);
                builder.finish_node();
            } else if n.end > t.start {
                // A node that overlaps its parent ends with it.
                let end = open.last().map_or(n.end, |&(p, _)| p.min(n.end));
                builder.start_node(n.kind);
                open.push((end, n.kind));
            }
        }
        let t = retag(t, open.last().map(|o| o.1));
        let next = real.peek().map(|n| n.start);
        attach.token(builder, t, next, |a, b, out| lex.gap(a, b, out));
    }
    builder.finish_node();
}

/// Splits the text between two tokens into trivia; [`replay`] and the parsers that build the tree
/// directly (with [`Attach`]) share it.
pub struct Lexer<'a, S> {
    src: &'a str,
    kinds: Kinds,
    scan: S,
    /// A tab continues a run of spaces (set by [`Stream::joining_tabs`]).
    pub tabs: bool,
    pub errors: Vec<ParseError>,
}

impl<'a, S: Scan> Lexer<'a, S> {
    pub fn new(src: &'a str, kinds: Kinds, scan: S) -> Self {
        Lexer {
            src,
            kinds,
            scan,
            tabs: false,
            errors: Vec::new(),
        }
    }

    /// Splits the text `a..b` between two tokens into trivia tokens.
    pub fn gap(&mut self, a: u32, b: u32, out: &mut Vec<Tok>) {
        let src = self.src;
        let (mut pos, b) = (a as usize, b as usize);
        let blank = |c: char| c.is_whitespace() || c == '\u{feff}';
        let line_break = |c: char| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
        while pos < b {
            let rest = &src[pos..b];
            let c = rest.chars().next().unwrap_or(' ');
            let Kinds {
                whitespace,
                newline,
                unknown,
                ..
            } = self.kinds;
            // The common gap, spaces up to an ASCII character, needs no scan.
            let tabs = self.tabs;
            let spaces = (rest.bytes())
                .take_while(|&c| c == b' ' || (tabs && c == b'\t'))
                .count();
            let (kind, len) = if spaces > 0 && rest.as_bytes().get(spaces).is_none_or(u8::is_ascii)
            {
                (whitespace, spaces)
            } else if let Some(found) = self.scan.scan(rest, pos) {
                found
            } else if rest.starts_with("\r\n") {
                (newline, 2)
            } else if line_break(c) {
                (newline, c.len_utf8())
            } else if blank(c) {
                let n = rest.find(|c| !blank(c) || line_break(c));
                (whitespace, n.unwrap_or(rest.len()))
            } else {
                let n = rest.find(char::is_whitespace).unwrap_or(rest.len());
                self.errors
                    .push(ParseError::syntax(pos as u32, n as u32, "unexpected text"));
                (unknown, n)
            };
            out.push(Tok {
                kind,
                start: pos as u32,
                end: (pos + len) as u32,
            });
            pos += len;
        }
    }
}
