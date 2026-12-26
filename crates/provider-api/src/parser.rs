//! A [`LanguageProvider`] for an in-process language, configured by data: the parse function and
//! what `lang.yaml` says. Every language whose provider is generated (tree-sitter, adapters to
//! external parsers, hand-written parsers with no dialects) is one of these.
//!
//! concept: none (glue: provider configured by data)

use crate::provider::{
    Capabilities, FileMatcher, FilePattern, LanguageProvider, ParseResult, ProviderError,
    SourceFile,
};
use crate::snippets::{FnSnippets, LazyRules};
use core_config::OptionSchema;
use core_format::NodeFormatter;
use core_rules::{Family, Rule, RuleHooks};
use core_syntax::grammars::LazyGrammar;
use core_syntax::{Embedded, Grammar, LanguageId, SyntaxNode};
use std::sync::Arc;

/// What `lang.yaml` and the language crate say about a language.
pub struct ParserSpec {
    /// `env!("CARGO_PKG_NAME")` of the language's crate.
    pub crate_name: &'static str,
    pub grammar: LazyGrammar,
    /// File extensions without the dot.
    pub extensions: &'static [&'static str],
    /// Exact file names (`.editorconfig`).
    pub file_names: &'static [&'static str],
    pub schema: OptionSchema,
    pub formatter: &'static dyn NodeFormatter,
    pub hooks: &'static dyn RuleHooks,
    /// The language's own Rust rules.
    pub rules: &'static [&'static dyn Rule],
    /// The text of the built-in pattern files (`pattern_files!()`).
    pub pattern_files: &'static [&'static str],
    /// The families the pattern files may name.
    pub families: &'static [Family],
}

pub struct ParserProvider {
    crate_name: &'static str,
    grammar: LazyGrammar,
    matchers: Vec<FileMatcher>,
    schema: OptionSchema,
    /// The parse function, which also parses the pattern snippets.
    parse: Arc<FnSnippets>,
    formatter: &'static dyn NodeFormatter,
    hooks: &'static dyn RuleHooks,
    rules: LazyRules,
    /// The name and config base of a dialect that has a provider of its own.
    dialect: Option<(&'static str, &'static str)>,
    format_parse: bool,
    /// The hosts of a template whose files are formatted ([`LanguageProvider::format_hosts`]).
    format_hosts: &'static [&'static str],
    /// Node kinds of a template host that stay words in the embedded code when glued to the text
    /// before them (`core_syntax::embed_rows::fill_glued`).
    embed_fill_glued: &'static [&'static str],
    /// The rules run in the `no-lint` regions of each embedded language
    /// ([`LanguageProvider::embedded_rules`]).
    embedded_rules: EmbeddedRules,
    /// The code at key paths of a data file.
    key_embeds: Option<&'static core_rules::embed_keys::KeyEmbeds>,
    string_quotes: &'static [u8],
    symbols: Option<&'static core_semantics::symbols::SymbolLang>,
    foreign_rows: &'static [ForeignRow],
    lint_defaults: &'static [(&'static str, &'static str)],
    /// Built from `foreign_rows` by the first file that needs them.
    foreign: std::sync::OnceLock<Vec<crate::Foreign>>,
}

/// One foreign kind as data: `(kind, reason, patterns)` ([`LanguageProvider::foreign`]).
pub type ForeignRow = (&'static str, &'static str, &'static [&'static str]);

/// The rules of each embedded language run in its `no-lint` regions, with their levels.
pub type EmbeddedRules = &'static [(&'static str, &'static [(&'static str, core_config::Level)])];

impl ParserProvider {
    /// `parse` parses a file; `SourceFile::new("pattern", 1, text)` is a pattern snippet.
    pub fn new(
        spec: ParserSpec,
        parse: impl Fn(&SourceFile) -> ParseResult + Send + Sync + 'static,
    ) -> Self {
        let parse = FnSnippets::of_files(spec.grammar, parse);
        ParserProvider {
            crate_name: spec.crate_name,
            grammar: spec.grammar,
            matchers: spec
                .extensions
                .iter()
                .map(|e| FileMatcher::extension(e))
                .chain(spec.file_names.iter().map(|n| FileMatcher {
                    pattern: FilePattern::FileName((*n).into()),
                    dialect: None,
                    except: &[],
                }))
                .collect(),
            schema: spec.schema,
            rules: LazyRules::new(
                spec.rules,
                spec.grammar.language,
                spec.pattern_files,
                spec.families,
                parse.clone(),
            ),
            parse,
            formatter: spec.formatter,
            // (leaked once per language: the provider lives as long as the process)
            hooks: match spec.formatter.rows() {
                "" => spec.hooks,
                rows => Box::leak(Box::new(core_rules::hooks::WithRows {
                    inner: spec.hooks,
                    rows,
                })),
            },
            dialect: None,
            format_parse: false,
            format_hosts: &[],
            embed_fill_glued: &[],
            embedded_rules: &[],
            key_embeds: None,
            string_quotes: &[],
            symbols: None,
            foreign_rows: &[],
            lint_defaults: &[],
            foreign: std::sync::OnceLock::new(),
        }
    }

    /// The language's own default levels of rules (`(rule, level)`,
    /// [`LanguageProvider::lint_defaults`]).
    pub fn with_lint_defaults(mut self, rows: &'static [(&'static str, &'static str)]) -> Self {
        self.lint_defaults = rows;
        self
    }

    /// The foreign kinds of the language: `(kind, reason, patterns)`
    /// ([`LanguageProvider::foreign`]).
    pub fn with_foreign(mut self, rows: &'static [ForeignRow]) -> Self {
        self.foreign_rows = rows;
        self
    }

    /// The parse of a file for formatting ([`SourceFile::for_format`]) differs from the plain one.
    pub fn with_format_parse(mut self) -> Self {
        self.format_parse = true;
        self
    }

    /// Only the templates of these hosts are formatted ([`LanguageProvider::format_hosts`]).
    pub fn with_format_hosts(mut self, hosts: &'static [&'static str]) -> Self {
        self.format_hosts = hosts;
        self
    }

    /// The node kinds whose parts glued to preceding text stay words in the embedded code.
    pub fn with_embed_fill_glued(mut self, kinds: &'static [&'static str]) -> Self {
        self.embed_fill_glued = kinds;
        self
    }

    /// The rules run in the `no-lint` regions of each embedded language
    /// ([`LanguageProvider::embedded_rules`]).
    pub fn with_embedded_rules(mut self, rules: EmbeddedRules) -> Self {
        self.embedded_rules = rules;
        self
    }

    /// Contexts (text before, text after) a pattern snippet is tried in before the common ones
    /// (`core_patterns::SnippetParser::contexts`).
    pub fn with_snippet_contexts(self, contexts: &'static [(&'static str, &'static str)]) -> Self {
        self.parse.set_contexts(contexts);
        self
    }

    /// The quote bytes of the strings that nest nothing ([`LanguageProvider::string_quotes`]).
    pub fn with_string_quotes(mut self, quotes: &'static [u8]) -> Self {
        self.string_quotes = quotes;
        self
    }

    /// The code of other languages at key paths of the file (a notebook's cells), found by `spec`.
    pub fn with_key_embeds(mut self, spec: &'static core_rules::embed_keys::KeyEmbeds) -> Self {
        self.key_embeds = Some(spec);
        self
    }

    /// The language's `symbols.rows`: what the symbol index reads of its files.
    pub fn with_symbols(mut self, symbols: &'static core_semantics::symbols::SymbolLang) -> Self {
        self.symbols = Some(symbols);
        self
    }

    /// Makes this the provider of a dialect `name` of the language (Vue of HTML, SCSS of CSS):
    /// it takes `base`'s config section first and shares its rules.
    pub fn with_dialect(mut self, name: &'static str, base: &'static str) -> Self {
        self.dialect = Some((name, base));
        self
    }

    /// The matchers of the spec's extensions and file names leave out the files whose name matches
    /// one of `names` (`*.h.cmake`: templates of other languages).
    pub fn without(mut self, names: &'static [&'static str]) -> Self {
        for m in &mut self.matchers {
            m.except = names;
        }
        self
    }

    /// Replaces the file matchers of the spec's extensions and file names (matchers that select
    /// a dialect, or a directory).
    pub fn with_matchers(mut self, matchers: Vec<FileMatcher>) -> Self {
        self.matchers = matchers;
        self
    }
}

impl LanguageProvider for ParserProvider {
    fn snippet_contexts(&self) -> &[(&'static str, &'static str)] {
        self.parse.snippet_contexts()
    }

    fn lint_defaults(&self) -> &'static [(&'static str, &'static str)] {
        self.lint_defaults
    }

    fn foreign(&self) -> &[crate::Foreign] {
        self.foreign.get_or_init(|| {
            (self.foreign_rows.iter())
                .map(|&(kind, reason, patterns)| crate::Foreign::new(kind, reason, patterns))
                .collect()
        })
    }

    fn id(&self) -> LanguageId {
        self.grammar.id
    }

    fn language(&self) -> &str {
        self.dialect.map_or(self.grammar.language, |d| d.0)
    }

    fn crate_name(&self) -> &'static str {
        self.crate_name
    }

    fn grammar(&self) -> &Grammar {
        self.grammar.get()
    }

    fn file_matchers(&self) -> &[FileMatcher] {
        &self.matchers
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities::NONE
    }

    fn parse(&self, file: &SourceFile) -> Result<ParseResult, ProviderError> {
        Ok(self.parse.parse_file(file))
    }

    fn formats_embedded(&self) -> bool {
        self.key_embeds.is_some() || self.grammar.get().embed_rows().iter().any(|r| r.format)
    }

    fn embedded(&self, root: &SyntaxNode, text: &str) -> Vec<Embedded> {
        let grammar = self.grammar.get();
        if let Some(spec) = self.key_embeds {
            return core_rules::embed_keys::find(spec, grammar, self.hooks, root, text).to_vec();
        }
        if grammar.embed_rows().is_empty() {
            return Vec::new();
        }
        let mut found =
            core_syntax::embed_rows::find(grammar, self.dialect.map(|d| d.0), root, text);
        if !self.embed_fill_glued.is_empty() {
            let kinds = self.embed_fill_glued;
            core_syntax::embed_rows::fill_glued(&mut found, grammar, kinds, root, text);
        }
        found
    }

    fn parses_for_format(&self) -> bool {
        self.format_parse
    }

    fn format_hosts(&self) -> &[&'static str] {
        self.format_hosts
    }

    fn string_quotes(&self) -> &'static [u8] {
        self.string_quotes
    }

    fn embedded_rules(&self, language: &str) -> &[(&'static str, core_config::Level)] {
        let found = self.embedded_rules.iter().find(|(l, _)| *l == language);
        found.map_or(&[], |(_, rules)| rules)
    }

    fn formatter(&self) -> &dyn NodeFormatter {
        self.formatter
    }

    fn option_schema(&self) -> &OptionSchema {
        &self.schema
    }

    fn config_base(&self) -> Option<&str> {
        self.dialect.map(|d| d.1)
    }

    fn base_rules(&self) -> &'static [&'static dyn Rule] {
        if self.dialect.is_some() {
            self.rules.all()
        } else {
            &[]
        }
    }

    fn rules(&self) -> &'static [&'static dyn Rule] {
        self.rules.all()
    }

    fn rust_rules(&self) -> &'static [&'static dyn Rule] {
        self.rules.rust()
    }

    fn rule_hooks(&self) -> &dyn RuleHooks {
        self.hooks
    }

    fn symbols(&self) -> Option<&'static core_semantics::symbols::SymbolLang> {
        self.symbols
    }
}
