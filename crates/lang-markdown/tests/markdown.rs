use core_format::testing::Subject;
use provider_api::format_testing::Formatting;

type S = Formatting;

fn subject() -> S {
    Formatting::new(lang_markdown::provider(), "a.md")
}

#[track_caller]
fn fmt(input: &str) -> String {
    core_format::testing::assert_formats(&subject(), input)
}

#[test]
fn restyles_headings_emphasis_lists_and_fences() {
    insta::assert_snapshot!(fmt(
        "Title\n=====\n\nSub\n---\n\n## Closed ##\n\n*em* and __strong__ and snake_case and 2 * 3\n\n* a\n* b\n\n+ c\n\n3. x\n3. y\n\n~~~rs\nlet x = 1;\n~~~\n\n***\n"
    ));
}

/// `_` after a digit closes emphasis: the formatted `_1_` must parse as emphasis again (the
/// safety check refused `*1*` and `*a1*` when the parser read the digit run with its `_`).
#[test]
fn emphasis_ending_in_a_digit_is_restyled() {
    assert_eq!(fmt("*1* and *a1* x\n"), "_1_ and _a1_ x\n");
    assert_eq!(fmt("snake_1_x and 1_a\n"), "snake_1_x and 1_a\n");
}

#[test]
fn a_second_list_of_thematic_breaks_does_not_use_star() {
    assert_eq!(fmt("- * * *\n+ - - -\n"), "- ***\n\n+ ***\n");
}

#[test]
fn emphasis_next_to_unicode_punctuation_keeps_its_stars() {
    assert_eq!(fmt("、*a b*、c\n"), "、*a b*、c\n");
}

#[test]
fn a_closing_fence_may_end_in_blanks() {
    assert_eq!(fmt("```\nx\n``` \n"), "```\nx\n```\n");
}

#[test]
fn front_matter_may_end_the_file() {
    assert_eq!(fmt("---\ntitle: \"B\"\n---"), "---\ntitle: \"B\"\n---\n");
}

#[test]
fn containers_keep_their_prefixes() {
    insta::assert_snapshot!(fmt(
        "> quote *a*\nlazy\n> - item\n>   more\n\n- one\n\n  para\n\n      code\n- [X] two\n\n1. a\n   ```\n   x\n   ```\n"
    ));
}

#[test]
fn aligns_tables() {
    insta::assert_snapshot!(fmt("a|b\n-|:-:\nlong cell|x\n"));
}

#[test]
fn keeps_verbatim_what_it_cannot_judge() {
    insta::assert_snapshot!(fmt(
        "<div>\n  raw   html\n</div>\n\n`code   span` and <b>x</b> and http://a/_b_c\n\n    indented   code\n\n[ref]: http://x  \"t\"\n"
    ));
}

#[test]
fn sudsy_ignore_keeps_the_next_block() {
    insta::assert_snapshot!(fmt("<!-- sudsy-ignore -->\n* a\n*   b\n\n* c\n"));
}

/// Formatting must not change what the document renders to, nor itself when repeated. Release
/// builds skip the safety check, so this is the guard against a restyle that changes meaning:
/// the repo's docs, and (after `tests/conformance/fetch-markdown-corpus.sh`) the CommonMark spec
/// examples. Run the second under the `corpus` profile:
/// `cargo test --profile corpus -p lang-markdown --test integration -- --ignored markdown::`.
fn render(md: &str) -> String {
    let mut html = String::new();
    pulldown_cmark::html::push_html(
        &mut html,
        pulldown_cmark::Parser::new_ext(
            md,
            pulldown_cmark::Options::ENABLE_TABLES
                | pulldown_cmark::Options::ENABLE_STRIKETHROUGH
                | pulldown_cmark::Options::ENABLE_TASKLISTS,
        ),
    );
    // Runs of blanks outside code render alike (the formatter collapses them).
    let mut out = String::new();
    let (mut code, mut prev_blank) = (0, false);
    let mut rest = html.as_str();
    while let Some(c) = rest.chars().next() {
        if c == '<' {
            code += usize::from(rest.starts_with("<code") || rest.starts_with("<pre"));
            if rest.starts_with("</code") || rest.starts_with("</pre") {
                code = code.saturating_sub(1);
            }
        }
        let blank = code == 0 && (c == ' ' || c == '\t');
        if !(blank && prev_blank) {
            out.push(c);
        }
        prev_blank = blank;
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// `None` when the output renders like the input and formatting it again changes nothing, with
/// the input's line breaks and with CRLF.
fn problem(s: &S, md: &str) -> Option<String> {
    let crlf = md.replace("\r\n", "\n").replace('\n', "\r\n");
    problem_once(s, md).or_else(|| problem_once(s, &crlf).map(|p| format!("(CRLF) {p}")))
}

fn problem_once(s: &S, md: &str) -> Option<String> {
    let out = match s.format(md) {
        Ok(o) => o,
        Err(e) => return Some(format!("refused: {e}")),
    };
    if render(md) != render(&out) {
        return Some(format!("renders differently:\n{out}"));
    }
    match s.format(&out) {
        Ok(again) if again == out => None,
        Ok(again) => Some(format!("not idempotent:\n{out}\n--- then\n{again}")),
        Err(e) => Some(format!("output refused: {e}")),
    }
}

/// The `.md` files under `dir`, recursively.
fn md_files(dir: std::path::PathBuf) -> Vec<std::path::PathBuf> {
    let (mut files, mut stack) = (Vec::new(), vec![dir]);
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "md") {
                files.push(p);
            }
        }
    }
    files
}

fn assert_files_ok(files: &[std::path::PathBuf]) {
    let s = subject();
    let bad: Vec<String> = files
        .iter()
        .filter_map(|f| {
            let md = std::fs::read_to_string(f).ok()?;
            problem(&s, &md).map(|p| format!("{}: {p}", f.display()))
        })
        .collect();
    assert!(
        bad.is_empty(),
        "{}",
        bad.join(
            "
====
"
        )
    );
}

#[test]
fn repo_docs_render_the_same_and_are_idempotent() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = md_files(root.join("docs"));
    files.push(root.join("CLAUDE.md"));
    assert_files_ok(&files);
}

/// A table whose delimiter row has fewer cells than its header is no table in GFM (Prettier reads a paragraph):
/// the generated tables of the docs must be tables.
#[test]
fn repo_docs_tables_have_as_many_delimiter_cells_as_header_cells() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cells = |l: &str| l.trim().trim_matches('|').split('|').count();
    let mut bad = Vec::new();
    for f in md_files(root.join("docs")) {
        let text = std::fs::read_to_string(&f).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        for (i, l) in lines.iter().enumerate().skip(1) {
            let delimiter = l.starts_with("|-") || l.starts_with("|:-");
            if delimiter && lines[i - 1].starts_with('|') && cells(l) != cells(lines[i - 1]) {
                bad.push(format!("{}:{}", f.display(), i + 1));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
#[ignore = "needs tests/conformance/fetch-markdown-corpus.sh"]
fn runtime_docs_render_the_same_and_are_idempotent() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/conformance/corpus/runtime-docs/docs");
    assert_files_ok(&md_files(dir));
}

#[test]
#[ignore = "needs tests/conformance/fetch-markdown-corpus.sh"]
fn commonmark_examples_render_the_same_and_are_idempotent() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/conformance/corpus/commonmark/spec.json"
    );
    let spec: Vec<serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(path).expect("run fetch-markdown-corpus.sh"))
            .unwrap();
    let s = subject();
    let mut bad = Vec::new();
    for ex in &spec {
        let md = ex["markdown"].as_str().unwrap();
        // The tree's own parse is the reference for what a document means; skip the inputs it
        // reads differently from pulldown-cmark (see tests/commonmark.rs): the formatter cannot
        // be faulted for them.
        if let Some(p) = problem(&s, md) {
            bad.push(format!("#{} {md:?}: {p}", ex["example"]));
        }
    }
    println!("{} of {} examples fail", bad.len(), spec.len());
    assert!(bad.is_empty(), "{}", bad.join("\n====\n"));
}

#[test]
fn keeps_a_table_whose_row_has_more_cells_than_its_header() {
    let md = "| A | B |\n|---|---|\n| x | `a|b` |\n";
    assert_eq!(fmt(md), md);
}

/// Rows of empty cells are rows, not a header and its delimiter row.
#[test]
fn rows_of_only_empty_cells_are_table_rows() {
    let out = fmt("| a | b |\n|---|---|\n| 1 | 2 |\n| | |\n| | |\n");
    assert!(out.starts_with("| a "), "{out}");
    assert_eq!(out.lines().count(), 5, "{out}");
}

#[test]
fn an_html_block_right_after_a_paragraph_stays_on_the_next_line() {
    assert_eq!(
        fmt("text\n<!-- a -->\n\n# h\n<!-- b -->\n"),
        "text\n<!-- a -->\n\n# h\n\n<!-- b -->\n"
    );
}

#[test]
fn html_blocks_on_consecutive_lines_stay_together() {
    assert_eq!(
        fmt("<!-- a -->\n<!-- /a -->\n\ntext\n"),
        "<!-- a -->\n<!-- /a -->\n\ntext\n"
    );
}

/// A dropped `\_` or `\*` changes what a later delimiter run means: the meaning check sees it.
#[test]
fn the_meaning_check_sees_a_dropped_escape() {
    use core_format::NodeFormatter;
    let s = subject();
    let check = |a: &str, b: &str| {
        lang_markdown::MarkdownFormatter.extra_check(&s.parse(a).unwrap(), &s.parse(b).unwrap())
    };
    assert!(check("**\\_a.**\n", "**_a.**\n").is_err());
    assert!(check("a\\*b\n", "a*b\n").is_err());
    assert!(check("a\\_b\n", "a\\_b\n").is_ok());
    // The fence's own indentation leaves the content, indentation inside it does not.
    assert!(
        check(
            "- a\n\n    ```\n    x\n    ```\n",
            "- a\n\n  ```\n  x\n  ```\n"
        )
        .is_ok()
    );
    assert!(check("- a\n\n  ```\n   x\n  ```\n", "- a\n\n  ```\n  x\n  ```\n").is_err());
}

/// A task marker is paragraph text: later blocks of the item indent to the list marker only,
/// also an unclosed fence (kept as written).
#[test]
fn blocks_after_a_task_item_paragraph_keep_their_indent() {
    let s = subject();
    for md in [
        "- [ ] a\n\n  para\n",
        "- [ ] a\n  ```\n  x\n  ```\n",
        "  - [ ] .\n    ````\n",
        "- [x] a\n  ````\n  x\n",
        "1. [ ] a\n   ````\n",
        "- a\n  ````\n  x\n",
        "- a\n\n  ```\n  x\n\n- b\n",
        "- a\n  - [ ] b\n    ```\n    x\n",
        "> - [ ] a\n>   ```\n>   x\n",
        "1. a\n   ~~~js\n   x = 1\n",
        "-   a\n    ````\n",
        "- a\n  - [ ] b\n",
    ] {
        assert_eq!(problem(&s, md), None, "{md:?}");
    }
}

/// Inputs the parser refused or the safety check rejected (first-use sweep).
#[test]
fn parses_what_the_first_use_sweep_refused() {
    for md in [
        // An HTML block that ends at a blank line, in a list item, followed by more blank lines.
        "- <b>\n\n\n\n",
        // A backslash escape starts the text of a link, which a link definition cannot start with.
        "[\\_a](b.md)\n",
        // An unclosed `$` and an escaped one.
        "see [$types](#\\$types).\n",
        // The item ends before the closing fence line, which is not indented far enough.
        "   -\n     ```\n     }\n    ```\n",
        // A file of one line break.
        "\n",
        // A last line of blanks with no line break.
        "a\n\n  ",
        // A fence indented beyond its item loses that indentation from its content.
        "- a\n\n    - b\n\n    ```js\n    x;\n    ```\n",
    ] {
        fmt(md);
    }
}

#[test]
fn a_backslash_break_in_a_list_item_is_stable() {
    assert_eq!(fmt("- a\\\n  b\n"), "- a\\\n  b\n");
}

#[test]
fn list_without_a_final_line_break_is_laid_out() {
    assert_eq!(fmt("- a\n    - b"), "- a\n  - b\n");
}

#[test]
fn tab_in_a_fence_of_a_block_quote_keeps_the_block_laid_out() {
    assert_eq!(
        fmt("> A\n> ```\n> \tx\n> ```\n>\n> B\n"),
        "> A\n>\n> ```\n> \tx\n> ```\n>\n> B\n"
    );
}

#[test]
fn a_setext_heading_that_ends_a_list_keeps_its_underline() {
    assert_eq!(fmt("- in\n  ===\n"), "- in\n  ===\n");
}

#[test]
fn a_list_number_never_passes_nine_digits() {
    assert_eq!(
        fmt("999999998. a\n999999999. b\n999999999. c\n"),
        "999999998. a\n999999998. b\n999999998. c\n"
    );
}

#[test]
fn emphasis_next_to_an_ideographic_space_keeps_its_stars() {
    assert_eq!(fmt("a\u{3000}*b c* d\n"), "a\u{3000}*b c* d\n");
}

#[test]
fn a_no_break_space_at_the_start_of_a_paragraph_line_is_text() {
    assert_eq!(
        fmt("- a\n  - b\n\u{a0}   `c` d\n"),
        "- a\n  - b\n    \u{a0} `c` d\n"
    );
}
