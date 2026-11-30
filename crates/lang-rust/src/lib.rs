//! Rust (`*.rs`): a hand-written lossless lexer and parser; the formatter is the rows of
//! `format.rules`.
//!
//! concept: none (glue: provider entry)

mod format;
mod lexer;
mod parser;



pub use parser::parse;

pub use format::{RustFormatter, option_schema};
include!("provider.generated.rs");
