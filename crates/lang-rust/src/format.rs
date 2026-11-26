//! The formatter of Rust: the rows of `format.rules`.
//!
//! concept: none (glue: the formatter's rows and facts)

use core_format::rules::LazyRules;
use core_syntax::grammars;

pub static ROWS: LazyRules =
    LazyRules::new(|| grammars::RUST.get(), include_str!("../format.rules"));
