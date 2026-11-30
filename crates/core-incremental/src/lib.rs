//! The incremental query engine, built on `salsa`.
//!
//! Core computations are queries memoized by what they read, so an edit recomputes only what
//! depends on it. Today's inputs are file text ([`File`]) and the config files
//! ([`ConfigFile`]); today's queries are in [`queries`]: `config`, `selection`, `options`,
//! `parse_settings`, `parse` and `format`. A query that fails returns the failure as a value
//! ([`Failure`]).
//!
//! Backdating: when a query re-executes to an equal value, its dependents are not re-run.
//! Equality of every value in the graph is structural: `GreenNode` compares its tree, config and
//! options compare their contents, and failures compare their messages.
//!
//! concept: none (glue: crate root)

mod db;
mod embedded;
mod failure;
mod foreign;
mod file_symbols;
mod fixing;
mod index;
mod index_view;
mod inputs;
mod intern;
mod module;
mod projects;
mod queries;
mod rules;
#[cfg(test)]
mod shared_tests;

pub use db::{Database, Db, EventHook, Providers};
pub use failure::{Failure, Stage};
pub use file_symbols::symbols;
pub use foreign::{Skipped, skipped};
pub use fixing::{fix_text, transient};
pub use index::{Answer, Found, Index};
pub use inputs::{
    ConfigFile, ExtensionSet, File, Project, ProjectEntry, Projects, WorkspaceRevision,
};
pub use module::{Siblings, Unit, directory_scope, module_diagnostics, module_facts};
pub use projects::{
    is_manifest, is_source, manifest_changed, manifests, open_projects, reads_index, source_globs,
};
pub use queries::{
    FileOptions, Parsed, Selection, config, for_one_file, format, format_changes, options, parse,
    parse_settings, selection,
};
pub use rules::{
    LintSettings, Linted, layout, lint, lint_settings, project_diagnostics, run_given, semantics,
};
pub use salsa::Cancelled;
