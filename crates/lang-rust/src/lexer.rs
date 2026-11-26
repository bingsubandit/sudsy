//! The lossless lexer of Rust: every byte of the input ends up in exactly one token.
//!
//! The keywords are tokens of their own kind; the weak ones (`async`, `dyn`, `union`, ...) are
//! `Identifier`s, so every edition lexes the same. `<`, `>`, `&` and `|` are single tokens (the
//! parser joins them with what touches them: `>>` closes two generic lists and shifts, `&&` is
//! two references or a boolean and). After a `.` a number is an integer of digits only
//! (`x.0.1` is a field of a field).
//!
//! concept: none (the tokens of Rust on the lexer base of core_syntax::parse)

use crate::generated::kind as k;
use core_syntax::SyntaxKind;
use core_syntax::parse::{self, ParseError, Token};

pub fn lex(src: &str) -> (Vec<Token>, Vec<ParseError>) {
    let grammar = core_syntax::grammars::RUST.get();
    let mut lx = Lexer {
        lx: parse::Lexer::new(src, src.len() / 3),
        string: grammar.string_row(k::STRING),
        trivia: &grammar.trivia,
        after_dot: false,
    };
    while lx.lx.pos < src.len() {
        lx.next();
    }
    lx.lx.finish(k::EOF)
}

struct Lexer<'a> {
    lx: parse::Lexer<'a>,
    /// The last token that is not trivia is a `.`.
    string: &'static core_syntax::strings::StringSyntax,
    /// The comment rows of the grammar: `//`, nested `/* */`, a `#!` line at the start of the file.
    trivia: &'static core_syntax::scan::TriviaSyntax,
    after_dot: bool,
}

#[inline]
fn is_ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_' || c >= 0x80
}

#[inline]
fn is_ident_part(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80
}

/// The characters Rust reads as white space besides ASCII's (Pattern_White_Space).
fn is_unicode_space(c: char) -> bool {
    matches!(
        c,
        '\u{85}' | '\u{200e}' | '\u{200f}' | '\u{2028}' | '\u{2029}'
    )
}

impl Lexer<'_> {
    fn emit(&mut self, kind: SyntaxKind, start: usize) {
        self.after_dot = kind == k::DOT;
        self.lx.emit(kind, start);
    }

    fn next(&mut self) {
        let start = self.lx.pos;
        if matches!(self.lx.at(0), b'/' | b'#') && self.comment(start) {
            return;
        }
        let lx = &mut self.lx;
        let c = lx.at(0);
        match c {
            b' ' | b'\t' | 0x0b | 0x0c | b'\n' | b'\r' => {
                lx.blank(k::WHITESPACE, k::NEWLINE, parse::is_blank_form);
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => self.word(start),
            b'0'..=b'9' => self.number(start),
            b'"' => {
                self.string(start, start + 1);
            }
            b'\'' => self.quote(start),
            b'/' => match lx.at(1) {
                b'=' => self.op(start, 2),
                _ => self.op(start, 1),
            },
            b'{' => self.single(start, k::L_BRACE),
            b'}' => self.single(start, k::R_BRACE),
            b'(' => self.single(start, k::L_PAREN),
            b')' => self.single(start, k::R_PAREN),
            b'[' => self.single(start, k::L_BRACKET),
            b']' => self.single(start, k::R_BRACKET),
            b';' => self.single(start, k::SEMI),
            b',' => self.single(start, k::COMMA),
            b'#' => self.single(start, k::POUND),
            b'$' => self.single(start, k::DOLLAR),
            b'?' => self.single(start, k::QUESTION),
            b'@' => self.single(start, k::AT),
            b'~' => self.single(start, k::TILDE),
            b'<' => self.single(start, k::LT),
            b'>' => self.single(start, k::GT),
            b'&' => self.single(start, k::AMP),
            b'|' => self.single(start, k::PIPE),
            b'.' => {
                let (n, kind) = match (lx.at(1), lx.at(2)) {
                    (b'.', b'.') => (3, k::DOT_DOT_DOT),
                    (b'.', b'=') => (3, k::DOT_DOT_EQ),
                    (b'.', _) => (2, k::DOT_DOT),
                    _ => (1, k::DOT),
                };
                lx.pos += n;
                self.emit(kind, start);
            }
            b':' => {
                let (n, kind) = if lx.at(1) == b':' {
                    (2, k::COLON_COLON)
                } else {
                    (1, k::COLON)
                };
                lx.pos += n;
                self.emit(kind, start);
            }
            b'-' => match lx.at(1) {
                b'>' => {
                    lx.pos += 2;
                    self.emit(k::ARROW, start);
                }
                b'=' => self.op(start, 2),
                _ => self.op(start, 1),
            },
            b'=' => match lx.at(1) {
                b'>' => {
                    lx.pos += 2;
                    self.emit(k::FAT_ARROW, start);
                }
                b'=' => self.op(start, 2),
                _ => self.single(start, k::ASSIGN),
            },
            b'!' => {
                if lx.at(1) == b'=' {
                    self.op(start, 2);
                } else {
                    self.single(start, k::BANG);
                }
            }
            b'+' | b'*' | b'%' | b'^' => {
                let n = if lx.at(1) == b'=' { 2 } else { 1 };
                self.op(start, n);
            }
            c if c >= 0x80 => self.non_ascii(start),
            _ => {
                lx.pos += 1;
                self.unknown(start);
            }
        }
    }

    fn single(&mut self, start: usize, kind: SyntaxKind) {
        self.lx.pos += 1;
        self.emit(kind, start);
    }

    fn op(&mut self, start: usize, len: usize) {
        self.lx.pos += len;
        self.emit(k::OPERATOR, start);
    }

    fn unknown(&mut self, start: usize) {
        self.lx
            .error(start, "unknown-character", "unexpected character");
        self.emit(k::UNKNOWN, start);
    }

    fn non_ascii(&mut self, start: usize) {
        let lx = &mut self.lx;
        let Some(c) = lx.peek() else { return };
        if c.is_alphabetic() {
            self.word(start);
        } else if is_unicode_space(c) {
            lx.pos += c.len_utf8();
            lx.eat_while(is_unicode_space);
            self.lx.emit(k::WHITESPACE, start);
        } else {
            lx.pos += c.len_utf8();
            self.unknown(start);
        }
    }

    /// A name, a keyword, a raw name (`r#a`), or a literal that starts with a letter (`r"x"`,
    /// `b'x'`, `br#"x"#`, `c"x"`).
    fn word(&mut self, start: usize) {
        let b = self.lx.src.as_bytes();
        match (b[start], b.get(start + 1).copied().unwrap_or(0)) {
            (b'b', b'\'') => return self.byte_char(start),
            (b'b' | b'c', b'"') => {
                self.string(start, start + 2);
                return;
            }
            (b'r', b'"' | b'#') => {
                if self.raw_string(start, start + 1) {
                    return;
                }
                // `r#name`
                if b.get(start + 2).is_some_and(|&c| is_ident_start(c)) {
                    self.lx.pos = start + 2;
                    self.ident_rest();
                    return self.emit(k::IDENTIFIER, start);
                }
            }
            (b'b' | b'c', b'r')
                if matches!(b.get(start + 2), Some(b'"' | b'#'))
                    && self.raw_string(start, start + 2) =>
            {
                return;
            }
            _ => {}
        }
        self.lx.pos = start;
        self.ident_rest();
        let text = &self.lx.src[start..self.lx.pos];
        let kind = if text.len() <= 8 {
            keyword(text)
        } else {
            k::IDENTIFIER
        };
        self.emit(kind, start);
    }

    fn ident_rest(&mut self) {
        let b = self.lx.src.as_bytes();
        let mut i = self.lx.pos;
        while i < b.len() {
            let c = b[i];
            if c < 0x80 {
                if !is_ident_part(c) {
                    break;
                }
                i += 1;
            } else {
                let ch = self.lx.src[i..].chars().next().unwrap_or(' ');
                if !(ch.is_alphanumeric() || ch == '\u{b7}') {
                    break;
                }
                i += ch.len_utf8();
            }
        }
        self.lx.pos = i;
    }

    /// A raw string whose `r` ends at `after_r` and whose quote follows `#`s; `false` (nothing
    /// scanned) when there is no quote after the hashes.
    fn raw_string(&mut self, start: usize, after_r: usize) -> bool {
        let b = self.lx.src.as_bytes();
        let hashes = b[after_r..].iter().take_while(|&&c| c == b'#').count();
        if b.get(after_r + hashes) != Some(&b'"') {
            return false;
        }
        let mut closer = vec![b'"'];
        closer.resize(1 + hashes, b'#');
        match parse::raw_end(b, after_r + hashes + 1, &closer) {
            Some(end) => self.lx.pos = end,
            None => {
                self.lx.pos = b.len();
                self.lx.error(
                    start,
                    "unterminated-string",
                    "unterminated raw string literal",
                );
            }
        }
        self.emit(k::RAW_STRING, start);
        true
    }

    /// A string whose opening quote ends at `body`.
    fn string(&mut self, start: usize, body: usize) {
        let (end, closed) = self.string.scan(self.lx.src, body - 1, false);
        self.lx.pos = end;
        if !closed {
            self.lx
                .error(start, "unterminated-string", "unterminated string literal");
        }
        self.emit(k::STRING, start);
    }

    /// `b'x'`.
    fn byte_char(&mut self, start: usize) {
        self.lx.pos = start + 1;
        self.char_literal(start);
    }

    /// The char literal whose quote is at the position.
    fn char_literal(&mut self, start: usize) {
        let b = self.lx.src.as_bytes();
        let mut i = self.lx.pos + 1;
        if b.get(i) == Some(&b'\\') {
            i += 2;
        }
        // up to the closing quote, at most a line
        while i < b.len() && b[i] != b'\'' && b[i] != b'\n' {
            i += 1;
        }
        if b.get(i) == Some(&b'\'') {
            self.lx.pos = i + 1;
            self.emit(k::CHAR, start);
        } else {
            self.lx.pos = (self.lx.pos + 1).min(b.len());
            self.unknown(start);
        }
    }

    /// `'a'` is a char, `'a` a lifetime.
    fn quote(&mut self, start: usize) {
        let src = self.lx.src;
        let b = src.as_bytes();
        match b.get(start + 1) {
            Some(b'\\') => self.char_literal(start),
            Some(&c) if c != b'\'' => {
                let ch = src[start + 1..].chars().next().unwrap_or(' ');
                let after = start + 1 + ch.len_utf8();
                if b.get(after) == Some(&b'\'') {
                    self.lx.pos = after + 1;
                    self.emit(k::CHAR, start);
                } else if is_ident_start(c) {
                    self.lx.pos = start + 1;
                    self.ident_rest();
                    self.emit(k::LIFETIME, start);
                } else {
                    self.lx.pos = start + 1;
                    self.unknown(start);
                }
            }
            _ => {
                self.lx.pos = start + 1;
                self.unknown(start);
            }
        }
    }

    /// A comment by the grammar's rows at `start`: a doc comment (`///`, `//!`, `/** */`, `/*! */`) or a
    /// plain one; `false` when none starts here.
    fn comment(&mut self, start: usize) -> bool {
        let rest = &self.lx.src[start..];
        let Some((_, len)) = self.trivia.scan(self.lx.src, rest, start) else {
            return false;
        };
        let t = &rest.as_bytes()[..len];
        // `#![attr]` at the start of the file is an attribute, not a shebang line
        if t.starts_with(b"#!") && rest[2..].trim_start().starts_with('[') {
            return false;
        }
        let block = t.starts_with(b"/*");
        if block && self.trivia.block_end(rest).is_none() {
            self.lx
                .error(start, "unterminated-comment", "unterminated block comment");
        }
        let doc = if block {
            (t.starts_with(b"/**") && !t.starts_with(b"/***") && t != b"/**/")
                || t.starts_with(b"/*!")
        } else {
            (t.starts_with(b"///") && !t.starts_with(b"////")) || t.starts_with(b"//!")
        };
        self.lx.pos = start + len;
        self.emit(if doc { k::DOC_COMMENT } else { k::COMMENT }, start);
        true
    }

    fn number(&mut self, start: usize) {
        let b = self.lx.src.as_bytes();
        let mut i = start;
        let mut float = false;
        if self.after_dot {
            while b.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
            self.lx.pos = i;
            return self.emit(k::INTEGER, start);
        }
        let radix = b[i] == b'0' && matches!(b.get(i + 1), Some(b'x' | b'o' | b'b'));
        if radix {
            i += 2;
            while b
                .get(i)
                .is_some_and(|c| c.is_ascii_hexdigit() || *c == b'_')
            {
                i += 1;
            }
        } else {
            let digits = |mut i: usize| {
                while b.get(i).is_some_and(|c| c.is_ascii_digit() || *c == b'_') {
                    i += 1;
                }
                i
            };
            i = digits(i);
            if b.get(i) == Some(&b'.') {
                let next = b.get(i + 1).copied().unwrap_or(0);
                if next.is_ascii_digit() {
                    i = digits(i + 1);
                    float = true;
                } else if next != b'.' && !is_ident_start(next) {
                    i += 1;
                    float = true;
                }
            }
            if matches!(b.get(i), Some(b'e' | b'E')) {
                let mut j = i + 1;
                if matches!(b.get(j), Some(b'+' | b'-')) {
                    j += 1;
                }
                if b.get(j).is_some_and(|c| c.is_ascii_digit() || *c == b'_') {
                    i = digits(j);
                    float = true;
                }
            }
        }
        // the suffix (`u8`, `f32`, `_usize`)
        while b.get(i).is_some_and(|&c| is_ident_part(c)) {
            i += 1;
        }
        self.lx.pos = i;
        self.emit(if float { k::FLOAT } else { k::INTEGER }, start);
    }
}

/// The token kind of a word: a keyword's own, `Boolean` for `true` and `false`, `Underscore` for
/// `_`, else `Identifier`.
fn keyword(s: &str) -> SyntaxKind {
    match s {
        "as" => k::AS,
        "break" => k::BREAK,
        "const" => k::CONST,
        "continue" => k::CONTINUE,
        "crate" => k::CRATE,
        "else" => k::ELSE,
        "enum" => k::ENUM,
        "extern" => k::EXTERN,
        "fn" => k::FN,
        "for" => k::FOR,
        "if" => k::IF,
        "impl" => k::IMPL,
        "in" => k::IN,
        "let" => k::LET,
        "loop" => k::LOOP,
        "match" => k::MATCH,
        "mod" => k::MOD,
        "move" => k::MOVE,
        "mut" => k::MUT,
        "pub" => k::PUB,
        "ref" => k::REF,
        "return" => k::RETURN,
        "self" => k::SELF_VALUE,
        "Self" => k::SELF_TYPE,
        "static" => k::STATIC,
        "struct" => k::STRUCT,
        "super" => k::SUPER,
        "trait" => k::TRAIT,
        "type" => k::TYPE,
        "unsafe" => k::UNSAFE,
        "use" => k::USE,
        "where" => k::WHERE,
        "while" => k::WHILE,
        "true" | "false" => k::BOOLEAN,
        "_" => k::UNDERSCORE,
        _ => k::IDENTIFIER,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(src: &str) -> Vec<(SyntaxKind, &str)> {
        let (tokens, _) = lex(src);
        tokens
            .iter()
            .filter(|t| !core_syntax::kind::token_in_mask(k::TRIVIA_MASK, t.kind))
            .map(|t| (t.kind, &src[t.start..t.end]))
            .collect()
    }

    #[test]
    fn every_byte_is_in_a_token() {
        let src = "#!/x\nfn a<'a>(x: &'a str) -> r#type { b'x' + 1.5e3f32 + 0x1_f.max(1..2) /* /* n */ */ \"s\\\"\" r#\"a\"#; '\\u{1}' é }\r\n";
        let (tokens, errors) = lex(src);
        let joined: String = tokens.iter().map(|t| &src[t.start..t.end]).collect();
        assert_eq!(joined, src);
        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn numbers_and_fields() {
        let k: Vec<_> = kinds("1.0 1. 1..2 1.max x.0.1 1e5 0xfe_u8")
            .iter()
            .map(|t| t.0)
            .collect();
        assert_eq!(
            k,
            [
                k::FLOAT,
                k::FLOAT,
                k::INTEGER,
                k::DOT_DOT,
                k::INTEGER,
                k::INTEGER,
                k::DOT,
                k::IDENTIFIER,
                k::IDENTIFIER,
                k::DOT,
                k::INTEGER,
                k::DOT,
                k::INTEGER,
                k::FLOAT,
                k::INTEGER,
                k::EOF
            ]
        );
    }

    #[test]
    fn a_quote_is_a_char_or_a_lifetime() {
        let k: Vec<_> = kinds("'a' 'a 'static '\\n' b'x' '_ '1'")
            .iter()
            .map(|t| t.0)
            .collect();
        assert_eq!(
            k,
            [
                k::CHAR,
                k::LIFETIME,
                k::LIFETIME,
                k::CHAR,
                k::CHAR,
                k::LIFETIME,
                k::CHAR,
                k::EOF
            ]
        );
    }
}
