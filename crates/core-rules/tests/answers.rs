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
