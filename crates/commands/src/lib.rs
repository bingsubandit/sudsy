//! The commands that work on the project's files, shared by the CLI (`sudsy lint`, `check`, `fix`,
//! `rules`, the hooks) and the MCP server: a [`session::Session`] per run, the lint, check and fix
//! runs, the report formats, `--new`, and pattern search. Output goes to the session's
//! [`session::Sink`]: the terminal, or a buffer the MCP server answers with.

pub mod atomic;
pub mod check;
pub mod fix;
mod human;
pub mod lint;
#[cfg(feature = "pack-mode")]
pub mod missing;
pub mod new;
pub mod report;
pub mod rules;
pub mod search;
pub mod session;
