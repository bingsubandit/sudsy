// Generated from lang.yaml by `cargo xtask codegen`.
use core_syntax::grammars;
use provider_api::{ParserProvider, ParserSpec};

core_syntax::include_generated!();

#[rustfmt::skip]
pub fn provider() -> ParserProvider {
    ParserProvider::new(ParserSpec { crate_name: env!("CARGO_PKG_NAME"), grammar: grammars::PYTHON, extensions: &["py", "pyi", "pyw"], file_names: &[], schema: option_schema(), formatter: &PythonFormatter, hooks: &hooks::PythonHooks, rules: rules::RULES, pattern_files: provider_api::pattern_files!(), families: rules::FAMILIES }, adapter::parse_file).with_foreign(&[("Python 2", "Python 2 is not supported", &["(?m)^[ \\t]*print[ \\t]+[^\\s(=]", "(?m)^[ \\t]*except[ \\t]+[\\w.]+[ \\t]*,[ \\t]*\\w+[ \\t]*:", "(?m)^[ \\t]*raise[ \\t]+\\w+[ \\t]*,", "[=(, \\t]0[0-7]{2,}\\b"])]).with_lint_defaults(&[("no-broad-catch", "off")]).with_string_quotes("\"'".as_bytes())
}
