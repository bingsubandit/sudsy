// Generated from lang.yaml by `cargo xtask codegen`.
use core_syntax::grammars;
use core_treesitter::{Mapping, Spec, provider_of};
use provider_api::ParserProvider;

core_syntax::include_generated!();

#[rustfmt::skip]
pub fn provider() -> ParserProvider {
    provider_of(Spec { crate_name: env!("CARGO_PKG_NAME"), language: || core_packs::language!("xml", tree_sitter_xml::LANGUAGE_XML), grammar: grammars::XML, mapping: &MAPPING, extensions: &["xml", "csproj", "vbproj", "fsproj", "props", "targets", "slnx", "config", "resx", "nuspec", "xaml", "axaml", "manifest", "ruleset", "proj", "projitems", "shproj", "vcxproj", "wixproj", "wxs", "runsettings", "vsixmanifest", "pubxml", "xsd", "xslt", "xsl", "svg", "plist", "uxml"], file_names: &[], schema: option_schema(), formatter: &XmlFormatter, hooks: &core_rules::DEFAULT_HOOKS, rules: rules::RULES, pattern_files: provider_api::pattern_files!(), families: &[], validate: Some(validate::validate) }).without(&[".mvn/maven.config", ".mvn/jvm.config"])
}

pub const MAPPING: Mapping = Mapping {
    whitespace: "Whitespace",
    newline: "Newline",
    eof: "Eof",
    unknown: "Unknown",
    wrap: &[
        ("CData", "Chunk"),
        ("CharData", "Chunk"),
        ("Doctype", "Chunk"),
        ("PI", "Chunk"),
        ("Reference", "Chunk"),
        ("XmlDecl", "Chunk"),
    ],
    checked: &["AttValue", "CharData", "Reference", "CData", "PI", "XmlDecl"],
    kinds: &[
        ("CDSect", "CData"),
        ("doctypedecl", "Doctype"),
        ("EmptyElemTag", "EmptyTag"),
        ("StyleSheetPI", "PI"),
        ("XmlModelPI", "PI"),
        ("EntityRef", "Reference"),
        ("CharRef", "Reference"),
        ("XMLDecl", "XmlDecl"),
        ("document", "Document"),
        ("element", "Element"),
        ("STag", "STag"),
        ("ETag", "ETag"),
        ("Attribute", "Attribute"),
        ("Comment", "Comment"),
        ("Name", "Name"),
        ("AttValue", "AttValue"),
        ("CharData", "CharData"),
        ("PI", "PI"),
        ("<", "Lt"),
        ("</", "LtSlash"),
        (">", "Gt"),
        ("/>", "SlashGt"),
        ("=", "Equals"),
    ],
};
