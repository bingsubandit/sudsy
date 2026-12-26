//! `TraversalCache::answer`: a question about a node is worked out once per file.

use core_rules::tree::TraversalCache;
use provider_api::{LanguageProvider, SourceFile};
use std::cell::Cell;

#[test]
fn a_trusted_answer_is_kept_and_an_untrusted_one_is_asked_again() {
    let parsed = (lang_json::provider())
        .parse(&SourceFile::new("a.json", 1, "[1, 2]"))
        .unwrap();
    let root = parsed.tree.clone();
    let cache = TraversalCache::default();
    let asked = Cell::new(0);
    let ask = |asker: usize, answer: Option<bool>| {
        cache.answer(asker, &root, || {
            asked.set(asked.get() + 1);
            answer
        })
    };
    assert!(ask(1, Some(true)));
    assert!(ask(1, Some(false)), "the first answer stands");
    assert_eq!(asked.get(), 1);
    assert!(!ask(2, None));
    assert!(ask(2, Some(true)), "an untrusted answer is not kept");
    assert_eq!(asked.get(), 3);
}

#[test]
fn a_part_of_a_file_is_ascii_when_no_non_ascii_run_touches_it() {
    use core_syntax::{TextRange, TextSize};
    let text = format!("{}é{}", "a".repeat(2000), "b".repeat(2000));
    let cache = TraversalCache::default();
    let range = |a: u32, b: u32| TextRange::new(TextSize::new(a), TextSize::new(b));
    assert!(!cache.ascii(&text));
    assert!(
        cache.ascii_in(&text, range(0, 2000)),
        "a long part before the run"
    );
    assert!(
        cache.ascii_in(&text, range(2002, 4002)),
        "a long part after the run"
    );
    assert!(
        !cache.ascii_in(&text, range(100, 3000)),
        "a long part over the run"
    );
    assert!(
        !cache.ascii_in(&text, range(1999, 2003)),
        "a short part over the run"
    );
    assert!(
        cache.ascii_in(&text, range(10, 20)),
        "a short part away from it"
    );
    assert!(TraversalCache::default().ascii("plain"));
}
