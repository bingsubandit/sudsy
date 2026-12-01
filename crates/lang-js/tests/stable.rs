//! Inputs whose first format differed from the second (first-use sweep): each is the smallest one
//! that showed it, and `assert_formats` checks that the output is a fixed point.

use core_format::testing::assert_formats;
use provider_api::format_testing::Formatting;

fn fmt(name: &'static str, input: &str) -> String {
    assert_formats(&Formatting::new(lang_js::provider(), name), input)
}

#[test]
fn comments_before_a_leading_semicolon_stay_on_their_lines() {
    assert_eq!(
        fmt(
            "a.ts",
            "const { A } = require(\"async_hooks\") as typeof import(\"async_hooks_async_hooks_async_hooks\")\n// c\n// d\n;(g as any).y = A\n"
        ),
        "const { A } =\n  require('async_hooks') as typeof import('async_hooks_async_hooks_async_hooks');\n// c\n// d\n(g as any).y = A;\n"
    );
}

#[test]
fn a_line_comment_after_the_trailing_comma_of_a_call_with_a_hugging_function_stays() {
    assert_eq!(
        fmt(
            "a.ts",
            "c(() => {}, 10, // ms\n);\nc(d, () => {}, // ms\n);\nc(() => {}, // ms\n1);\n"
        ),
        "c(\n  () => {},\n  10, // ms\n);\nc(\n  d,\n  () => {}, // ms\n);\nc(\n  () => {}, // ms\n  1,\n);\n"
    );
}

#[test]
fn a_first_argument_that_hugs_leaves_room_for_the_others() {
    assert_eq!(
        fmt(
            "a.ts",
            "assert.throws(() => { doSomethingVeryLongHere(argumentNumberOne, argumentNumberTwo) }, errorMatching(Error, { message: \"some long message here to break the line\" }))\n"
        ),
        "assert.throws(\n  () => {\n    doSomethingVeryLongHere(argumentNumberOne, argumentNumberTwo);\n  },\n  errorMatching(Error, { message: 'some long message here to break the line' }),\n);\n"
    );
}

#[test]
fn a_last_arrow_argument_hugs_inside_a_chain_expanded_in_the_source() {
    assert_eq!(
        fmt(
            "a.js",
            "export default()=>{\nent.l(\"\")\n.h(r=>{onClas=[...target.classList].find(name=>name.startsWith(\"animation-\"))\n})\n}"
        ),
        "export default () => {\n  ent.l('').h((r) => {\n    onClas = [...target.classList].find((name) =>\n      name.startsWith('animation-'),\n    );\n  });\n};\n"
    );
}

#[test]
fn a_comment_before_a_jsx_element_does_not_break_its_attributes() {
    assert_eq!(
        fmt(
            "a.jsx",
            "x = (\n  // c\n  <S fallback={null}>\n    <A/>\n  </S>\n);\n"
        ),
        "x = (\n  // c\n  <S fallback={null}>\n    <A />\n  </S>\n);\n"
    );
}

#[test]
fn a_comment_after_the_paren_of_a_jsx_branch_stays_a_comment() {
    assert_eq!(
        fmt(
            "a.jsx",
            "x = p ? null : ( // c\n  <S a=\"b\">\n    <A/>\n  </S>\n);\n"
        ),
        "x = p ? null : (\n  // c\n  <S a=\"b\">\n    <A />\n  </S>\n);\n"
    );
}

#[test]
fn a_comment_after_the_comma_of_a_hugged_first_argument_is_kept() {
    assert_eq!(
        fmt("a.js", "c(() => {}, // ms\n[]);\n"),
        "c(\n  () => {}, // ms\n  [],\n);\n"
    );
}

#[test]
fn a_block_comment_after_the_paren_of_a_jsx_element_moves_to_its_own_line() {
    assert_eq!(
        fmt("a.jsx", "b = ( /* c */\n  <div />\n);\n"),
        "b = (\n  /* c */\n  <div />\n);\n"
    );
}

#[test]
fn a_comment_after_the_comma_of_a_lone_argument_keeps_the_call_on_the_declaration_line() {
    assert_eq!(
        fmt(
            "a.ts",
            "const t = createDynamicTrackingState(\n  false //c\n)\n"
        ),
        "const t = createDynamicTrackingState(\n  false, //c\n);\n"
    );
}

#[test]
fn a_comment_after_the_paren_of_a_declared_value_keeps_the_value_below_the_operator() {
    assert_eq!(
        fmt(
            "a.ts",
            "function f() {\n  const b = (/* c */\n  y as T)\n}\n"
        ),
        "function f() {\n  const b =\n    /* c */\n    y as T;\n}\n"
    );
}

#[test]
fn a_commented_arrow_chain_in_a_unary_keeps_its_indent_on_a_second_format() {
    assert_eq!(
        fmt("a.ts", "void\n  // comment\n  (<T>() => () => 1);\n"),
        "void (\n  // comment\n  <T>() =>\n    () =>\n      1\n);\n"
    );
}

#[test]
fn a_block_comment_on_its_own_line_before_a_declarator_comma_stays_after_the_declarator() {
    assert_eq!(
        fmt(
            "a.js",
            "var a = 1,\n  css = X.CSS\n    /*\n    foo*/,\n  b = 2;\n"
        ),
        "var a = 1,\n  css = X.CSS /*\n    foo*/,\n  b = 2;\n"
    );
}

#[test]
fn a_second_line_comment_inside_a_unary_parenthesis_keeps_the_indent_of_the_first() {
    assert_eq!(
        fmt(
            "a.js",
            "void(\n    (x || y) && ( // nested\n    z || w) // comment for w\n);\n"
        ),
        "void (\n  (x || y) &&\n  (z || w) // nested\n  // comment for w\n);\n"
    );
}

#[test]
fn a_line_comment_after_export_in_front_of_a_decorator_goes_into_the_class() {
    assert_eq!(
        fmt("a.js", "export // c\n@dec class C {}\n"),
        "export @dec\nclass C {\n  // c\n}\n"
    );
}

#[test]
fn a_comment_after_a_declaration_without_a_semicolon_is_no_comma_comment() {
    assert_eq!(
        fmt(
            "a.ts",
            "function f() {\n  if (y) {\n    const { nodeOptions: formattedNodeOptions, execArgv } =\n      formatNodeOptions(nodeOptions)\n\n    // c\n    z()\n  }\n}\n"
        ),
        "function f() {\n  if (y) {\n    const { nodeOptions: formattedNodeOptions, execArgv } =\n      formatNodeOptions(nodeOptions);\n\n    // c\n    z();\n  }\n}\n"
    );
}
