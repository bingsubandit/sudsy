//! Private parity run: formats the files of `$RP_DIR/list.tsv` into `$RP_DIR/out`.

use provider_api::LanguageProvider;
use provider_api::SourceFile;
use provider_api::format::format_file;

#[test]
#[ignore]
fn parity_dump() {
    let Ok(dir) = std::env::var("RP_DIR") else {
        return; // a debug tool: nothing to do in a conformance run
    };
    let dir = std::path::PathBuf::from(dir);
    let p = lang_rust::provider();
    let options = p.option_schema().defaults();
    let list = std::fs::read_to_string(dir.join("list.tsv")).unwrap();
    let (mut bytes, mut time) = (0usize, std::time::Duration::ZERO);
    for line in list.lines() {
        let mut it = line.splitn(3, '\t');
        let (i, ed, path) = (it.next().unwrap(), it.next().unwrap(), it.next().unwrap());
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        let text = text.trim_start_matches('\u{feff}').to_string();
        let mut options = options.clone();
        if ed == "2024" {
            p.option_schema()
                .apply(
                    &mut options,
                    "style_edition",
                    &core_config::OptionValue::String("two".into()),
                )
                .unwrap();
        }
        let file = SourceFile::new("a.rs", 1, &text);
        let t = std::time::Instant::now();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            format_file(&p, &file, &options, &core_format::DirectiveTable::default())
        }));
        time += t.elapsed();
        bytes += text.len();
        let out = match r {
            Ok(Ok(s)) => s,
            Ok(Err(e)) => format!("ERROR {e}"),
            Err(_) => "PANIC".to_string(),
        };
        let again = SourceFile::new("a.rs", 1, &out);
        if let Ok(Ok(s)) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            format_file(
                &p,
                &again,
                &options,
                &core_format::DirectiveTable::default(),
            )
        })) && s != out
        {
            eprintln!("SECOND {i} {path}");
            std::fs::write(dir.join(format!("{i}.second")), s).unwrap();
        }
        std::fs::write(dir.join("out").join(format!("{i}.rs")), out).unwrap();
    }
    eprintln!("format time {time:?} for {bytes} bytes");
}

/// Prints the tree of `$RP_FILE` (nodes indented, trivia left out).
#[test]
#[ignore]
fn tree_dump() {
    use core_syntax::SyntaxElement;
    let Ok(file) = std::env::var("RP_FILE") else {
        return; // a debug tool: nothing to do in a conformance run
    };
    fn walk(n: &core_syntax::SyntaxNode, d: usize, g: &core_syntax::Grammar) {
        println!("{}{}", "  ".repeat(d), g.name(n.kind()));
        for e in n.children_with_tokens() {
            match e {
                SyntaxElement::Node(c) => walk(&c, d + 1, g),
                SyntaxElement::Token(t) if t.text().is_empty() => {}
                SyntaxElement::Token(t) if g.is_trivia(t.kind()) => {
                    if std::env::var("RP_TRIVIA").is_ok() {
                        println!("{}~{:?}", "  ".repeat(d + 1), t.text())
                    }
                }
                SyntaxElement::Token(t) => println!("{}{:?}", "  ".repeat(d + 1), t.text()),
            }
        }
    }
    let text = std::fs::read_to_string(file).unwrap();
    let p = lang_rust::parse(&text);
    walk(&p.tree, 0, core_syntax::grammars::RUST.get());
}

/// Prints the formatted `$RP_FILE`.
#[test]
#[ignore]
fn fmt_one() {
    let Ok(file) = std::env::var("RP_FILE") else {
        return; // a debug tool: nothing to do in a conformance run
    };
    let p = lang_rust::provider();
    let mut options = p.option_schema().defaults();
    if std::env::var("RP_ED").is_ok_and(|e| e == "2024") && std::env::var("RP_SKIP").is_err() {
        p.option_schema()
            .apply(
                &mut options,
                "style_edition",
                &core_config::OptionValue::String("two".into()),
            )
            .unwrap();
    }
    let text = std::fs::read_to_string(file).unwrap();
    let file = SourceFile::new("a.rs", 1, text.trim_start_matches('\u{feff}'));
    match format_file(&p, &file, &options, &core_format::DirectiveTable::default()) {
        Ok(s) => print!("{s}"),
        Err(e) => println!("ERROR {e}"),
    }
}
