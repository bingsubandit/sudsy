//! Sudsy's hand-written parser (crates/lang-rust: lossless tree, error nodes, every edition's syntax accepted).
//! No edition input: edition-only constructs are rules of ours, not parse errors.
use core_syntax::SyntaxKind;
use evidence_rust_parsers::{best_of, load, mutant, probes, report, Item};
use std::hint::black_box;
use std::path::Path;

/// Bytes of the outermost ERROR nodes of a tree.
fn error_bytes(root: &core_syntax::SyntaxNode) -> usize {
    root.descendants()
        .filter(|n| n.kind() == SyntaxKind::ERROR && !n.ancestors().skip(1).any(|a| a.kind() == SyntaxKind::ERROR))
        .map(|n| usize::from(n.text_range().len()))
        .sum()
}

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let list = std::env::args().nth(1).expect("usage: sudsy <list.tsv>");
    let mut items: Vec<Item> = load(Path::new(&list));
    // the provider pipeline hands the parser the text without its byte order mark
    for i in &mut items {
        i.text = i.text.trim_start_matches('\u{feff}').to_string();
    }

    let errors: Vec<bool> = items.iter().map(|i| !lang_rust::parse(&i.text).errors.is_empty()).collect();
    let (secs, _) = best_of(5, || {
        items.iter().map(|i| black_box(usize::from(lang_rust::parse(&i.text).tree.text_range().len()))).sum::<usize>()
    });
    let mutants: Vec<(bool, f64)> = items
        .iter()
        .filter_map(|i| mutant(&i.text))
        .map(|m| {
            let p = lang_rust::parse(&m);
            (!p.errors.is_empty(), error_bytes(&p.tree) as f64 / m.len().max(1) as f64)
        })
        .collect();
    let probe_rows: Vec<(String, String, bool)> = probes(&dir.join("probes"))
        .into_iter()
        .map(|(n, e, t)| (n, e, lang_rust::parse(&t).errors.is_empty()))
        .collect();
    report("sudsy hand-written (lang-rust)", &items, &errors, secs, &mutants, &probe_rows);
}
