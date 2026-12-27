use core_config::OptionValue;
use core_syntax::SyntaxNode;
use lang_css::Dialect;
use provider_api::LanguageProvider;
use provider_api::format_testing::{
    Formatting, assert_file_names, assert_formats, assert_lossless, check_corpus,
};

const CSS: &str = "@charset \"utf-8\";\n@import url(foo.css) screen;\n:root { --x: ; --y: {a:b}; --z: 1px }\n\
a:hover, a > b[href^='x'] { color: red !important; margin: -.5em 0 +1e3px; background: url( a.png ) }\n\
@media (min-width: 40em) and (max-width:60em) { .a { b: c } }\n\
@font-face { src: url(\"a.woff2\") format('woff2'); unicode-range: U+0025-00FF, u+4?? }\n\
/* c */ .b::before { content: \"\\\"\"; width: calc(1px + (2px * 3)) }\n";

const SCSS: &str = "@use 'sass:math';\n$map: (a: 1, b: (c: 2)) !default;\n// line\n\
@mixin m($a, $b: 2) { width: math.div($a, $b); &:hover { color: red } }\n\
.a-#{$x} { @include m(1, 2); font: { family: x; size: 1px } @extend %p; }\n\
@if $a == 1 { a: b } @else if $a { c: d } @else { e: f }\n@each $k, $v in $map { .#{$k} { v: $v } }\n";

const LESS: &str = "@color: #4D926F; @detached: { background: red; };\n// line\n\
.bordered(@width: 2px; @style: solid) { border: @width @style }\n\
.a when (@mode = huge) { .bordered(4px; dashed); @r: { x: y }; @detached(); }\n\
.b:extend(.a all) { width: ~\"calc(100% - @{w})\"; @{prop}-suffix: 1; color: @@name }\n\
@import (reference) \"foo\";\n.@{name} { a: b }\n";

const CSS_OUT: &str = r#"@charset "utf-8";
@import url(foo.css) screen;
:root {
  --x: ;
  --y: {
    a: b;
  };
  --z: 1px;
}
a:hover,
a > b[href^="x"] {
  color: red !important;
  margin: -0.5em 0 +1e3px;
  background: url(a.png);
}
@media (min-width: 40em) and (max-width: 60em) {
  .a {
    b: c;
  }
}
@font-face {
  src: url("a.woff2") format("woff2");
  unicode-range: U+0025-00FF, u+4??;
}
/* c */
.b::before {
  content: '"';
  width: calc(1px + (2px * 3));
}
"#;

const SCSS_OUT: &str = r#"@use "sass:math";
$map: (
  a: 1,
  b: (
    c: 2,
  ),
) !default;
// line
@mixin m($a, $b: 2) {
  width: math.div($a, $b);
  &:hover {
    color: red;
  }
}
.a-#{$x} {
  @include m(1, 2);
  font: {
    family: x;
    size: 1px;
  }
  @extend %p;
}
@if $a == 1 {
  a: b;
} @else if $a {
  c: d;
} @else {
  e: f;
}
@each $k, $v in $map {
  .#{$k} {
    v: $v;
  }
}
"#;

const LESS_OUT: &str = r#"@color: #4d926f;
@detached: {
  background: red;
};
// line
.bordered(@width: 2px; @style: solid) {
  border: @width @style;
}
.a when (@mode = huge) {
  .bordered(4px; dashed);
  @r: {
    x: y;
  };
  @detached();
}
.b:extend(.a all) {
  width: ~"calc(100% - @{w})";
  @{prop}-suffix: 1;
  color: @@name;
}
@import (reference) "foo";
.@{name} {
  a: b;
}
"#;

fn parse(dialect: Dialect, text: &str) -> (SyntaxNode, usize, provider_api::ParserProvider) {
    let p = lang_css::provider(dialect);
    let parsed = assert_lossless(&p, "x", text);
    (parsed.tree, parsed.errors.len(), p)
}

/// The kinds of the statements of the stylesheet.
fn statements(dialect: Dialect, text: &str) -> (Vec<String>, usize) {
    let (tree, errors, p) = parse(dialect, text);
    let names = tree
        .children()
        .map(|n| p.grammar().name(n.kind()).to_string())
        .collect();
    (names, errors)
}

#[test]
fn samples_parse_without_errors() {
    for (dialect, text) in [
        (Dialect::Css, CSS),
        (Dialect::Scss, SCSS),
        (Dialect::Less, LESS),
    ] {
        assert_eq!(parse(dialect, text).1, 0, "{dialect:?}");
    }
}

#[test]
fn statement_kinds() {
    let (kinds, errors) = statements(
        Dialect::Less,
        "@v: 1; a:hover { b: c } @media x { } .m(); d: e; @{p}: f; --x: {a;b} ; ;",
    );
    // Bare `;` are tokens, not nodes.
    assert_eq!(
        kinds,
        [
            "AtRule",
            "Rule",
            "AtRule",
            "Statement",
            "Declaration",
            "Declaration",
            "Declaration"
        ]
    );
    assert_eq!(errors, 0);
}

#[test]
fn dialect_tokens() {
    // `//` is a comment in SCSS and Less only; plain CSS reads two delimiters.
    for (dialect, kinds) in [(Dialect::Css, 2), (Dialect::Scss, 0)] {
        let (tree, _, p) = parse(dialect, "a { b: c } // d { e }\n");
        let delims = tree
            .descendants_with_tokens()
            .filter(|e| p.grammar().name(e.kind()) == "Delim")
            .count();
        assert_eq!(delims, kinds, "{dialect:?}");
    }
}

#[test]
fn errors_stay_in_their_statement() {
    for (text, rules) in [
        ("a { b: (c; } d { e: f }", 1),
        ("a ) b { c: d } e { f: g }", 1),
        ("a { b: \"x\n c: d } e { f: g }", 2),
        ("a { b: c } } d { e: f }", 2),
        ("a { b: c", 1),
        ("a { b: c /* x", 1),
        ("a { b: [c } d { e: f }", 1),
    ] {
        let (tree, errors, p) = parse(Dialect::Css, text);
        assert!(errors > 0, "{text}");
        let count = tree
            .children()
            .filter(|n| p.grammar().name(n.kind()) == "Rule")
            .count();
        assert!(count >= rules, "{text}: {count} rules");
    }
}

#[test]
fn every_prefix_round_trips() {
    for (dialect, text) in [
        (Dialect::Css, CSS),
        (Dialect::Scss, SCSS),
        (Dialect::Less, LESS),
    ] {
        for end in (0..=text.len()).filter(|&i| text.is_char_boundary(i)) {
            parse(dialect, &text[..end]);
        }
    }
}

#[test]
fn deep_nesting_is_an_error() {
    let deep = format!("{}{}", "a{".repeat(300), "}".repeat(300));
    assert!(parse(Dialect::Css, &deep).1 > 0);
    let deep = format!("a:{}{}", "(".repeat(300), ")".repeat(300));
    assert!(parse(Dialect::Css, &format!("a {{ {deep} }}")).1 > 0);
}

/// Prettier's output for the samples.
#[test]
fn formats_like_prettier() {
    for (dialect, file, text, expected) in [
        (Dialect::Css, "a.css", CSS, CSS_OUT),
        (Dialect::Scss, "a.scss", SCSS, SCSS_OUT),
        (Dialect::Less, "a.less", LESS, LESS_OUT),
    ] {
        assert_eq!(
            assert_formats(lang_css::provider(dialect), file, text),
            expected
        );
    }
}

/// Signs are joined and split, which changes the token count: the check compares values.
#[test]
fn signs_join_and_split() {
    let out = assert_formats(
        lang_css::provider(Dialect::Css),
        "a.css",
        "a { b: func(+ 20px, + 20px) round(1.5) +2 1px -2px; c: 1px - 2px }\n",
    );
    assert_eq!(
        out,
        "a {\n  b: func(+20px, +20px) round(1.5) + 2 1px -2px;\n  c: 1px - 2px;\n}\n"
    );
}

/// The blank that closes an escape (`\32 `) stays when the selector breaks at the next blank.
#[test]
fn an_escape_blank_survives_a_line_break() {
    let text = "@c (w) {\n  .\\32    xl\\:list-group-horizontal > .list-group-item:first-child:not(:last-child) {\n  }\n}\n";
    let out = assert_formats(lang_css::provider(Dialect::Css), "a.css", text);
    assert!(out.contains("\\32 \n") || out.contains("\\32  xl"), "{out}");
}

/// A comma that ends a value is a token of it (`var(--a,)` has an empty fallback).
#[test]
fn a_trailing_comma_of_a_value_stays() {
    let text = "a {\n  --a: red,;\n  --b: var(--f,);\n  --c: ,;\n}\n";
    assert_eq!(
        assert_formats(lang_css::provider(Dialect::Css), "a.css", text),
        text
    );
}

/// A trailing comma of an SCSS list or variable has no use and goes.
#[test]
fn an_scss_trailing_comma_goes() {
    let out = assert_formats(
        lang_css::provider(Dialect::Scss),
        "a.scss",
        "$a: 1px, 2px,;\na {\n  margin: 1px, 2px,;\n}\n",
    );
    assert_eq!(out, "$a: 1px, 2px;\na {\n  margin: 1px, 2px;\n}\n");
}

/// Less inline JavaScript with its own `//` comments and braces is kept as written.
#[test]
fn less_inline_javascript_is_kept() {
    let text = ".m() {\n  @f: ~`(function() {\n  // a / b\n  var a = {x: 1};\n})()`;\n}\n";
    assert_eq!(
        assert_formats(lang_css::provider(Dialect::Less), "a.less", text),
        text
    );
}

/// The case of a property name is a key where `@map[key]` looks it up (a detached ruleset, a mixin) or
/// JavaScript reads it (`:export`); in other rules it is lowercase.
#[test]
fn property_names_that_are_keys_keep_their_case() {
    let text = "@m: {\n  myKey: 1;\n}\n.mix() {\n  myKey: 2;\n}\n:export {\n  nest: {\n    myKey: 3;\n  }\n}\n";
    assert_eq!(
        assert_formats(lang_css::provider(Dialect::Less), "a.less", text),
        text.replacen("}\n.mix", "};\n.mix", 1)
    );
    assert_eq!(
        assert_formats(
            lang_css::provider(Dialect::Less),
            "a.less",
            ".a {\n  myKey: 1;\n}\n"
        ),
        ".a {\n  mykey: 1;\n}\n"
    );
}

/// The argument of `selector()` in `@supports` is a selector: `:after` and `ns|*` are not spaced.
#[test]
fn the_selector_function_of_supports_keeps_its_argument() {
    let text = "@supports selector(:after) and selector(ns|*) {\n  a {\n    b: c;\n  }\n}\n";
    assert_eq!(
        assert_formats(lang_css::provider(Dialect::Css), "a.css", text),
        text
    );
    let text = "@supports selector(\n:focus // c\n) {\n  a {\n    b: c;\n  }\n}\n";
    assert_eq!(
        assert_formats(lang_css::provider(Dialect::Less), "a.less", text),
        text.replace(") {", ")\n{")
    );
}

/// SCSS interpolation nests inside a string: its own quotes do not end the string.
#[test]
fn scss_interpolation_nests_in_strings() {
    let text = "a {\n  b: \"x #{call(\"\")} y\";\n}\n";
    assert_eq!(
        assert_formats(lang_css::provider(Dialect::Scss), "a.scss", text),
        text
    );
}

#[test]
fn file_names() {
    assert_file_names(
        &lang_css::provider(Dialect::Css),
        &["a.css", "x/B.CSS"],
        &["a.scss", "a.less"],
    );
    assert_file_names(&lang_css::provider(Dialect::Scss), &["a.scss"], &["a.css"]);
    assert_file_names(&lang_css::provider(Dialect::Less), &["a.less"], &["a.css"]);
    assert_eq!(lang_css::provider(Dialect::Less).config_base(), Some("css"));
    assert_eq!(lang_css::provider(Dialect::Css).config_base(), None);
}

/// Real-world CSS, SCSS and Less (`bash tests/conformance/fetch-css-corpus.sh` first): every file
/// parses without errors and formats as itself.
///
/// `cargo test --profile corpus -p lang-css --test integration -- --ignored --nocapture conformance`
#[test]
#[ignore = "needs the corpus: bash tests/conformance/fetch-css-corpus.sh"]
fn conformance() {
    for (dialect, file, ext) in [
        (Dialect::Css, "a.css", "css"),
        (Dialect::Scss, "a.scss", "scss"),
        (Dialect::Less, "a.less", "less"),
    ] {
        // The real projects only: Prettier's fixtures hold deliberate errors and mixed dialects.
        let mut count = 0;
        for repo in [
            "bootstrap",
            "bulma",
            "ant-design",
            "Semantic-UI",
            "normalize.css",
            "docusaurus",
        ] {
            let corpus = format!("css/{repo}");
            let (n, unparsed) = check_corpus(lang_css::provider(dialect), file, &corpus, &[ext]);
            assert!(unparsed.is_empty(), "{repo} {ext}: {unparsed:?}");
            count += n;
        }
        assert!(count > 0, "{ext}");
    }
}

fn format_with(file: &'static str, input: &str, options: &[(&'static str, OptionValue)]) -> String {
    let dialect = if file.ends_with("scss") {
        Dialect::Scss
    } else {
        Dialect::Css
    };
    let mut subject = Formatting::new(lang_css::provider(dialect), file);
    subject.options = options.to_vec();
    core_format::testing::assert_formats(&subject, input)
}

#[test]
fn rules_values_comments_and_ignore() {
    for (input, expected) in [
        (
            "a{color:red;;}\n\n\n\nb{}\n",
            "a {\n  color: red;\n}\n\nb {\n}\n",
        ),
        (
            "/* prettier-ignore */\na   {b:c}\nd{e:f}\n",
            "/* prettier-ignore */\na   {b:c}\nd {\n  e: f;\n}\n",
        ),
        (
            "a {\n  /* sudsy-ignore */\n  b:   c;\n  d:   e;\n}\n",
            "a {\n  /* sudsy-ignore */\n  b:   c;\n  d: e;\n}\n",
        ),
        (
            "a { /* c */ b: c; /* t */\n\n\n  /* d */\n\n  e: f\n}\n",
            "a {\n  /* c */\n  b: c; /* t */\n\n  /* d */\n\n  e: f;\n}\n",
        ),
        (
            "a::before,a:HOVER>b+c~d  e{margin:-.5em auto 0 0.0px;width:calc(1px+2px*3)}\n",
            "a::before,\na:hover > b + c ~ d e {\n  margin: -0.5em auto 0 0px;\n  width: calc(1px+2px * 3);\n}\n",
        ),
        (
            "a[ href = x ]:nth-child(2N+1):not(.b,.c){COLOR:#FFF!IMPORTANT}\n",
            "a[href=\"x\"]:nth-child(2n + 1):not(.b, .c) {\n  color: #fff !important;\n}\n",
        ),
        (
            "a{--a:in oklab,!important}\n",
            "a {\n  --a: in oklab, !important;\n}\n",
        ),
        (
            "@media (min-width:100px) and (max-width:200px){a{b:c}}\n@import url('a.css') screen;\n",
            "@media (min-width: 100px) and (max-width: 200px) {\n  a {\n    b: c;\n  }\n}\n@import url(\"a.css\") screen;\n",
        ),
        (
            "a{transition:opacity .3s ease,transform .3s ease;font-family:a,b;--x:1px  2px}\n",
            "a {\n  transition:\n    opacity 0.3s ease,\n    transform 0.3s ease;\n  font-family: a, b;\n  --x: 1px 2px;\n}\n",
        ),
        (
            "a{b:c;/* x */;/* y */\n;d:e}\n/* z */;\n",
            "a {\n  b: c; /* x */\n  ; /* y */\n  d: e;\n}\n/* z */\n;\n",
        ),
        (
            "a{grid-template-areas:\"a b\"\n\"c d\";background:url(a.png)no-repeat}\n",
            "a {\n  grid-template-areas:\n    \"a b\"\n    \"c d\";\n  background: url(a.png) no-repeat;\n}\n",
        ),
    ] {
        assert_eq!(format_with("a.css", input, &[]), expected, "{input}");
    }
}

/// Comments after an at-rule's name, in its parameters and after a property's colon print as a
/// fixed point (the shared checks format the output again).
#[test]
fn comments_in_at_rules_and_values_are_stable() {
    for (file, input, expected) in [
        (
            "a.scss",
            "@at-root // c\n.a {\n}\n",
            "@at-root // c\n.a {\n}\n",
        ),
        (
            "a.scss",
            "@import // c\n\"a\",\n  \"b\";\n",
            "@import // c\n\"a\", \"b\";\n",
        ),
        (
            "a.css",
            "@import /* a */\n  /* b */ url(a.css);\n",
            "@import /* a */ /* b */ url(a.css);\n",
        ),
        (
            "a.scss",
            "@supports (a: b // c\n) {\n}\n",
            "@supports (a: b) // c\n{\n}\n",
        ),
        (
            "a.scss",
            "a {\n  b:\n    // c\n    // d\n\n    e(f);\n}\n",
            "a {\n  b: // c\n    // d\n    e(f);\n}\n",
        ),
    ] {
        assert_eq!(format_with(file, input, &[]), expected, "{input}");
    }
}

/// The safety check accepts `1.e1` as the number `1e1` and a quoted attribute value in its case.
#[test]
fn exponent_after_a_dot_and_attribute_value_case() {
    for (input, expected) in [
        ("a{b:1.e1 1.E+2}\n", "a {\n  b: 1e1 1e2;\n}\n"),
        ("a[HREF=Keep]{}\n", "a[HREF=\"Keep\"] {\n}\n"),
    ] {
        assert_eq!(format_with("a.css", input, &[]), expected, "{input}");
    }
}

/// `py0.5` lexes as `py0` and `.5`: the number stays attached as written, at every format.
#[test]
fn number_attached_to_a_word_stays() {
    for input in [
        "a {\n  --x: py0.5 text-0.875em;\n}\n",
        "a {\n  --x: p1.50 b-.5;\n}\n",
    ] {
        assert_eq!(format_with("a.css", input, &[]), input, "{input}");
    }
}

#[test]
fn options() {
    let single = [("single_quote", OptionValue::Bool(true))];
    assert_eq!(
        format_with("a.css", "a{b:\"x\";c:'y';d:\"it's\"}[a=\"b\"]{}\n", &single),
        "a {\n  b: 'x';\n  c: 'y';\n  d: \"it's\";\n}\n[a='b'] {\n}\n"
    );
    let none = [("max_blank_lines", OptionValue::Int(0))];
    assert_eq!(
        format_with("a.css", "a{}\n\n\nb{}\n", &none),
        "a {\n}\nb {\n}\n"
    );
    let tabs = [("indent_style", OptionValue::String("tab".into()))];
    assert_eq!(
        format_with("a.scss", "a{b:c}\n", &tabs),
        "a {\n\tb: c;\n}\n"
    );
}

#[test]
fn a_less_mixin_named_by_a_number_is_called_as_written() {
    let src = ".a {\n  .3D(@a, @b);\n  .3();\n}\n";
    assert_eq!(
        assert_formats(lang_css::provider(Dialect::Less), "a.less", src),
        src
    );
}

#[test]
fn a_less_mixin_call_argument_keeps_its_unit_case() {
    // The argument can name a class (`.what--1X`), so its spelling is not ours to change.
    let src = ".c {\n  .m(1X);\n  .m(1.0Px, 2E3);\n}\n";
    assert_eq!(
        assert_formats(lang_css::provider(Dialect::Less), "a.less", src),
        src
    );
}

#[test]
fn a_less_dollar_interpolation_is_not_a_rule() {
    let src = ".test {\n  ${prop-name}: red;\n}\n";
    assert_eq!(
        assert_formats(lang_css::provider(Dialect::Less), "a.less", src),
        src
    );
}
