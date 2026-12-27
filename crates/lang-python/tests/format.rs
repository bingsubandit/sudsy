//! The formatter against `ruff format` (0.17.4, defaults): each expectation is ruff's output for
//! its input, and every one passes the shared checks (lossless, meaning, comments, idempotency).

use core_config::OptionValue;
use core_format::testing::assert_formats;
use provider_api::format_testing::Formatting;

fn fmt(input: &str) -> String {
    assert_formats(&Formatting::new(lang_python::provider(), "a.py"), input)
}

fn fmt_with(options: Vec<(&'static str, OptionValue)>, input: &str) -> String {
    let mut subject = Formatting::new(lang_python::provider(), "a.py");
    subject.options = options;
    assert_formats(&subject, input)
}

#[test]
fn blank_lines() {
    assert_eq!(
        fmt(
            "import os\nimport sys\nx = 1\ndef f():\n    \"\"\"Doc.\"\"\"\n    y = 1\n    class B: pass\n    return y\nclass C:\n\n    a = 1\n    def g(self): pass\n\n\n\n    # trailing\nif x:\n    pass\nelif y: pass\nelse:\n\n    z = [1, 2,]\n"
        ),
        "import os\nimport sys\n\nx = 1\n\n\ndef f():\n    \"\"\"Doc.\"\"\"\n    y = 1\n\n    class B:\n        pass\n\n    return y\n\n\nclass C:\n    a = 1\n\n    def g(self):\n        pass\n\n    # trailing\n\n\nif x:\n    pass\nelif y:\n    pass\nelse:\n    z = [\n        1,\n        2,\n    ]\n"
    );
}

#[test]
fn brackets() {
    assert_eq!(
        fmt(
            "call(aaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccccccccccccccccc, ddddddddd)\ncall(a, b)\ncall(a, b,)\nx = {\"key\": value_one, \"other\": [1, 2, 3], **rest}\ndef function(argument_number_one, argument_number_two, argument_number_three, argument_four) -> int: pass\nfrom module import (a, b)\nfrom module import aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, ccccccccccccccccccccc\n"
        ),
        "call(\n    aaaaaaaaaaaaaaaaaaaaaaaaaaaaa,\n    bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,\n    cccccccccccccccccccccccccccc,\n    ddddddddd,\n)\ncall(a, b)\ncall(\n    a,\n    b,\n)\nx = {\"key\": value_one, \"other\": [1, 2, 3], **rest}\n\n\ndef function(\n    argument_number_one, argument_number_two, argument_number_three, argument_four\n) -> int:\n    pass\n\n\nfrom module import a, b\nfrom module import (\n    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,\n    bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,\n    ccccccccccccccccccccc,\n)\n"
    );
}

#[test]
fn operators() {
    assert_eq!(
        fmt(
            "result = some_function_name(argument_one) + another_function_name(argument_two, argument_three)\nvalue = aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb + cccccccccccccccccccccccccccccc\nif aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa and bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb or cccccccccccccccccc:\n    pass\nx = a if b else c\ny = a**2 + b ** c.d - e[1:2] + f[a+1 :]\nprint(* args, ** kwargs)\nz = not x\nreturn_ = (yield)\n"
        ),
        "result = some_function_name(argument_one) + another_function_name(\n    argument_two, argument_three\n)\nvalue = (\n    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n    + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n    + cccccccccccccccccccccccccccccc\n)\nif (\n    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n    and bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n    or cccccccccccccccccc\n):\n    pass\nx = a if b else c\ny = a**2 + b**c.d - e[1:2] + f[a + 1 :]\nprint(*args, **kwargs)\nz = not x\nreturn_ = yield\n"
    );
}

#[test]
fn chains() {
    assert_eq!(
        fmt(
            "session.query(User).filter(User.id == 1).filter(User.name == \"aaaaaaaaaaaaaaaaaaaaaaaa\").all()\nx = session.query(User).filter(User.id == 1).filter(User.name == \"aaaaaaaaaaaaaaaaaaaaaaaa\").all()\nsome_object.some_attribute.another_attribute.yet_another.attr.more.attribute.more = some_function_name(argument_one)\n"
        ),
        "session.query(User).filter(User.id == 1).filter(\n    User.name == \"aaaaaaaaaaaaaaaaaaaaaaaa\"\n).all()\nx = (\n    session.query(User)\n    .filter(User.id == 1)\n    .filter(User.name == \"aaaaaaaaaaaaaaaaaaaaaaaa\")\n    .all()\n)\nsome_object.some_attribute.another_attribute.yet_another.attr.more.attribute.more = (\n    some_function_name(argument_one)\n)\n"
    );
}

#[test]
fn strings() {
    assert_eq!(
        fmt(
            "a = 'single'\nb = \"it's\"\nc = 'say \"hi\"'\nd = U\"unicode\" + B\"bytes\" + Rb\"raw\"\ne = \"implicit\" \"concatenation\"\nf = (\"long implicit concatenated string that does not fit on the line \" \"at all because it is long\")\ng = 0XFF + 1E5 + 0O17 + 1_0j\ndef h():\n    '''  Docstring with trailing space.   \n\n       indented more\n    '''\n"
        ),
        "a = \"single\"\nb = \"it's\"\nc = 'say \"hi\"'\nd = \"unicode\" + b\"bytes\" + Rb\"raw\"\ne = \"implicitconcatenation\"\nf = (\n    \"long implicit concatenated string that does not fit on the line \"\n    \"at all because it is long\"\n)\ng = 0xFF + 1e5 + 0o17 + 1_0j\n\n\ndef h():\n    \"\"\"Docstring with trailing space.\n\n    indented more\n    \"\"\"\n"
    );
}

#[test]
fn comments() {
    assert_eq!(
        fmt(
            "#comment without space\nx = 1 # trailing\n#!not a shebang\ndef f(\n    a,  # first\n    b,\n):\n    # leading\n    pass\n    # end of block\n\n# between\ny = [\n    1,\n    # inside\n]\n"
        ),
        "# comment without space\nx = 1  # trailing\n\n\n#!not a shebang\ndef f(\n    a,  # first\n    b,\n):\n    # leading\n    pass\n    # end of block\n\n\n# between\ny = [\n    1,\n    # inside\n]\n"
    );
}

#[test]
fn ignore() {
    assert_eq!(
        fmt(
            "# fmt: off\nx   =   [1,2,\n         3]\n# fmt: on\ny   =   [1,2]\nz   =   {1:2}  # fmt: skip\n"
        ),
        "# fmt: off\nx   =   [1,2,\n         3]\n# fmt: on\ny = [1, 2]\nz   =   {1:2}  # fmt: skip\n"
    );
}

/// A block kept by `# fmt: off` moves with its head: its lines keep their depth relative to it.
#[test]
fn fmt_off_block_moves_with_its_head() {
    assert_eq!(
        fmt("def t():\n # fmt: off\n if x:\n  pass\n else:\n  other\n # fmt: on\n f\n"),
        "def t():\n    # fmt: off\n    if x:\n     pass\n    else:\n     other\n    # fmt: on\n    f\n"
    );
}

/// The parentheses of `with ((a, b)):` are the one item's: `with (a, b):` has two items.
#[test]
fn with_one_parenthesized_item_keeps_its_parentheses() {
    assert_eq!(
        fmt("with ((a, b)): ...\nwith ((x := 1)): ...\n"),
        "with ((a, b)):\n    ...\nwith (x := 1):\n    ...\n"
    );
}

/// A raw docstring that starts with a blank loses it, as any other.
#[test]
fn raw_docstring_loses_its_leading_blank() {
    assert_eq!(
        fmt("def f():\n    r\"\"\" dtext\n    more\"\"\"\n"),
        "def f():\n    r\"\"\"dtext\n    more\"\"\"\n"
    );
}

/// A backslash continuation in a docstring: the continued line is part of the value, so the
/// docstring stays as written (Black and ruff).
#[test]
fn docstring_with_a_backslash_continuation_stays_as_written() {
    let input = "def f():\n    \"\"\"a =>\\\n  b\n   c\"\"\"\n";
    assert_eq!(fmt(input), input);
}

#[test]
fn statements() {
    assert_eq!(
        fmt(
            "with open(\"a\") as f, open(\"b\") as g:\n    pass\nwith (open(\"a\") as f, open(\"b\") as g,):\n    pass\ntry:\n    pass\nexcept (A, B) as e:\n    raise X from e\nelse:\n    pass\nfinally:\n    pass\nfor (i, j) in pairs:\n    pass\nmatch command:\n    case [1, *rest] if rest:\n        pass\n    case {\"k\": v} | None:\n        pass\ndel (a), b\nassert x, \"message\"\nglobal_ = lambda x, *a, k=1: x\nasync def f():\n    async with a as b:\n        await c\nclass A(): ...\nclass B(Base, metaclass=M):\n    x: int = 1\n"
        ),
        "with open(\"a\") as f, open(\"b\") as g:\n    pass\nwith (\n    open(\"a\") as f,\n    open(\"b\") as g,\n):\n    pass\ntry:\n    pass\nexcept (A, B) as e:\n    raise X from e\nelse:\n    pass\nfinally:\n    pass\nfor i, j in pairs:\n    pass\nmatch command:\n    case [1, *rest] if rest:\n        pass\n    case {\"k\": v} | None:\n        pass\ndel (a), b\nassert x, \"message\"\nglobal_ = lambda x, *a, k=1: x\n\n\nasync def f():\n    async with a as b:\n        await c\n\n\nclass A: ...\n\n\nclass B(Base, metaclass=M):\n    x: int = 1\n"
    );
}

#[test]
fn sudsy_ignore_keeps_a_statement() {
    assert_eq!(
        fmt("# sudsy-ignore\nw   =   (1,)\nv   =   (1,)\n"),
        "# sudsy-ignore\nw   =   (1,)\nv = (1,)\n"
    );
}

#[test]
fn options() {
    assert_eq!(
        fmt_with(
            vec![("quote_style", OptionValue::String("single".into()))],
            "a = \"x\"\nb = \"it's\"\n"
        ),
        "a = 'x'\nb = \"it's\"\n"
    );
    assert_eq!(
        fmt_with(
            vec![("magic_trailing_comma", OptionValue::String("ignore".into()))],
            "f(a, b,)\nx = [1, 2,]\n"
        ),
        "f(a, b)\nx = [1, 2]\n"
    );
    assert_eq!(
        fmt_with(
            vec![("line_width", OptionValue::Int(30))],
            "function_name(aaa, bbb, ccc, ddd)\n"
        ),
        "function_name(\n    aaa, bbb, ccc, ddd\n)\n"
    );
    assert_eq!(
        fmt_with(
            vec![("indent_style", OptionValue::String("tab".into()))],
            "if x:\n    y\n"
        ),
        "if x:\n\ty\n"
    );
}

/// Comments between the parts of a lambda keep it parenthesized (ruff moves them; `fmt` holds the
/// comments, the meaning and idempotency).
#[test]
fn lambda_comments() {
    fmt("(\n    lambda\n    # comment\n    *x: x\n)\n(\n    lambda:\n    # comment\n    x\n)\n");
}

/// A decimal integer or float is parenthesized before `.attr`.
#[test]
fn number_attribute() {
    assert_eq!(
        fmt("x = 123456789 .bit_count()\ny = 0XB1 .real\nz = 1.5J.imag\nw = 1.e1 .real\n"),
        "x = (123456789).bit_count()\ny = 0xB1.real\nz = 1.5j.imag\nw = (1.0e1).real\n"
    );
}

/// `del a, b` parenthesizes its targets as a tuple when they do not fit.
#[test]
fn delete_targets() {
    assert_eq!(
        fmt(
            "del a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a\ndel (a), b\ndel (a, b)\n"
        ),
        "del a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a, a\ndel (a), b\ndel (a, b)\n"
    );
}

/// Escapes in triple-quoted strings stay.
#[test]
fn triple_quote_escapes() {
    assert_eq!(
        fmt("x = '''\\'''\\\"'''\ny = '''a\\\"'''\nw = '''\\\\\"'''\n"),
        "x = \"\"\"\\'''\\\"\"\"\"\ny = \"\"\"a\\\"\"\"\"\nw = '''\\\\\"'''\n"
    );
}

/// A pattern in parentheses is formatted like one without.
#[test]
fn parenthesized_pattern() {
    assert_eq!(
        fmt(
            "match x:\n    case (\n        \"abcd\" | \"abcd\" | \"abcd\" | \"abcd\" | \"abcd\" | \"abcd\" | \"abcd\" | \"abcd\" | \"abcd\" | \"abcd\" | \"abcd\"\n    ):\n        pass\n    case (\"a\" | \"b\"):\n        pass\n"
        ),
        "match x:\n    case (\n        \"abcd\"\n        | \"abcd\"\n        | \"abcd\"\n        | \"abcd\"\n        | \"abcd\"\n        | \"abcd\"\n        | \"abcd\"\n        | \"abcd\"\n        | \"abcd\"\n        | \"abcd\"\n        | \"abcd\"\n    ):\n        pass\n    case \"a\" | \"b\":\n        pass\n"
    );
}

/// A comment between `not` and its operand keeps the parentheses.
#[test]
fn comment_after_unary_operator() {
    assert_eq!(
        fmt("if (\n  not\n  # comment\n  (a)):\n    pass\n"),
        "if (\n    not\n    # comment\n    (a)\n):\n    pass\n"
    );
}

/// A tuple target breaks one item per line inside parentheses; a trailing comma keeps it expanded.
#[test]
fn for_target_tuple() {
    assert_eq!(
        fmt(
            "for index, columns, unique, primary, orders, type_, definition, options in cursor.fetchall():\n    pass\nfor (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccccccccccccccc) in x:\n    pass\nfor (\n    a,\n    b,\n) in c:\n    pass\n"
        ),
        "for (\n    index,\n    columns,\n    unique,\n    primary,\n    orders,\n    type_,\n    definition,\n    options,\n) in cursor.fetchall():\n    pass\nfor (\n    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,\n    bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,\n    cccccccccccccccccccccccccc,\n) in x:\n    pass\nfor (\n    a,\n    b,\n) in c:\n    pass\n"
    );
}

/// A comment in a parenthesized target keeps its parentheses.
#[test]
fn for_target_comment() {
    assert_eq!(
        fmt(
            "for (\n    # leading comment\n    column_name, [\n    referenced_column_name,\n]) in relations.items():\n    pass\n"
        ),
        "for (\n    # leading comment\n    column_name,\n    [\n        referenced_column_name,\n    ],\n) in relations.items():\n    pass\n"
    );
}

/// Own-line comments before the `)` of an import.
#[test]
fn import_end_comments() {
    assert_eq!(
        fmt("from foo import (\n    bar,\n    # qux\n)\nfrom x import (\n    a,\n    # end\n)\n"),
        "from foo import (\n    bar,\n    # qux\n)\nfrom x import (\n    a,\n    # end\n)\n"
    );
}

/// A `...` body stays on its own line after a comment on the header.
#[test]
fn ellipsis_body_with_header_comment() {
    assert_eq!(
        fmt(
            "class A:\n    def f(self):  # c1\n        ...  # c2\n    def g(self):\n        ...\n    def h(self): ...  # c3\n"
        ),
        "class A:\n    def f(self):  # c1\n        ...  # c2\n    def g(self): ...\n    def h(self): ...  # c3\n"
    );
}

/// Comments of a parenthesized `with` list.
#[test]
fn with_items_comments() {
    assert_eq!(
        fmt(
            "with (\n    # First\n    a() as b,\n    # Second\n    c(),\n    # Last\n):\n    pass\n"
        ),
        "with (\n    # First\n    a() as b,\n    # Second\n    c(),\n    # Last\n):\n    pass\n"
    );
}

/// Comments inside an attribute chain parenthesize it.
#[test]
fn attribute_chain_comments() {
    assert_eq!(
        fmt(
            "x31 = (\n    a\n    # own line\n    .b\n)\nx331 = (\n    a.\n    # own line 3\n    b\n)\n"
        ),
        "x31 = (\n    a\n    # own line\n    .b\n)\nx331 = (\n    a.\n    # own line 3\n    b\n)\n"
    );
}

/// A comment after a trailing `;`, `# fmt: skip` after one.
#[test]
fn semicolon_comments() {
    assert_eq!(
        fmt("x = 1;  # fmt: skip\ny = 1   ; # fmt: skip\n_;  # semicolon comment\n"),
        "x = 1;  # fmt: skip\ny = 1   ;  # fmt: skip\n_  # semicolon comment\n"
    );
}

/// A comment after the `;` that ends a block, even one kept by `# fmt: off`.
#[test]
fn semicolon_comment_at_block_end() {
    assert_eq!(
        fmt("def f():\n    if True:\n        x = 1 ;  # comment\n"),
        "def f():\n    if True:\n        x = 1  # comment\n"
    );
    fmt("def f():\n    # fmt: off\n    if True:\n        x = 1 \\\n            ;  # comment\n");
}

/// A comment after an operator stays with the operand before it.
#[test]
fn operator_comment() {
    assert_eq!(
        fmt("c = (a\n     > # test trailing comment\n     b\n     )\n(a == # comment\n b\n )\n"),
        "c = (\n    a  # test trailing comment\n    > b\n)\n(\n    a  # comment\n    == b\n)\n"
    );
}

/// An implicit concatenation of plain strings is a docstring.
#[test]
fn implicit_concatenated_docstring() {
    assert_eq!(
        fmt(
            "def a():\n    \"    This is a \" \"implicit\" \"concatenated\" \"docstring\"\n\ndef b():\n    \"This is a \" \"implicit\" \"concatenated\" \"docstring    \"\n"
        ),
        "def a():\n    \"This is a implicitconcatenateddocstring\"\n\n\ndef b():\n    \"This is a implicitconcatenateddocstring\"\n"
    );
}

/// Each input once changed on a second format: the comment after an attribute chain's head, after
/// an operand before its operator, inside a lambda, and after the parts of an implicit
/// concatenation.
#[test]
fn comments_stable() {
    assert_eq!(
        fmt(
            "variable = (\n    something # a comment\n    .first_method(\"some string\")\n)\nrows = [(1 << j) |    # first\n        (1 << (n + i-j + n-1)) |    # second\n        (1 << (n + 2*n-1 + i+j))\n        for j in rangen]\n(\n    lambda  # comment 1\n    *args, **kwargs: # comment 2\n    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(*args, **kwargs) + 1\n)\n____aaa = \"aaaaaaaaaaaaaaaaaaaaa\" \"aaaaaaaaaaaaaaaaaabbbbbbbbbbbbbbbbbbbbbbbbbbbvvvvvvvvvvvvvvv\"  # c\nc = (a\n     +\n     \"a\" \"b\" # comment\n     * b\n     )\n"
        ),
        "variable = (\n    something  # a comment\n    .first_method(\"some string\")\n)\nrows = [\n    (1 << j)  # first\n    | (1 << (n + i - j + n - 1))  # second\n    | (1 << (n + 2 * n - 1 + i + j))\n    for j in rangen\n]\n(\n    lambda  # comment 1\n    *args, **kwargs:  # comment 2\n    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(*args, **kwargs) + 1\n)\n____aaa = (\n    \"aaaaaaaaaaaaaaaaaaaaa\" \"aaaaaaaaaaaaaaaaaabbbbbbbbbbbbbbbbbbbbbbbbbbbvvvvvvvvvvvvvvv\"\n)  # c\nc = a + \"ab\" * b  # comment\n"
    );
}

/// A comment after the `]` of an inner subscript does not break that subscript (it once did on
/// the first format only), and a long `yield a, b` splits at the brackets of its last call.
#[test]
fn subscript_comment_and_tuple_yield_are_stable() {
    assert_eq!(fmt("n[t,p[i]#\n]:p\n"), "n[\n    t,\n    p[i],  #\n]: p\n");
    assert_eq!(
        fmt(
            "def g():\n    a, b = (yield get_first.asynq(first_argument), get_second.asynq(second_argument_xxxxxxx))\n"
        ),
        "def g():\n    a, b = yield get_first.asynq(first_argument), get_second.asynq(\n        second_argument_xxxxxxx\n    )\n"
    );
}

/// Output that did not parse: a target chain that broke before its dots (a target has no
/// parentheses) and a walrus in doubled parentheses (both pairs went).
#[test]
fn targets_and_doubled_walrus_parentheses_parse() {
    assert_eq!(
        fmt(
            "def f():\n    operation.setdefault(\"responses\", {}).setdefault(status_code, {}).setdefault(\"content\", {})[\"application/jsonl\"] = jsonl_content_xxxxxxxxx\n"
        ),
        "def f():\n    operation.setdefault(\"responses\", {}).setdefault(status_code, {}).setdefault(\n        \"content\", {}\n    )[\"application/jsonl\"] = jsonl_content_xxxxxxxxx\n"
    );
    assert_eq!(
        fmt("((x := 1))\ny = (((x := 1)))\n"),
        "(x := 1)\ny = (x := 1)\n"
    );
    // A doubled pair around a long operand is laid out like a single one (it once broke
    // only at the operators, without the pair's own line break).
    assert_eq!(
        fmt(
            "def f():\n    if (count is None and real_count > 0) or (\n        (count is not None and real_count == count)\n    ):\n        pass\n"
        ),
        "def f():\n    if (count is None and real_count > 0) or (\n        count is not None and real_count == count\n    ):\n        pass\n"
    );
    assert_eq!(
        fmt(
            "consume((((normalize(record) for record in records_loaded_from_the_database_for_today_and_yesterday))),)\n"
        ),
        "consume(\n    (\n        normalize(record)\n        for record in records_loaded_from_the_database_for_today_and_yesterday\n    ),\n)\n"
    );
}

/// Python 3.15 `lazy import` parses by default and keeps its keyword.
#[test]
fn lazy_imports_are_kept() {
    assert_eq!(
        fmt("lazy import os\nlazy from a import b\n"),
        "lazy import os\nlazy from a import b\n"
    );
}

/// What ruff does with a `;` and a power under a unary operator
/// (ruff 0.17.4 output for each input).
#[test]
fn semicolons_and_powers() {
    assert_eq!(fmt("a()\nb();\n\nc()\n"), "a()\nb()\nc()\n");
    assert_eq!(
        fmt("y = -x**3\nz = not a.b**2\n"),
        "y = -(x**3)\nz = not (a.b**2)\n"
    );
}

/// The options a notebook cell sets: the last `;` stays, a first string is no docstring and the
/// parentheses of an expression statement stay.
#[test]
fn cell_options() {
    let on = |name: &'static str, v: bool| (name, OptionValue::Bool(v));
    assert_eq!(
        fmt_with(vec![on("keep_final_semicolon", true)], "x=1;\ny=2;\n"),
        "x = 1\ny = 2;\n"
    );
    assert_eq!(
        fmt_with(vec![on("module_docstring", false)], "'''  a  '''\nx=1\n"),
        "\"\"\"  a  \"\"\"\nx = 1\n"
    );
    assert_eq!(
        fmt_with(
            vec![on("keep_statement_parentheses", true)],
            "(a.b(1))\nx=1\n"
        ),
        "(a.b(1))\nx = 1\n"
    );
}

/// A call on a plain name at the head of a `grouped` chain does not recurse into itself.
#[test]
fn grouped_chain_head_call() {
    let input = "x = Ellipse((0, 0), 4, 2, angle=angle)\n";
    assert_eq!(
        fmt_with(
            vec![("member_chain_style", OptionValue::String("grouped".into()))],
            input
        ),
        input
    );
}

#[test]
fn comment_after_escaped_newline_keeps_the_body_indent() {
    let out = fmt("def bob(): \\\n        # c\n    pass\n");
    assert!(
        out.lines().nth(1).unwrap().starts_with("    # c"),
        "{out:?}"
    );
}

#[test]
fn strings_in_the_fields_of_a_triple_quoted_f_string_keep_their_quotes_when_they_hold_quotes_or_debug_text()
 {
    let src = "x = f\"\"\"{'a(\"b\")' if g else 'c'} {'a' == \"b\"=}\"\"\"\n";
    assert_eq!(
        fmt(src),
        "x = f\"\"\"{'a(\"b\")' if g else \"c\"} {'a' == \"b\"=}\"\"\"\n"
    );
}

#[test]
fn syntax_newer_than_the_target_version_is_formatted_and_not_written_anew() {
    // The version error is a finding of the linter; the formatter keeps the quotes that the
    // target version could not write, and formats the rest.
    let target = vec![("target_version", OptionValue::String("3.10".into()))];
    assert_eq!(
        fmt_with(
            target,
            "x=1\nprint(f'{x[\"a\"]}')\nprint(f\"{x[\"a\"]}\")\n"
        ),
        "x = 1\nprint(f'{x[\"a\"]}')\nprint(f\"{x[\"a\"]}\")\n"
    );
}

/// A comment between `as` and the name needs the statement's parentheses: the output must parse.
#[test]
fn with_item_comment_after_as_keeps_the_parentheses() {
    assert_eq!(
        fmt("with (\n    a\n    as\n    # own\n    b\n): pass\n"),
        "with (\n    a as\n    # own\n    b,\n):\n    pass\n"
    );
}
