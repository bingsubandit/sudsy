// Generated from lang.yaml by `cargo xtask codegen`.
#[allow(dead_code)]
pub const STYLE_EDITION: core_config::OptId = core_config::opt::STYLE_EDITION;
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StyleEdition { One, Two }
#[allow(dead_code)]
pub fn style_edition(o: &core_config::ResolvedOptions) -> StyleEdition {
    match o.text(STYLE_EDITION) {
        "two" => StyleEdition::Two,
        _ => StyleEdition::One,
    }
}

#[rustfmt::skip]
pub fn option_schema() -> core_config::OptionSchema {
    core_config::OptionSchema::lazy(|| {
        core_config::OptionSchema::new(vec![
        core_config::shared::indent_size(4),
        core_config::shared::line_width(100),
        shared::indent_style(),
        core_config::shared::final_newline(true),
        shared::end_of_line(),
        core_config::shared::max_blank_lines(1, "Largest number of blank lines kept between items and statements."),
        core_config::OptionDef::choice(core_config::opt::STYLE_EDITION, &["one", "two"], "one", "The edition of rustfmt's style: `one` (editions 2015 to 2021) orders names in a `use` by snake case, camel case, screaming case; `two` (edition 2024) orders them by code points with digit runs as numbers."),
        ])
        .with_presets(vec![
        ])
    })
}
