//! Formatter tests: each one exercises a shared mechanism of core-format with Rust's data.

/// Formats with every check of the shared helper (round trip, meaning, idempotency).
#[track_caller]
fn fmt(input: &str) -> String {
    provider_api::format_testing::assert_formats(lang_rust::provider(), "a.rs", input)
}

/// shared: shapes::clause_lines, and seq::plain adding no blank after the clause's line break
#[test]
fn a_where_clause_takes_a_line_per_bound_and_the_brace_its_own_line() {
    assert_eq!(
        fmt("fn f<T>(x: T) -> T where T: Clone, T: Copy { x }\n"),
        "fn f<T>(x: T) -> T\nwhere\n    T: Clone,\n    T: Copy,\n{\n    x\n}\n"
    );
}

/// shared: assignment layout `below`
#[test]
fn a_value_that_does_not_fit_after_the_operator_moves_below_it() {
    assert_eq!(
        fmt(
            "fn f() { let a_rather_long_variable_name_for_a_value_xxxxxxx = a_function_name_with_a_long_name(first_argument_x, second_argument_y); }\n"
        ),
        "fn f() {\n    let a_rather_long_variable_name_for_a_value_xxxxxxx =\n        a_function_name_with_a_long_name(first_argument_x, second_argument_y);\n}\n"
    );
}

/// shared: shapes::braced_arrow
#[test]
fn an_arm_body_that_does_not_fit_goes_into_a_block() {
    let wide = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    assert_eq!(
        fmt(&format!(
            "fn f() {{ match x {{ Some(v) => v, None => {wide} + {wide} }} }}\n"
        )),
        format!(
            "fn f() {{\n    match x {{\n        Some(v) => v,\n        None => {{\n            {wide}\n                + {wide}\n        }}\n    }}\n}}\n"
        )
    );
}

/// shared: shapes::bracket_list (hugged last argument, no separator after `..`)
#[test]
fn a_list_hugs_its_last_closure_and_ends_a_pattern_at_the_dots() {
    assert_eq!(
        fmt(
            "fn f() { foo(arg_one, arg_two, |x| { do_something_long(x); do_other(x); }); let S { aaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccccccccccc, ddddddddddddddddddd, .. } = s; }\n"
        ),
        "fn f() {\n    foo(arg_one, arg_two, |x| {\n        do_something_long(x);\n        do_other(x);\n    });\n    let S {\n        aaaaaaaaaaaaaaaaaaaa,\n        bbbbbbbbbbbbbbbbbbbbbbbbb,\n        cccccccccccccccccccccc,\n        ddddddddddddddddddd,\n        ..\n    } = s;\n}\n"
    );
}

/// shared: call_chain_fitted, a last link with a block of its own hugs the links before it
#[test]
fn a_chain_ending_in_a_closure_block_stays_on_the_head_line() {
    assert_eq!(
        fmt(
            "fn f() { circles.iter().any(|other| { (other.center.x - circle.center.x).hypot(other.center.y - circle.center.y) < diameter * 0.45 }); }\n"
        ),
        "fn f() {\n    circles.iter().any(|other| {\n        (other.center.x - circle.center.x).hypot(other.center.y - circle.center.y) < diameter * 0.45\n    });\n}\n"
    );
}

/// A closure body that moves into a block is a statement: a short head keeps its first link.
#[test]
fn a_short_head_keeps_its_first_link_in_a_closure_block() {
    assert_eq!(
        fmt(
            "fn f() { let count = |s: &Session| s.doc.para(StoryRef::Body, &wordcraft_doc::Path::top(0)).unwrap().objects.len(); }\n"
        ),
        "fn f() {\n    let count = |s: &Session| {\n        s.doc\n            .para(StoryRef::Body, &wordcraft_doc::Path::top(0))\n            .unwrap()\n            .objects\n            .len()\n    };\n}\n"
    );
}

/// The `;` after `return` is not added in a block that is a match arm's body.
#[test]
fn a_return_at_the_end_of_an_arm_block_takes_no_semicolon() {
    assert_eq!(
        fmt("fn f() { match x { A => { return 1 } B => 2 } }\n"),
        "fn f() {\n    match x {\n        A => return 1,\n        B => 2,\n    }\n}\n"
    );
}

/// shared: shapes::terminator_when_broken
#[test]
fn a_return_ending_a_broken_block_gets_a_semicolon() {
    assert_eq!(
        fmt("fn f() { if a { b(); return 1 } if c { return 2 } }\n"),
        "fn f() {\n    if a {\n        b();\n        return 1;\n    }\n    if c {\n        return 2;\n    }\n}\n"
    );
}
