//! Pattern rules on Python.

use lang_python::provider;
use provider_api::testing::{lint_with, pattern_rules};

const RULE: &str = "id: spec\nlanguage: python\nmessage: m\nseverity: warn\n\
rule: { kind: InterpolatedStringFormatSpec, regex: \",\" }\n";

#[test]
fn a_rule_on_a_format_spec_kind_matches() {
    let ext = pattern_rules(&provider(), RULE);
    let hits = lint_with(
        &provider(),
        &ext,
        "a.py",
        "a = f\"{n:,} files\"\n",
        "spec: warn",
    );
    assert_eq!(hits.len(), 1);
}
