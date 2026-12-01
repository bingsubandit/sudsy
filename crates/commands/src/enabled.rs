//! A language that is not on is skipped like an ignored file: its files leave the run, and one
//! stderr note per run names the languages that are off by default and the line that turns them on
//! (`docs/ai/config/sudsy-yaml.md`, `languages`).

use core_config::Enablement;
use core_incremental::{Database, Db};
use languages::Project;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// `paths` without the files of languages the project does not handle. A language the project
/// wrote `off` is silent; one that is off by default is counted in the note.
pub fn skip(
    db: &Database,
    project: &Project,
    paths: Vec<PathBuf>,
    sink: &crate::session::Sink,
) -> Vec<PathBuf> {
    let providers = db.providers();
    let mut off: BTreeMap<&str, usize> = BTreeMap::new();
    // One answer per language, not per file.
    let mut known: Vec<Option<(&str, Enablement)>> = vec![None; providers.len()];
    let kept = paths
        .into_iter()
        .filter(|path| {
            let Some(index) = db.provider_index(path) else {
                return true;
            };
            let state =
                *known[index].get_or_insert_with(|| project.enablement(providers[index].as_ref()));
            match state {
                (_, Enablement::On) => true,
                (_, Enablement::OffByProject) => false,
                (language, Enablement::OffByDefault) => {
                    *off.entry(language).or_default() += 1;
                    false
                }
            }
        })
        .collect();
    if !off.is_empty() && sink.interactive() {
        sink.message(format_args!("{}", note(&off)));
    }
    kept
}

/// `note: 1 php, 3 rust file(s) skipped: ...; add `languages: { php: on, rust: on }` to sudsy.yaml`.
fn note(off: &BTreeMap<&str, usize>) -> String {
    let counts: Vec<String> = off.iter().map(|(l, n)| format!("{n} {l}")).collect();
    let line: Vec<String> = off.keys().map(|l| format!("{l}: on")).collect();
    format!(
        "note: {} file(s) skipped: not enabled by default yet; add `languages: {{ {} }}` to sudsy.yaml",
        counts.join(", "),
        line.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_names_every_language_and_the_line_to_add() {
        let off = BTreeMap::from([("php", 1), ("rust", 3)]);
        assert_eq!(
            note(&off),
            "note: 1 php, 3 rust file(s) skipped: not enabled by default yet; add `languages: { php: on, rust: on }` to sudsy.yaml"
        );
    }
}
