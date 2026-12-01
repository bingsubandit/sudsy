//! Layouts of rustfmt that the shared shapes reproduce for Rust (each expected text is rustfmt's).

/// Formats with every check of the shared helper (round trip, meaning, idempotency).
#[track_caller]
fn check(input: &str, expected: &str) {
    let out = provider_api::format_testing::assert_formats(lang_rust::provider(), "a.rs", input);
    assert_eq!(out, expected);
}

/// shared: shapes::braced_arrow `head_group`, binary_chain: a guard that does not fit goes below
/// the pattern and the arm's brace on a line of its own
#[test]
fn a_guard_that_does_not_fit_goes_below_the_pattern() {
    check(
        "fn guard() {\n    match question {\n        Choice { criteria, .. }\n            if !(1..=255).contains(&criteria.len()) && sssssssssssssssssssssssssssssssssssssssssssssss =>\n        {\n            return 1;\n        }\n        _ => {}\n    }\n}\n",
        "fn guard() {\n    match question {\n        Choice { criteria, .. }\n            if !(1..=255).contains(&criteria.len())\n                && sssssssssssssssssssssssssssssssssssssssssssssss =>\n        {\n            return 1;\n        }\n        _ => {}\n    }\n}\n",
    );
}

/// shared: assignment layout, the `else` of a let-else on its own line after a multi-line init
#[test]
fn a_let_else_with_a_moved_init_puts_else_on_its_own_line() {
    check(
        "fn f() {\n    let Some(value) = compute_the_value_of_something(first_argument_here, second_argument_here, third_arg) else {\n        return;\n    };\n}\n",
        "fn f() {\n    let Some(value) =\n        compute_the_value_of_something(first_argument_here, second_argument_here, third_arg)\n    else {\n        return;\n    };\n}\n",
    );
}

/// shared: binary_chain `break_kinds`, a let chain breaks before every `&&`
#[test]
fn a_let_chain_breaks_at_each_operator() {
    check(
        "fn f() {\n    if let Some(a) = first_option_value_here && let Some(b) = second_option_value_here && a.is_valid_enough(b) {\n        run();\n    }\n}\n",
        "fn f() {\n    if let Some(a) = first_option_value_here\n        && let Some(b) = second_option_value_here\n        && a.is_valid_enough(b)\n    {\n        run();\n    }\n}\n",
    );
}

/// shared: fill of short or-pattern alternatives
#[test]
fn short_or_alternatives_fill_the_line() {
    check(
        "fn f() {\n    match x {\n        aaa | bbb | ccc | ddd | eee | fff | ggg | hhh | iii | jjj | kkk | lll | mmm | nnn | ooo | ppp | qqq | rrr => 1,\n    }\n}\n",
        "fn f() {\n    match x {\n        aaa | bbb | ccc | ddd | eee | fff | ggg | hhh | iii | jjj | kkk | lll | mmm | nnn | ooo\n        | ppp | qqq | rrr => 1,\n    }\n}\n",
    );
}

/// shared: bracket_list `sole_calls`, a sole call hugs when its last argument is a block closure
#[test]
fn a_sole_method_call_hugs_its_block_closure() {
    check(
        "fn f() {\n    items.iter().for_each(|item| { item.process(); item.finish(); });\n}\n",
        "fn f() {\n    items.iter().for_each(|item| {\n        item.process();\n        item.finish();\n    });\n}\n",
    );
}

/// shared: declaration annotation blank, a blank line after an attribute stays
#[test]
fn a_blank_line_after_an_attribute_stays() {
    check(
        "#[derive(Debug)]\n\nstruct A {\n    a: u8,\n}\n",
        "#[derive(Debug)]\n\nstruct A {\n    a: u8,\n}\n",
    );
}

/// shared: comments `continue_trailing`, a comment line under a trailing comment in its column
/// continues it
#[test]
fn a_comment_under_a_trailing_comment_continues_it() {
    check(
        "fn f() {\n    let x = 1; // first part\n               // second part\n}\n",
        "fn f() {\n    let x = 1; // first part\n    // second part\n}\n",
    );
}

/// shared: bracket_list `rest_inline`, the fields of a pattern with `..` stay on one line inside
/// broken braces when they fit `struct_lit_width`
#[test]
fn a_pattern_with_dots_keeps_its_fields_on_one_line() {
    check(
        "fn f() {\n    match x {\n        EngineEvent::HookFinished { job_id, outcome, .. } => 1,\n        Foo { aaaaaaaa, bbbbbbbbbbb, .. } => 2,\n    }\n}\n",
        "fn f() {\n    match x {\n        EngineEvent::HookFinished {\n            job_id, outcome, ..\n        } => 1,\n        Foo {\n            aaaaaaaa,\n            bbbbbbbbbbb,\n            ..\n        } => 2,\n    }\n}\n",
    );
}

/// shared: braced_arrow, a block arm after a guard that moved below the pattern takes no `,`
#[test]
fn a_block_arm_after_a_broken_guard_takes_no_comma() {
    check(
        "fn f() {\n    match q {\n        Choice\n            if aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa && ssssssssssssssssssssssssssssssssssssssssssssssss =>\n        {\n            foo();\n        }\n    }\n}\n",
        "fn f() {\n    match q {\n        Choice\n            if aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n                && ssssssssssssssssssssssssssssssssssssssssssssssss =>\n        {\n            foo();\n        }\n    }\n}\n",
    );
}
