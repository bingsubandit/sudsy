//! Other tools' suppression comments (`# noqa`, `// eslint-disable-line`, `# rubocop:disable`): the
//! marker words are grammar rows, the names after them are catalog entries mapped to Sudsy rules.

use provider_api::testing::lint;
use std::path::Path;

/// How many findings of `rule` the file has, with `rules` configured.
fn count(path: &str, text: &str, rules: &str, rule: &str) -> usize {
    let providers = languages::providers();
    let provider = providers
        .iter()
        .find(|p| p.file_matchers().iter().any(|m| m.matches(Path::new(path))))
        .expect("a provider handles the file");
    lint(provider.as_ref(), path, text, rules)
        .iter()
        .filter(|d| d.rule == rule)
        .count()
}

#[test]
fn eslint_comments_name_eslint_rules_and_keep_their_whole_words() {
    let on = "no-debugger: error";
    let n = |text: &str| count("a.js", text, on, "no-debugger");
    assert_eq!(n("debugger;\n"), 1);
    assert_eq!(n("// eslint-disable-next-line no-debugger\ndebugger;\n"), 0);
    assert_eq!(n("// eslint-disable-next-line\ndebugger;\n"), 0);
    assert_eq!(
        n("// eslint-disable-next-line no-debugger, no-console -- why\ndebugger;\n"),
        0
    );
    // another rule's name, or a name that maps to no Sudsy rule, silences nothing
    assert_eq!(n("// eslint-disable-next-line no-console\ndebugger;\n"), 1);
    assert_eq!(n("debugger; // eslint-disable-line no-debugger\n"), 0);
    // `eslint-disable-line` is not the block form: the next line is still reported
    assert_eq!(n("debugger; // eslint-disable-line\ndebugger;\n"), 1);
    assert_eq!(
        n("/* eslint-disable no-debugger */\ndebugger;\n/* eslint-enable */\ndebugger;\n"),
        1
    );
    assert_eq!(n("/* eslint-disable */\ndebugger;\ndebugger;\n"), 0);
    // typescript-eslint names carry their prefix
    assert_eq!(
        count(
            "a.ts",
            "// eslint-disable-next-line @typescript-eslint/no-explicit-any\nlet a: any;\n",
            "no-explicit-any: error",
            "no-explicit-any"
        ),
        0
    );
}

#[test]
fn noqa_names_ruff_codes_and_a_comment_may_hold_other_tools_first() {
    let on = "no-debugger: error";
    let n = |text: &str| count("a.py", text, on, "no-debugger");
    assert_eq!(n("breakpoint()\n"), 1);
    assert_eq!(n("breakpoint()  # noqa\n"), 0);
    assert_eq!(n("breakpoint()  # noqa: T100\n"), 0);
    assert_eq!(n("breakpoint()  # noqa: E501\n"), 1);
    assert_eq!(n("breakpoint()  # NOQA\n"), 0);
    assert_eq!(n("breakpoint()  # NOQA: T100\n"), 0);
    assert_eq!(n("breakpoint()  # NOQA isort:skip\n"), 0);
    // on the first line of an import that goes on, it silences the statement
    let u = |text: &str| count("a.py", text, "unused-import: error", "unused-import");
    assert_eq!(u("from m import (\n    a,\n    b,\n)\n"), 2);
    assert_eq!(u("from m import (  # noqa\n    a,\n    b,\n)\n"), 0);
    assert_eq!(
        u("x = 1\n\n# c\nfrom m import (  # noqa\n    a,\n    b,\n)\n"),
        0
    );
    assert_eq!(u("from m import (  # noqa: F401\n    a,\n    b,\n)\n"), 0);
    assert_eq!(u("from m import (  # noqa: E501\n    a,\n    b,\n)\n"), 2);
    assert_eq!(n("breakpoint()  # pylint: disable=x  # noqa: T100\n"), 0);
    assert_eq!(n("# ruff: noqa: T100\nbreakpoint()\nbreakpoint()\n"), 0);
    assert_eq!(n("# ruff: noqa: E501\nbreakpoint()\n"), 1);
}

#[test]
fn rubocop_directives_are_a_block_on_their_own_line_and_one_line_after_code() {
    let on = "no-empty-catch: error";
    let n = |text: &str| count("a.rb", text, on, "no-empty-catch");
    let empty = "begin\n  x\nrescue\nend\n";
    assert_eq!(n(empty), 1);
    assert_eq!(
        n("# rubocop:disable Lint/SuppressedException\nbegin\n  x\nrescue\nend\n"),
        0
    );
    assert_eq!(
        n(
            "# rubocop:disable Lint/SuppressedException\nbegin\n  x\nrescue\nend\n# rubocop:enable Lint/SuppressedException\nbegin\n  x\nrescue\nend\n"
        ),
        1
    );
    assert_eq!(
        n("begin\n  x\nrescue # rubocop:disable Lint/SuppressedException\nend\n"),
        0
    );
}

#[test]
fn shellcheck_and_hadolint_comments_silence_the_next_command_or_instruction() {
    let n = |text: &str| count("a.sh", text, "no-backticks: error", "no-backticks");
    assert_eq!(n("y=1\nx=`date`\nz=`date`\n"), 2);
    assert_eq!(
        n("y=1\n# shellcheck disable=SC2006\nx=`date`\nz=`date`\n"),
        1
    );
    // a compound command is one next command; another code silences nothing
    assert_eq!(
        n("y=1\n# shellcheck disable=SC2006\nif true; then\n  x=`date`\nfi\nz=`date`\n"),
        1
    );
    assert_eq!(
        n("y=1\n# shellcheck disable=SC2086\nx=`date`\nz=`date`\n"),
        2
    );
    // before any command: the whole file; after code on its line: nothing
    assert_eq!(
        n("#!/bin/sh\n# shellcheck disable=SC2006\ny=1\nx=`date`\nz=`date`\n"),
        0
    );
    assert_eq!(n("y=1\nx=`date` # shellcheck disable=SC2006\n"), 1);

    let rule = "duplicate-stage-name";
    let d = |text: &str| count("Dockerfile", text, "duplicate-stage-name: error", rule);
    assert_eq!(d("FROM a AS x\nFROM b AS x\nFROM c AS x\n"), 2);
    assert_eq!(
        d("FROM a AS x\n# hadolint ignore=DL3024\nFROM b AS x\nFROM c AS x\n"),
        1
    );
    assert_eq!(
        d("FROM a AS x\nFROM b AS x\n# hadolint global ignore=DL3024\n"),
        0
    );
}

#[test]
fn annotations_silence_the_declaration_they_stand_on() {
    // Checkstyle's `@SuppressWarnings("checkstyle:Name")`, with or without the prefix
    let j = |text: &str| count("A.java", text, "no-empty-catch: error", "no-empty-catch");
    let body = "void f() { try { g(); } catch (Exception e) { } }\n";
    let java = |attr: &str| format!("class A {{\n  {attr}\n  {body}  {body}}}\n");
    assert_eq!(j(&java("")), 2);
    assert_eq!(
        j(&java("@SuppressWarnings(\"checkstyle:EmptyCatchBlock\")")),
        1
    );
    assert_eq!(
        j(&java(
            "@SuppressWarnings({\"unchecked\", \"EmptyCatchBlock\"})"
        )),
        1
    );
    assert_eq!(j(&java("@SuppressWarnings(\"unchecked\")")), 2);
    assert_eq!(j(&java("@SuppressWarnings(value = \"all\")")), 1);

    // ktlint's `@Suppress("ktlint:standard:name")`, on a declaration or on the file
    let k = |text: &str| count("a.kt", text, "function-naming: error", "function-naming");
    let funs = "fun Bad_Name() {}\nfun Other_Bad() {}\n";
    assert_eq!(k(funs), 2);
    let on = "@Suppress(\"ktlint:standard:function-naming\")\n";
    assert_eq!(k(&format!("{on}{funs}")), 1);
    assert_eq!(
        k(&format!(
            "@file:Suppress(\"ktlint:standard:function-naming\")\n{funs}"
        )),
        0
    );
}

#[test]
fn biome_comments_name_biome_rules_with_their_group_path() {
    let dup = "let a = { x: 1, x: 2 };\n";
    let n = |text: &str| {
        count(
            "a.js",
            text,
            "no-duplicate-keys: error",
            "no-duplicate-keys",
        )
    };
    assert_eq!(n(dup), 1);
    let rule = "lint/suspicious/noDuplicateObjectKeys";
    assert_eq!(n(&format!("// biome-ignore {rule}: why\n{dup}{dup}")), 1);
    assert_eq!(
        n(&format!("// biome-ignore lint/style/useConst: why\n{dup}")),
        1
    );
    assert_eq!(
        n(&format!("// biome-ignore-all {rule}: why\n{dup}{dup}")),
        0
    );
    let range =
        format!("// biome-ignore-start {rule}: why\n{dup}// biome-ignore-end {rule}\n{dup}");
    assert_eq!(n(&range), 1);
}

#[test]
fn eslint_comments_work_in_jsonc_and_in_vue_svelte_and_angular_templates() {
    let json = |text: &str| {
        count(
            "a.jsonc",
            text,
            "no-duplicate-keys: error",
            "no-duplicate-keys",
        )
    };
    assert_eq!(json("{ \"a\": 1, \"a\": 2 }\n"), 1);
    assert_eq!(
        json("// eslint-disable-next-line jsonc/no-dupe-keys\n{ \"a\": 1, \"a\": 2 }\n"),
        0
    );
    let vue = |text: &str| {
        count(
            "a.vue",
            text,
            "no-duplicate-keys: error",
            "no-duplicate-keys",
        )
    };
    let div = "<template><div a=\"1\" a=\"2\"></div></template>\n";
    assert_eq!(vue(div), 1);
    assert_eq!(
        vue(&format!(
            "<!-- eslint-disable-next-line vue/no-duplicate-attributes -->\n{div}"
        )),
        0
    );
    assert_eq!(
        vue(&format!(
            "<!-- eslint-disable-next-line vue/valid-v-for -->\n{div}"
        )),
        1
    );
    let ng = |text: &str| {
        count(
            "a.component.html",
            text,
            "no-implicit-button-type: error",
            "no-implicit-button-type",
        )
    };
    let button = "<button>x</button>\n";
    assert_eq!(ng(button), 1);
    assert_eq!(
        ng(&format!(
            "<!-- eslint-disable-next-line @angular-eslint/template/button-has-type -->\n{button}"
        )),
        0
    );
    let svelte = |text: &str| {
        count(
            "a.svelte",
            text,
            "no-implicit-button-type: error",
            "no-implicit-button-type",
        )
    };
    assert_eq!(svelte(button), 1);
    assert_eq!(
        svelte(&format!(
            "<!-- eslint-disable-next-line svelte/button-has-type -->\n{button}"
        )),
        0
    );
}
