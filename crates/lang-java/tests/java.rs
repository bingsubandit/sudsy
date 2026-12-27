use provider_api::format_testing::{
    assert_file_names, assert_formats, assert_lossless, assert_parses, bench_input_files,
    check_corpus,
};

/// Formats with every check of the shared helper (round trip, meaning, idempotency, comments),
/// with google-java-format's two columns (the default is four).
#[track_caller]
fn fmt(input: &str) -> String {
    let mut formatting =
        provider_api::format_testing::Formatting::new(lang_java::provider(), "A.java");
    formatting.options = vec![("indent_size", core_config::OptionValue::Int(2))];
    core_format::testing::assert_formats(&formatting, input)
}

/// Every `.java` file of the pinned corpus (`tests/conformance/fetch-java-corpus.sh`) parses,
/// formats with the same tokens (the safety check) and idempotently.
///
/// `cargo test --profile corpus -p lang-java --test integration -- --ignored --nocapture conformance`
/// A module declaration lays out like a class body: one directive per line, comments kept.
#[test]
fn module_directives_stand_on_their_own_lines() {
    assert_eq!(
        fmt("module m {\n    requires static a; // x.*\n    requires b; // y\n}\n"),
        "module m {\n  requires static a; // x.*\n  requires b; // y\n}\n"
    );
}

/// A long `//` comment is wrapped at the line width; the shared meaning and comment checks compare its
/// words, wherever the lines break.
#[test]
fn long_line_comments_wrap_without_a_meaning_change() {
    let out = fmt(
        "class A {\n  // Get the least upper bound of the types of all expressions that the argument matches and more words to pass the width.\n  int x;\n}\n",
    );
    assert!(
        out.contains("more\n  // words to pass the width.\n"),
        "{out}"
    );
}

#[test]
#[ignore]
fn conformance() {
    let (_, unparsed) = check_corpus(lang_java::provider(), "A.java", "java", &["java"]);
    assert!(
        unparsed.is_empty(),
        "valid files with syntax errors: {unparsed:#?}"
    );
}

#[test]
fn file_names() {
    assert_file_names(
        &lang_java::provider(),
        &["A.java", "src/main/java/a/B.java"],
        &["A.class", "A.javascript", "pom.xml"],
    );
}

#[test]
fn bench_inputs_parse() {
    for (name, text) in bench_input_files("java") {
        assert_parses(&lang_java::provider(), &name, &text);
    }
}

/// Modern syntax: records, sealed types, switch patterns and guards, text blocks, modules.
#[test]
fn java_21_syntax_parses() {
    let p = lang_java::provider();
    assert_parses(
        &p,
        "A.java",
        r#"package a.b;
import static java.util.Map.*;
public sealed interface Shape permits Circle, Square {}
record Circle(double r) implements Shape { Circle { if (r < 0) throw new IllegalArgumentException(); } }
final class Square implements Shape { int s; }
class T<X extends Number & Comparable<X>> {
  @SuppressWarnings({"a", "b"}) <Y> Y f(Object o, int... xs) throws Exception {
    var t = """
        text \{o}
        """;
    return switch (o) {
      case Circle(double r) when r > 1 -> (Y) (Object) r;
      case String s -> null;
      default -> { yield null; }
    };
  }
}
"#,
    );
    assert_parses(
        &p,
        "module-info.java",
        "open module a.b { requires transitive c; exports d to e, f; }\n",
    );
}

#[test]
fn syntax_errors_stay_lossless() {
    let parsed = assert_lossless(&lang_java::provider(), "A.java", "class A { int x = ; \n");
    assert!(!parsed.errors.is_empty());
}

/// Imports: `static` first, the others in ASCII order, no duplicates, one blank line between the
/// two groups; a comment between imports leaves the list as written.
#[test]
fn imports_sort_static_first() {
    assert_eq!(
        fmt(
            "package a;\nimport b.C;\nimport static d.E.f;\nimport a.B;\nimport b.C;\n\nclass A {}\n"
        ),
        "package a;\n\nimport static d.E.f;\n\nimport a.B;\nimport b.C;\n\nclass A {}\n"
    );
    assert_eq!(
        fmt("import b.C;\n// x\nimport a.B;\nclass A {}\n"),
        "import b.C;\n// x\nimport a.B;\n\nclass A {}\n"
    );
}

/// The rewrite layer: a `;` that ends nothing is dropped (`[rewrite]` rows) and the modifiers go in
/// the order of the Java Language Specification (the `modifier-order` rule's fix).
#[test]
fn rewrites_run_before_layout() {
    // (`fmt`'s checks compare the input's tokens with the output's, which the rewrites change)
    let provider = lang_java::provider();
    let mut options = provider_api::LanguageProvider::option_schema(&provider).defaults();
    options.set(
        core_config::opt::INDENT_SIZE,
        core_config::OptionValue::Int(2),
    );
    let run = |text: &str| {
        let file = provider_api::SourceFile::new("A.java", 1, text);
        let directives = core_format::DirectiveTable::default();
        provider_api::format_file(&provider, &file, &options, &directives).unwrap()
    };
    assert_eq!(
        run("class A {\n  int x;;\n  ;\n  void f() { ; int a = 1;; }\n};\n"),
        "class A {\n  int x;\n\n  void f() {\n    int a = 1;\n  }\n}\n"
    );
    assert_eq!(
        run(
            "class A {\n  static public final int X = 1;\n  @Deprecated final private synchronized void f() {}\n}\n"
        ),
        "class A {\n  public static final int X = 1;\n\n  @Deprecated\n  private final synchronized void f() {}\n}\n"
    );
}

/// google-java-format's layout: blank lines between members, wrapped parameters, `throws` and
/// string concatenations, one-line chains, enum constants one per line.
#[test]
fn layout_follows_google_java_format() {
    let input = "package a.b;
import java.util.List;
class A<T> extends B implements C {
  private final int x=1;
  A(int x){this.x=x;}
  public <R> R fold(R init,java.util.function.BiFunction<R,? super T,R> f,boolean parallel,int limit) throws Exception{
    if(x>1)return init; else if(x<0){return null;}
    String s=\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"+init+\"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\"+limit+\"cccccccccccccccccccccccccccc\";
    return items.stream().filter(v->v!=null).map(Object::toString).collect(Collectors.toList());
  }
}
enum E { A, B, // two
  C; }
";
    assert_eq!(
        fmt(input),
        "package a.b;

import java.util.List;

class A<T> extends B implements C {
  private final int x = 1;

  A(int x) {
    this.x = x;
  }

  public <R> R fold(
      R init, java.util.function.BiFunction<R, ? super T, R> f, boolean parallel, int limit)
      throws Exception {
    if (x > 1) return init;
    else if (x < 0) {
      return null;
    }
    String s =
        \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"
            + init
            + \"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\"
            + limit
            + \"cccccccccccccccccccccccccccc\";
    return items.stream().filter(v -> v != null).map(Object::toString).collect(Collectors.toList());
  }
}

enum E {
  A,
  B, // two
  C;
}
"
    );
}

/// A line comment keeps its line: after an operator the operand moves below it, after `else`
/// the `if` does.
#[test]
fn line_comments_keep_their_line() {
    fmt("class A {
  void f() {
    int x = a + // first
        b;
    if (a) {
    } else // note
    if (b) {
    }
    foo(
        1, // one
        2);
  }
}
");
}

/// Three line comments in a call chain reach a fixed point: the third goes on a line of its own at
/// the indent of the next chain line.
#[test]
fn comment_chain_after_a_call_is_stable() {
    fmt("class A {
  void f() {
    r().s( // a
        \"\" // b
    ) // c
        .n();
  }
}
");
}

/// The width of a line comment that ends the line counts for the text between it and the line
/// break, so an enum constant that follows an annotation and its comment is laid out like one that
/// has the comment after it.
#[test]
fn a_comment_after_an_annotation_counts_for_the_constant_after_it() {
    fmt("enum E {
  @SuppressLint(\"InlinedApi\") // introduced in API 23
  EXTERNAL(\"external\", CameraCharacteristics.LENS_FACING_EXTERNAL);
}
");
}

/// The default is four columns of indentation (continuations double it).
#[test]
fn the_default_is_a_four_column_indent() {
    assert_eq!(
        assert_formats(
            lang_java::provider(),
            "A.java",
            "class A { void f() { g(); } }\n"
        ),
        "class A {\n    void f() {\n        g();\n    }\n}\n"
    );
}

/// The fields of the roles resolve to the parts a layout or binder reads, and the tree fits the
/// bodies.
#[test]
fn role_fields_resolve() {
    use provider_api::{LanguageProvider, SourceFile};
    let p = lang_java::provider();
    let g = p.grammar();
    let src = "class A { int[] f(int a) { x = a > 1 ? a : -a; b.c(a).d[1] = new E(a); i++; return a; } }\n";
    let tree = p.parse(&SourceFile::new("A.java", 1, src)).unwrap().tree;
    core_syntax::shape::ShapeChecker::new(g)
        .check(&tree)
        .unwrap();
    let field = |kind: &str, nth: usize, field: &str| {
        let node = tree
            .descendants()
            .filter(|n| g.name(n.kind()) == kind)
            .nth(nth)
            .unwrap();
        g.slot(&node, field)
            .map(|e| e.to_string().trim().to_string())
    };
    assert_eq!(field("MethodDeclaration", 0, "name").unwrap(), "f");
    assert_eq!(field("ClassDeclarationCore", 0, "name").unwrap(), "A");
    assert_eq!(field("MethodInvocation", 0, "callee").unwrap(), "c");
    assert_eq!(field("MethodInvocation", 0, "object").unwrap(), "b");
    assert_eq!(field("ObjectCreationExpression", 0, "callee").unwrap(), "E");
    assert_eq!(field("AssignmentExpression", 0, "left").unwrap(), "x");
    assert_eq!(field("AssignmentExpression", 0, "operator").unwrap(), "=");
    assert_eq!(field("BinaryExpression", 0, "left").unwrap(), "a");
    assert_eq!(field("BinaryExpression", 0, "operator").unwrap(), ">");
    assert_eq!(field("TernaryExpression", 0, "else").unwrap(), "-a");
    assert_eq!(field("UpdateExpression", 0, "operator").unwrap(), "++");
    assert_eq!(field("ArrayAccess", 0, "arguments").unwrap(), "1");
}

/// Every corpus file that parses fits the bodies of `java.grammar`.
///
/// `cargo test --profile corpus -p lang-java --test integration -- --ignored fits_the_grammar`
#[test]
#[ignore]
fn corpus_fits_the_grammar() {
    provider_api::format_testing::check_corpus_shapes(lang_java::provider(), "java", &["java"]);
}

#[test]
fn two_line_comments_after_an_argument_and_its_parenthesis_are_stable() {
    fmt(
        "class A {\n  void m() {\n    new B(C.class) //\n      .p(\"x\") //\n      .q( //\n          \"y\" //\n      ) //\n      .r(new D()) //\n      .run();\n  }\n}\n",
    );
}

#[test]
fn wrapped_rows_of_an_array_table_are_read_back_as_rows() {
    // The rows of the source are too wide at their depth: a row continues on an indented line.
    fmt(
        "class A {\n  void t() {\n    g(new UUID(1,2), C.f(new byte[] {\n        (byte) 0xff, (byte) 0xff, (byte) 0xff, (byte) 0xff, (byte) 0xff, (byte) 0xff,\n        (byte) 0xff, (byte) 0xff, (byte) 0xff, (byte) 0xff, (byte) 0xff, (byte) 0xff,\n        (byte) 0xff, (byte) 0xff, (byte) 0xff, (byte) 0xff}, 0));\n  }\n}\n",
    );
}

/// A comment behind the last declaration of the file stays (the end of the file is no element of
/// the declarations).
#[test]
fn a_comment_after_the_last_declaration_stays() {
    assert_eq!(
        fmt("class A {\n  int x;\n}\n// end\n"),
        "class A {\n  int x;\n}\n// end\n"
    );
}

/// A second comment that follows a statement ending in `)));` stands at the statement's indent
/// (the second format reads it as a comment before the `}`).
#[test]
fn a_second_comment_after_a_statement_stands_at_its_indent() {
    fmt(
        "class A {\n    void f() {\n        g(r, //\n                h( //\n                        x //\n                ) //\n        );\n    }\n}\n",
    );
}
