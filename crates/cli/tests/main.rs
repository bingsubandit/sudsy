//! The crate's integration tests: one test binary instead of one per file.

#[cfg(not(feature = "pack-mode"))]
mod builtin;
mod config;
mod debug;
mod defaults;
mod enabled;
mod foreign;
mod format;
mod hook;
mod init;
#[cfg(feature = "pack-mode")]
mod languages;
mod layout;
mod lint;
mod lsp;
mod mcp;
mod nesting;
mod new;
mod patterns;
mod presets;
mod report;
mod semantic;
mod skill;
mod style_blocks;
