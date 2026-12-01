use core_format::doc::*;
use core_format::printer::{PrintOptions, print};

fn opts(width: usize) -> PrintOptions {
    PrintOptions {
        line_width: width,
        indent_width: 2,
        ..PrintOptions::default()
    }
}

fn run(mut d: Doc, width: usize) -> String {
    print(&mut d, &opts(width))
}

fn t(s: &str) -> Doc {
    text(s)
}

fn call(args: &[&str]) -> Doc {
    group(concat(vec![
        t("f("),
        indent(concat(vec![
            softline(),
            join(&concat(vec![t(","), line()]), args.iter().map(|a| t(a))),
        ])),
        softline(),
        t(")"),
    ]))
}

#[test]
fn text_and_concat() {
    assert_eq!(run(concat(vec![t("a"), nil(), t("b")]), 80), "ab");
}

#[test]
fn group_fits_flat_or_breaks() {
    let args = ["aaaa", "bbbb", "cccc"];
    assert_eq!(run(call(&args), 80), "f(aaaa, bbbb, cccc)");
    assert_eq!(run(call(&args), 12), "f(\n  aaaa,\n  bbbb,\n  cccc\n)");
}

#[test]
fn nested_groups_break_outermost_first() {
    let inner = call(&["x", "y"]);
    let outer = group(concat(vec![
        t("outer("),
        indent(concat(vec![
            softline(),
            inner,
            t(","),
            line(),
            t("zzzzzzzz"),
        ])),
        softline(),
        t(")"),
    ]));
    assert_eq!(run(outer.clone(), 80), "outer(f(x, y), zzzzzzzz)");
    assert_eq!(run(outer, 20), "outer(\n  f(x, y),\n  zzzzzzzz\n)");
}

#[test]
fn hardline_forces_enclosing_groups_to_break() {
    let d = group(concat(vec![
        t("a"),
        indent(concat(vec![hardline(), t("b")])),
        line(),
        t("c"),
    ]));
    assert_eq!(run(d, 80), "a\n  b\nc");
}

#[test]
fn break_parent_breaks_the_group() {
    let d = group(concat(vec![t("a"), line(), t("b"), break_parent()]));
    assert_eq!(run(d, 80), "a\nb");
}

#[test]
fn group_broken_and_softline() {
    let d = group_broken(concat(vec![t("a"), softline(), t("b")]));
    assert_eq!(run(d, 80), "a\nb");
    let d = group(concat(vec![t("a"), softline(), t("b")]));
    assert_eq!(run(d, 80), "ab");
}

#[test]
fn indent_and_align() {
    let d = indent(concat(vec![
        hardline(),
        t("a"),
        align(3, concat(vec![hardline(), t("b")])),
    ]));
    assert_eq!(run(d, 80), "\n  a\n     b");
}

#[test]
fn tabs_indent_with_tab_characters() {
    let mut d = indent(concat(vec![t("a"), hardline(), t("b")]));
    let o = PrintOptions {
        line_width: 80,
        indent_width: 4,
        use_tabs: true,
        ..PrintOptions::default()
    };
    assert_eq!(print(&mut d, &o), "a\n\tb");
}

#[test]
fn if_break_picks_by_group_mode() {
    let list = |w| {
        run(
            group(concat(vec![
                t("["),
                indent(concat(vec![softline(), t("aaaa"), if_break(t(","), nil())])),
                softline(),
                t("]"),
            ])),
            w,
        )
    };
    assert_eq!(list(80), "[aaaa]");
    assert_eq!(list(5), "[\n  aaaa,\n]");
}

#[test]
fn line_suffix_goes_to_the_end_of_the_line() {
    let d = concat(vec![
        t("a,"),
        line_suffix(t(" // c")),
        hardline(),
        t("b"),
        line_suffix(t(" // end")),
    ]);
    assert_eq!(run(d, 80), "a, // c\nb // end");
}

#[test]
fn line_suffix_does_not_count_towards_fitting() {
    let d = group(concat(vec![
        t("a"),
        line_suffix(t(" // long long long")),
        line(),
        t("b"),
    ]));
    assert_eq!(run(d, 10), "a b // long long long");
}

#[test]
fn fill_wraps_at_the_width() {
    let words: Vec<Doc> = "one two three four five six".split(' ').map(t).collect();
    let mut parts = Vec::new();
    for (i, w) in words.into_iter().enumerate() {
        if i > 0 {
            parts.push(line());
        }
        parts.push(w);
    }
    assert_eq!(run(fill(parts.clone()), 80), "one two three four five six");
    assert_eq!(run(fill(parts), 12), "one two\nthree four\nfive six");
}

#[test]
fn conditional_group_takes_the_first_candidate_that_fits() {
    let hug = concat(vec![
        t("f("),
        t("x"),
        t(", "),
        group_broken(concat(vec![
            t("{"),
            indent(concat(vec![hardline(), t("body")])),
            hardline(),
            t("}"),
        ])),
        t(")"),
    ]);
    let all_broken = concat(vec![
        t("f("),
        indent(concat(vec![hardline(), t("x,"), hardline(), t("{ body }")])),
        hardline(),
        t(")"),
    ]);
    let flat = t("f(x, { body })");
    let d = |w| {
        run(
            conditional_group(vec![flat.clone(), hug.clone(), all_broken.clone()]),
            w,
        )
    };
    assert_eq!(d(80), "f(x, { body })");
    assert_eq!(d(8), "f(x, {\n  body\n})");
    assert_eq!(d(2), "f(\n  x,\n  { body }\n)");
}

#[test]
fn trailing_whitespace_is_trimmed() {
    let d = concat(vec![
        t("a "),
        hardline(),
        indent(concat(vec![hardline(), t("b")])),
    ]);
    assert_eq!(run(d, 80), "a\n\n  b");
}

#[test]
fn multi_line_text_resets_the_column() {
    let d = group(concat(vec![t("/* a\n b */"), line(), t("c")]));
    assert_eq!(run(d, 10), "/* a\n b */ c");
}

#[test]
fn wide_characters_count_by_display_width() {
    let d = group(concat(vec![t("日本語"), line(), t("x")]));
    assert_eq!(run(d.clone(), 7), "日本語\nx");
    assert_eq!(run(d, 8), "日本語 x");
}

#[test]
fn text_without_content_is_nil() {
    assert_eq!(text(""), nil());
}

#[test]
fn if_break_in_asks_another_group() {
    // The outer group breaks, the inner one fits: only the named group decides.
    let build = |id| {
        concat(vec![
            group_with_id(id, concat(vec![t("a"), line(), t("b")])),
            if_break_in(id, t("[broken]"), t("[flat]")),
        ])
    };
    let id = new_group_id();
    assert_eq!(run(build(id), 80), "a b[flat]");
    let id = new_group_id();
    assert_eq!(
        run(build(id), 2),
        "a
b[broken]"
    );
}

#[test]
fn if_break_in_sees_a_group_printed_in_a_broken_parent() {
    let id = new_group_id();
    let d = group(concat(vec![
        group_with_id(id, t("x")),
        hardline(),
        if_break_in(id, t("B"), t("F")),
    ]));
    assert_eq!(
        run(d, 80),
        "x
F"
    );
}

#[test]
fn label_prints_its_contents_and_is_readable() {
    let d = label("member-chain", concat(vec![t("a"), t(".b")]));
    assert_eq!(d.label_of(), Some("member-chain"));
    assert_eq!(shared(d.clone()).label_of(), Some("member-chain"));
    assert_eq!(t("a").label_of(), None);
    assert_eq!(run(d, 80), "a.b");
}

#[test]
fn line_suffix_boundary_flushes_a_pending_suffix() {
    let d = concat(vec![
        t("a"),
        line_suffix(t(" // c")),
        line_suffix_boundary(),
        t("b"),
    ]);
    assert_eq!(
        run(d, 80),
        "a // c
b"
    );
    // Nothing pending: nothing happens.
    assert_eq!(
        run(concat(vec![t("a"), line_suffix_boundary(), t("b")]), 80),
        "ab"
    );
}

#[test]
fn contents_aligned_to_a_column_wrap_under_their_start() {
    let rows = || concat(vec![t("a,"), hardline(), t("b)")]);
    assert_eq!(
        run(concat(vec![t("call("), align(ALIGN_TO_COLUMN, rows())]), 80),
        "call(a,\n     b)"
    );
    // inside an indent the column counts from the indentation
    let d = indent(concat(vec![
        hardline(),
        t("x = f("),
        align(ALIGN_TO_COLUMN, rows()),
    ]));
    assert_eq!(run(d, 80), "\n  x = f(a,\n        b)");
}

#[test]
fn a_line_moves_out_by_columns() {
    let member = |cols| {
        indent(concat(vec![
            hardline(),
            outdent_columns(cols, t("public:")),
            hardline(),
            t("int a;"),
        ]))
    };
    assert_eq!(run(member(2), 80), "\npublic:\n  int a;");
    // a part of a level
    assert_eq!(run(member(1), 80), "\n public:\n  int a;");
    // not past column 0
    assert_eq!(run(member(9), 80), "\npublic:\n  int a;");
}

/// An indent behind an alignment is tabs for the whole width when tabs align, as the alignment is.
#[test]
fn an_indent_behind_an_alignment_is_tabs_up_to_the_last_stop() {
    let mut d = align(4, indent(concat(vec![t("a"), hardline(), t("b")])));
    let o = PrintOptions {
        line_width: 80,
        indent_width: 8,
        use_tabs: true,
        align_with_tabs: true,
        continuation: None,
    };
    assert_eq!(print(&mut d, &o), "a\n\t    b");
}

/// A probe measured from the cursor reads the column the text is at, not the indentation the source had.
#[test]
fn a_probe_at_the_cursor_decides_by_the_output_column() {
    let probe = |lead: &str| {
        run(
            concat(vec![t(lead), fits_at_cursor(10, t("fits"), t("breaks"))]),
            20,
        )
    };
    assert_eq!(probe("abcde"), "abcdefits");
    assert_eq!(probe("abcdefghijk"), "abcdefghijkbreaks");
}

#[test]
fn tail_lines_counts_the_lines_of_the_broken_group_at_the_end_of_the_spine() {
    let d = concat(vec![t(".f"), call(&["a", "b", "c"]), t("?")]);
    assert_eq!(d.tail_lines(), 5);
    assert_eq!(t("x").tail_lines(), 1);
}
