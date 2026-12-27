//! The fix loop: collect fixes, drop overlapping ones by rule
//! priority, apply, re-parse, re-run the rules; repeat until nothing changes or 10 iterations.
//!
//! concept: none (infrastructure: fix loop)

use crate::diagnostic::{Diagnostic, Fix, FixKind};
use core_syntax::TextRange;

/// Most rounds of collect, apply and re-run.
pub const MAX_ITERATIONS: usize = 10;

fn overlaps(a: TextRange, b: TextRange) -> bool {
    if a.is_empty() && b.is_empty() {
        return a.start() == b.start();
    }
    a.start() < b.end() && b.start() < a.end()
}

/// The fixes to apply in one round: for each diagnostic the first fix `applies`, in priority
/// order (category, rule, position); a fix that overlaps an accepted one waits for the next round.
pub fn select(diagnostics: &[Diagnostic], applies: impl Fn(&Fix) -> bool) -> Vec<&Fix> {
    let mut candidates: Vec<(&Diagnostic, &Fix)> = diagnostics
        .iter()
        .filter_map(|d| d.fixes.iter().find(|f| applies(f)).map(|f| (d, f)))
        .collect();
    candidates.sort_by_key(|(d, _)| (d.category, d.rule.clone(), d.range.start()));
    let mut chosen: Vec<&Fix> = Vec::new();
    for (_, fix) in candidates {
        let clash = fix.edits.iter().any(|e| {
            chosen
                .iter()
                .any(|c| c.edits.iter().any(|o| overlaps(e.range, o.range)))
        });
        if !clash {
            chosen.push(fix);
        }
    }
    chosen
}

/// `text` with the edits of `fixes` applied. The fixes must not overlap (see [`select`]).
pub fn apply(text: &str, fixes: &[&Fix]) -> String {
    let mut edits: Vec<_> = fixes.iter().flat_map(|f| &f.edits).collect();
    edits.sort_by_key(|e| (e.range.start(), e.range.end()));
    let mut out = String::with_capacity(text.len());
    let mut at = 0usize;
    for e in edits {
        let (start, end) = (
            u32::from(e.range.start()) as usize,
            u32::from(e.range.end()) as usize,
        );
        out.push_str(&text[at..start]);
        out.push_str(&e.text);
        at = end;
    }
    out.push_str(&text[at..]);
    out
}

/// Is `fix` (by identity, not by value: two findings can carry equal fixes) one of `chosen`?
fn picked(chosen: &[&Fix], fix: &Fix) -> bool {
    chosen.iter().any(|c| std::ptr::eq(*c, fix))
}

/// What one run of the rules found.
pub struct Analysis {
    pub diagnostics: Vec<Diagnostic>,
    /// False when the text does not parse; fixes must not leave the file in that state.
    pub parses: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct FixOutcome {
    pub text: String,
    pub applied: usize,
    /// Of `applied`, the unsafe fixes.
    pub applied_unsafe: usize,
    pub iterations: usize,
    /// Set when a round's result did not parse: the rules whose fixes broke the parse are dropped
    /// and named here; when the kept rules break it together, the round is undone, the loop stops
    /// and all rules of the round are named.
    pub broke: Option<Vec<String>>,
}

/// Applies fixes of the kinds `applies` accepts until none are left. `analyze` runs the rules on
/// a text. A round whose result does not parse is retried rule by rule: the rules whose fixes
/// break the parse are dropped (and named in `broke`), the others still apply.
pub fn fix_loop<E>(
    text: String,
    applies: impl Fn(&Fix) -> bool,
    mut analyze: impl FnMut(&str) -> Result<Analysis, E>,
) -> Result<FixOutcome, E> {
    let mut out = FixOutcome {
        text,
        applied: 0,
        applied_unsafe: 0,
        iterations: 0,
        broke: None,
    };
    let mut dropped: Vec<String> = Vec::new();
    let mut analysis = analyze(&out.text)?;
    for _ in 0..MAX_ITERATIONS {
        if !analysis.parses {
            break;
        }
        let kept: Vec<Diagnostic>;
        let diagnostics = if dropped.is_empty() {
            &analysis.diagnostics
        } else {
            kept = (analysis.diagnostics.iter())
                .filter(|d| !dropped.contains(&d.rule))
                .cloned()
                .collect();
            &kept
        };
        let mut chosen = select(diagnostics, &applies);
        if chosen.is_empty() {
            break;
        }
        let mut next = apply(&out.text, &chosen);
        if next == out.text {
            break;
        }
        let mut after = analyze(&next)?;
        if !after.parses {
            let mut rules: Vec<&str> = (diagnostics.iter())
                .filter(|d| d.fixes.iter().any(|f| picked(&chosen, f)))
                .map(|d| d.rule.as_str())
                .collect();
            rules.sort_unstable();
            rules.dedup();
            let mut good: Vec<&Fix> = Vec::new();
            let mut kept_rules: Vec<String> = Vec::new();
            for rule in rules {
                let group: Vec<&Fix> = (diagnostics.iter())
                    .filter(|d| d.rule == rule)
                    .flat_map(|d| d.fixes.iter())
                    .filter(|f| picked(&chosen, f))
                    .collect();
                if analyze(&apply(&out.text, &group))?.parses {
                    good.extend(group);
                    kept_rules.push(rule.to_string());
                } else {
                    dropped.push(rule.to_string());
                }
            }
            chosen = good;
            out.broke = Some(dropped.clone());
            if chosen.is_empty() {
                return Ok(out);
            }
            next = apply(&out.text, &chosen);
            // The kept rules together parse unless they interact; then the round is undone.
            after = analyze(&next)?;
            if !after.parses {
                // Each rule parses alone, together they do not: all of them are named.
                dropped.extend(kept_rules);
                out.broke = Some(dropped);
                return Ok(out);
            }
        }
        out.iterations += 1;
        out.applied += chosen.len();
        out.applied_unsafe += chosen.iter().filter(|f| f.kind == FixKind::Unsafe).count();
        out.text = next;
        analysis = after;
    }
    Ok(out)
}
