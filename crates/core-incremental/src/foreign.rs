//! Files of another dialect or a template language: a file whose text matches a `foreign` row of
//! its language and does not parse is skipped by every command (see
//! [`provider_api::Foreign`]).
//!
//! concept: none (infrastructure: foreign dialects)

use crate::queries::{parse, selection};
use crate::{Db, File, Stage};

/// Why a file is left untouched.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{kind} file skipped ({reason})")]
pub struct Skipped {
    pub kind: &'static str,
    pub reason: &'static str,
}

/// The foreign kind of `file`, when its text matches a row of its language and the language's
/// parser refuses it. A file that parses stays in the run, whatever its text looks like.
pub fn skipped(db: &dyn Db, file: File) -> Option<Skipped> {
    let sel = selection(db, file).as_ref()?;
    let rows = db.providers()[sel.provider].foreign();
    if rows.is_empty() {
        return None;
    }
    let unparsed = match parse(db, file) {
        Ok(parsed) => !parsed.errors.is_empty(),
        Err(failure) => failure.stage == Stage::Parse,
    };
    // The patterns are built only for a file that does not parse.
    let row = unparsed.then(|| rows.iter().find(|r| r.matches(file.text(db))))??;
    Some(Skipped {
        kind: row.kind,
        reason: row.reason,
    })
}
