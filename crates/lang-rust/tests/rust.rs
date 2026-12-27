use core_syntax::{SyntaxElement, SyntaxNode};
use provider_api::LanguageProvider;
use provider_api::format_testing::{assert_lossless, check_corpus};

fn provider() -> impl LanguageProvider {
    lang_rust::provider()
}

/// The tree without trivia: nodes as `Name[children]`, tokens as their text.
fn shape(node: &SyntaxNode) -> String {
    let g = core_syntax::grammars::RUST.get();
    let parts: Vec<String> = (node.children_with_tokens())
        .filter_map(|e| match e {
            SyntaxElement::Node(n) => Some(shape(&n)),
            SyntaxElement::Token(t) if g.is_trivia(t.kind()) || t.text().is_empty() => None,
            SyntaxElement::Token(t) => Some(t.text().to_string()),
        })
        .collect();
    format!("{}[{}]", g.name(node.kind()), parts.join(" "))
}

/// The shape of `text` (the `SourceFile` node's own brackets left off) and the messages of its
/// errors; the text must print back as written.
#[track_caller]
fn parse(text: &str) -> (String, Vec<String>) {
    let r = assert_lossless(&provider(), "a.rs", text);
    let s = shape(&r.tree);
    let s = s
        .strip_prefix("SourceFile[")
        .and_then(|s| s.strip_suffix(']'))
        .unwrap();
    (
        s.to_string(),
        r.errors.into_iter().map(|e| e.message).collect(),
    )
}

#[test]
fn a_function_and_its_parts() {
    let (s, errors) = parse("fn f(a: u8) -> u8 { a + 1 }");
    assert_eq!(
        s,
        "FnItem[fn f ParamList[( Param[a : u8] )] RetType[-> u8] Block[{ ExprStmt[BinaryExpr[a + 1]] }]]"
    );
    assert!(errors.is_empty());
}

/// The shape of a text that parses without errors.
#[track_caller]
fn ok(text: &str) -> String {
    let (s, errors) = parse(text);
    assert!(errors.is_empty(), "{text:?}: {errors:?}");
    s
}

/// The shape of the statements of `fn f() { <text> }`.
#[track_caller]
fn body(text: &str) -> String {
    let s = ok(&format!("fn f() {{ {text} }}"));
    let s = s.split_once("Block[{ ").unwrap().1;
    s.strip_suffix(" }]]").unwrap().to_string()
}

#[test]
fn the_probes_of_every_edition_parse() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/evidence_rust_parsers/probes");
    let mut n = 0;
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "rs") {
            ok(&std::fs::read_to_string(&p).unwrap());
            n += 1;
        }
    }
    assert_eq!(n, 18);
}

#[test]
fn operators_join_touching_angle_brackets_and_ampersands() {
    assert_eq!(
        body("a << b >> c"),
        "ExprStmt[BinaryExpr[BinaryExpr[a << b] >> c]]"
    );
    assert_eq!(body("a >= b"), "ExprStmt[BinaryExpr[a >= b]]");
    assert_eq!(
        body("a && b || c"),
        "ExprStmt[BinaryExpr[BinaryExpr[a && b] || c]]"
    );
    assert_eq!(body("a >>= 1"), "ExprStmt[AssignExpr[a >>= 1]]");
    ok("fn f(x: Vec<Vec<u8>>) -> Option<Vec<u8>> { None }");
    assert_eq!(body("&&x"), "ExprStmt[RefExpr[& RefExpr[& x]]]");
}

#[test]
fn precedence_and_casts() {
    assert_eq!(
        body("1 + 2 * 3"),
        "ExprStmt[BinaryExpr[1 + BinaryExpr[2 * 3]]]"
    );
    assert_eq!(
        body("a as u8 + 1"),
        "ExprStmt[BinaryExpr[CastExpr[a as u8] + 1]]"
    );
    assert_eq!(
        body("a = b = c"),
        "ExprStmt[AssignExpr[a = AssignExpr[b = c]]]"
    );
    assert_eq!(body("..=3"), "ExprStmt[RangeExpr[..= 3]]");
}

#[test]
fn postfix_chains() {
    assert_eq!(body("x.0.1"), "ExprStmt[FieldExpr[FieldExpr[x . 0] . 1]]");
    assert_eq!(body("v[1]"), "ExprStmt[IndexExpr[v [ 1 ]]]");
    ok("fn f() { a.b(c)?.d.await; a.f::<u8>(); }");
}

#[test]
fn block_like_statements_end_where_they_end() {
    let s = body("match x {} -1");
    assert!(s.starts_with("ExprStmt[MatchExpr["), "{s}");
    assert!(s.contains("] ExprStmt[UnaryExpr[- 1]]"), "{s}");
    let s = body("if a { 1 } else { 2 }.f()");
    assert!(s.starts_with("ExprStmt[MethodCallExpr[IfExpr["), "{s}");
    let s = body("let y = if a { 1 } else { 2 } + 3;");
    assert!(s.starts_with("LetStmt[let y = BinaryExpr[IfExpr["), "{s}");
}

#[test]
fn struct_literals_are_not_read_in_conditions() {
    ok("fn f() { if x == (S { a: 1 }) { } for x in xs { } while a < b { } match a { _ => {} } }");
    let s = body("S { a, b: 1, ..d }");
    assert!(
        s.starts_with("ExprStmt[StructExpr[S RecordExprFieldList["),
        "{s}"
    );
}

#[test]
fn patterns() {
    ok(
        "fn f() { let (a, ref mut b, _) = t; let S { x, y: 1..=5, .. } = s; let [first, .., last] = v; }",
    );
    ok(
        "fn f() { match x { A | B => 1, Some(n @ 1..=9) if n > 2 => 2, &(a, b) => 3, -1 => 5, _ => 6 } }",
    );
    ok("fn f() { let Some(x) = o else { return }; if let Some(a) = x && let Ok(b) = y && c { } }");
}

#[test]
fn types() {
    ok(
        "type A = fn(u8) -> u8; type B = for<'a> fn(&'a str) -> &'a str; type C = Box<dyn Fn(u8) + Send + 'static>;",
    );
    ok(
        "type D = *const [u8; 4]; type E = (u8, &'static mut i32); type F = <T as Tr>::Out; type G = !; type H = impl Tr;",
    );
    ok(
        "fn f<'a, T: 'a + ?Sized, const N: usize = 3>(x: &'a [T; N]) where T: Clone, for<'b> &'b T: Tr {}",
    );
}

#[test]
fn items() {
    ok(
        "#![allow(x)]\n//! doc\n#[derive(Debug)] pub(crate) struct S<T>(pub T, u8); struct U; struct V { a: u8, pub b: i8 }",
    );
    ok(
        "enum E { A, B(u8), C { x: u8 }, D = 4 } union U { a: u8 } pub trait Tr: Sized { const N: usize; type T; fn f(&self) -> Self::T; fn g() {} }",
    );
    ok(
        "impl<T> Tr for S<T> where T: Tr { type T = u8; fn f(&self) -> u8 { 0 } } impl !Send for S {}",
    );
    ok(
        "use a::{b, c::*, d as e, self}; use ::f; extern crate g as h; mod m { pub mod n; } extern \"C\" { fn f(x: u8); static S: u8; }",
    );
    ok(
        "const A: u8 = 1; static mut B: u8 = 2; const _: () = (); pub const unsafe extern \"C\" fn f() {} async fn g() {} unsafe impl Send for S {}",
    );
    ok(
        "macro_rules! m { ($a:expr) => { $a + 1 }; } m!(1); m! { x } m![1, 2]; thread_local! { static X: u8 = 0; }",
    );
}

#[test]
fn closures_and_jumps() {
    ok(
        "fn f() { let c = |a, b: u8| a + b; let d = move || -> u8 { 1 }; let e = async move |x| x; let g = || loop { break 'a 1; }; }",
    );
    ok("fn f() { 'outer: loop { continue 'outer; } return; }");
    ok(
        "fn f() { let x = unsafe { 1 }; let y = async { 2 }; let z = const { 3 }; let w = &raw const x; let v = [1; 3]; let u = (1,); }",
    );
}

#[test]
fn literals() {
    ok(
        r####"fn f() { 1_000u32; 0xFFi8; 1e-3; 1.5f32; 'a'; b'a'; b"x"; r#"raw"#; br##"x"##; c"cstr"; "multi
line"; 1..2; 1.max(2); }"####,
    );
}

#[test]
fn a_line_that_starts_with_hash_bang_is_an_attribute_or_a_shebang() {
    assert!(ok("#![allow(x)]\nfn f() {}").starts_with("Attr[# ! TokenTree["));
    assert!(ok("#! [allow(x)]\nfn f() {}").starts_with("Attr["));
    assert!(ok("#!/usr/bin/env run\nfn f() {}").starts_with("FnItem["));
}

#[test]
fn comments_and_trivia_are_kept() {
    ok("/* a /* nested */ b */ fn /* c */ f() {} // end\n/// doc\n#[x] // tail\nfn g() {}\n");
    ok("#!/usr/bin/env run\nfn main() {}\n");
    ok("");
}

#[test]
fn weak_keywords_are_names_unless_a_construct_follows() {
    ok(
        "fn f() { let async = 1; let dyn = 2; let union = 3; let auto = 4; let default = 5; let r#try = 6; async + dyn; }",
    );
    ok("fn f() { try!(x); union(1); }");
    ok("type T = Box<dyn Tr>; union U { a: u8 } default fn g() {}");
}

#[test]
fn a_tilde_is_a_token_in_macros_and_an_error_in_code() {
    ok("m!(a ~ b);");
    let (_, errors) = parse("fn f() { ~x }");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains('~'), "{errors:?}");
}

#[test]
fn a_where_predicate_with_for_and_no_type_is_an_error() {
    let (_, errors) = parse("fn foo()\n    where for<'a>\n{}\n");
    assert!(!errors.is_empty());
}

#[test]
fn an_unclosed_paren_is_reported_and_the_rest_parses() {
    let (s, errors) = parse("fn f() { let x = (1;\nfn g() {}\n");
    assert!(!errors.is_empty());
    assert!(s.contains("FnItem[fn g"), "{s}");
}

#[test]
fn a_stray_closer_is_one_error_and_the_next_item_parses() {
    let (s, errors) = parse("fn f() {} ) fn g() {}");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(s.contains("ERROR[)] FnItem[fn g"), "{s}");
}

#[test]
fn a_damaged_item_leaves_the_others_intact() {
    let (s, errors) = parse("fn a() {}\nstruct S { x: , y: u8 }\nfn b() {}\n");
    assert!(!errors.is_empty());
    assert!(s.starts_with("FnItem[fn a"), "{s}");
    assert!(s.ends_with("fn b ParamList[( )] Block[{ }]]"), "{s}");
}

#[test]
fn deep_nesting_ends_in_an_error_not_a_crash() {
    let text = format!("fn f() {{ {}{} }}", "(".repeat(5000), ")".repeat(5000));
    let (_, errors) = parse(&text);
    assert!(!errors.is_empty());
    parse(&format!("fn f() {{ {} }}", "[".repeat(5000)));
}

#[test]
fn garbage_bytes_round_trip() {
    parse("fn f() { \u{1F600} # @ $ ` \\ }");
    for text in [
        "\"unterminated",
        "/* unterminated",
        "r#\"unterminated",
        "'",
        "b'",
        "0x",
        "1e",
        "r#",
        "#!",
    ] {
        parse(text);
    }
}

#[test]
fn file_names() {
    provider_api::format_testing::assert_file_names(&provider(), &["a.rs"], &["a.rst", "a.toml"]);
}

/// Token soup never stops the parser and always prints back as written (every error leaves a position that moves on).
#[test]
fn random_token_soup_round_trips() {
    let frags = [
        "fn",
        "f",
        "(",
        ")",
        "{",
        "}",
        "[",
        "]",
        "<",
        ">",
        "&",
        "|",
        ";",
        ",",
        ".",
        "..",
        ":",
        "::",
        "->",
        "=>",
        "#",
        "!",
        "?",
        "@",
        "$",
        "~",
        "=",
        "let",
        "if",
        "else",
        "match",
        "struct",
        "impl",
        "use",
        "mod",
        "x",
        "1",
        "'a",
        "\"s\"",
        "pub",
        "where",
        "for",
        "in",
        "loop",
        "move",
        "async",
        "unsafe",
        "extern",
        "macro_rules",
        "dyn",
        "as",
        "mut",
        "ref",
        "_",
        "'",
        "r#\"",
        "/*",
        "//",
        "\n",
        " ",
    ];
    let mut seed: u64 = 0x9E3779B97F4A7C15;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..4000 {
        let mut text = String::new();
        for _ in 0..(next() % 40) {
            text.push_str(frags[(next() >> 8) as usize % frags.len()]);
            text.push(' ');
        }
        parse(&text);
    }
}

/// Every `.rs` file of the pinned corpus (`tests/conformance/fetch-rust-corpus.sh`) prints back byte for byte and keeps
/// its comments; the files that do not parse (pre-1.0 syntax, other languages saved as `.rs`) are listed. The measured parse
/// error set of the 952 files of the evidence list is in docs/ai/design/rust.md.
///
/// `cargo test --profile corpus -p lang-rust --test integration -- --ignored --nocapture conformance`
#[test]
#[ignore = "needs the corpus"]
fn conformance() {
    let (files, unparsed) = check_corpus(lang_rust::provider(), "a.rs", "rust", &["rs"]);
    println!("{files} files, {} with parse errors", unparsed.len());
}

#[test]
fn a_file_stays_as_written_comments_at_its_end_included() {
    for text in [
        "//! doc\nfn f() {}\n// a\n",
        "fn f() {}\n\n/* a\n#[test]\nb */\n",
        "fn f() {\n    /* a\n    b */\n}\n/// d\n",
    ] {
        let out = provider_api::format_testing::assert_formats(lang_rust::provider(), "a.rs", text);
        assert_eq!(out, text);
    }
}

/// `<=` after a cast type is a comparison, not the start of generic arguments.
#[test]
fn a_cast_before_less_or_equal() {
    body("let b = d as usize <= a;");
}
