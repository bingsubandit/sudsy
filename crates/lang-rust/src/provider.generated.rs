// Generated from lang.yaml by `cargo xtask codegen`.
use core_syntax::grammars;
use provider_api::{ParserProvider, ParserSpec};

core_syntax::include_generated!();

#[rustfmt::skip]
pub fn provider() -> ParserProvider {
    ParserProvider::new(ParserSpec { crate_name: env!("CARGO_PKG_NAME"), grammar: grammars::RUST, extensions: &["rs"], file_names: &[], schema: option_schema(), formatter: &RustFormatter, hooks: &core_rules::DEFAULT_HOOKS, rules: &[], pattern_files: provider_api::pattern_files!(), families: &[] }, parser::parse_file)
}
