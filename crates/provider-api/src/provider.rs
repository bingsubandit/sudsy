//! concept: none (infrastructure: provider interface)

use core_config::OptionSchema;
use core_format::NodeFormatter;
use core_rules::{DEFAULT_HOOKS, Rule, RuleHooks};
use core_semantics::{BehaviorSummaries, CompilerDiagnostic, FileSemantics, Layers};
pub use core_syntax::parse::ParseError;
use core_syntax::{Embedded, Grammar, LanguageId, SyntaxKind, SyntaxNode};
use std::path::{Path, PathBuf};

/// What a language provider can do. So far: parsing, formatting, format options and rules. Later
/// milestones add `semantic`, `flow` and `summaries` together with the types they need.
pub trait LanguageProvider: Send + Sync {
    fn id(&self) -> LanguageId;

    /// The language's name (`csharp`), known without loading the grammar.
    fn language(&self) -> &str;

    /// The crate that implements the language (`env!("CARGO_PKG_NAME")` there): `cargo xtask
    /// affected` maps a changed crate to the languages it benchmarks. Empty: unknown, always benched.
    fn crate_name(&self) -> &'static str {
        ""
    }

    /// Kinds, fields and category tags; parsed on the first call, so ask only when needed.
    fn grammar(&self) -> &Grammar;

    /// Extensions, known file names and dialects.
    fn file_matchers(&self) -> &[FileMatcher];

    /// Capability layers the provider answers (empty for syntax-only providers).
    fn capabilities(&self) -> Capabilities;

    /// Shared tree plus parse errors. Unlike a plain value this can fail: an out-of-process
    /// provider may be unavailable.
    fn parse(&self, file: &SourceFile) -> Result<ParseResult, ProviderError>;

    /// The host formats whose templates the formatter changes: a file `a.<host>.<ext>` (a template
    /// of a text format, `script.py.mako`) is formatted only when `<host>` is listed, its text stays
    /// as written otherwise, because its blanks may carry meaning. A file with no host in its name
    /// is always formatted; empty (the default): every file is.
    fn format_hosts(&self) -> &[&'static str] {
        &[]
    }

    /// The quote bytes of the strings of the format that hold no structure, whose brackets the
    /// nesting guard does not count when its plain count is over the limit (JSON: `"`); empty:
    /// every bracket counts.
    fn string_quotes(&self) -> &'static [u8] {
        &[]
    }

    /// The rules of the embedded language `language` that run in its `no-lint` regions of this
    /// host, each at its level (the user's config of that language sets another); empty: none.
    fn embedded_rules(&self, language: &str) -> &[(&'static str, core_config::Level)] {
        let _ = language;
        &[]
    }

    /// Does the tree of a file with [`SourceFile::for_format`] differ from the plain one?
    fn parses_for_format(&self) -> bool {
        false
    }

    /// Per-node formatting code and hooks; tags cover the rest.
    fn formatter(&self) -> &dyn NodeFormatter;

    /// The format options this provider understands.
    fn option_schema(&self) -> &OptionSchema;

    /// The language's own rules; the rules every language shares are `core_rules::shared::RULES`.
    /// A provider that reads its built-in pattern files on the first call lets a run that never
    /// lints the language skip them.
    fn rules(&self) -> &'static [&'static dyn Rule] {
        &[]
    }

    /// Contexts a pattern snippet is tried in before the common ones (`core_patterns::SnippetParser`).
    fn snippet_contexts(&self) -> &[(&'static str, &'static str)] {
        &[]
    }

    /// The default level of rules in this language where it differs from the rule's own
    /// (`lint_defaults` of `lang.yaml`): `(rule, "off" | "warn" | "error")`. A config that names the
    /// rule wins.
    fn lint_defaults(&self) -> &'static [(&'static str, &'static str)] {
        &[]
    }

    /// The kinds of foreign file (another dialect, a template) of the language, left untouched
    /// when they match and do not parse.
    fn foreign(&self) -> &[crate::Foreign] {
        &[]
    }

    /// [`rules`](Self::rules) without the built-in pattern files, which cannot lay out: what
    /// `format` consults, so that formatting reads no rule file.
    fn rust_rules(&self) -> &'static [&'static dyn Rule] {
        self.rules()
    }

    /// What the shared rules ask this language about its keys and scalars (see
    /// [`core_rules::RuleHooks`]); the defaults suit a language with nothing special.
    fn rule_hooks(&self) -> &dyn RuleHooks {
        &DEFAULT_HOOKS
    }

    /// The rows the symbol index reads this language's declarations by; `None`: the language has
    /// no symbols.
    fn symbols(&self) -> Option<&'static core_semantics::symbols::SymbolLang> {
        None
    }

    /// The code of other languages in the file (a Dockerfile's `RUN`, a Markdown fence).
    fn embedded(&self, _root: &SyntaxNode, _text: &str) -> Vec<Embedded> {
        Vec::new()
    }

    /// The language whose config section also applies to this one's files (a dialect with a
    /// provider of its own): its options, rule levels and `semantics:` come first, this
    /// language's section on top.
    fn config_base(&self) -> Option<&str> {
        None
    }

    /// The rules of the [`config_base`](Self::config_base) language that [`rules`](Self::rules)
    /// includes: their fixtures are the base's.
    fn base_rules(&self) -> &'static [&'static dyn Rule] {
        &[]
    }

    /// Whether any of the regions of [`embedded`](Self::embedded) has `format` set; when not,
    /// `format` does not look for them.
    fn formats_embedded(&self) -> bool {
        true
    }

    /// Whether another language's file may embed this one: not a language with a worker process,
    /// which would start for a snippet.
    fn embeddable(&self) -> bool {
        true
    }

    /// The node kinds that are bodies (methods, lambdas, local functions): body-scope rules are
    /// called once for each.
    fn body_kinds(&self) -> &'static [SyntaxKind] {
        &[]
    }

    /// What the language's own compiler reports for the file under the given diagnostic ids. Rules
    /// do not use it; the gate that compares the flow analyses with the compiler does.
    fn compiler_diagnostics(
        &self,
        _file: &SourceFile,
        _ids: &[&str],
    ) -> Result<Vec<CompilerDiagnostic>, ProviderError> {
        Ok(Vec::new())
    }

    /// The provider's built-in behavior summaries (its standard library); the user's `semantics:`
    /// config is added to them.
    fn summaries(&self) -> BehaviorSummaries {
        BehaviorSummaries::default()
    }

    /// Starts the provider's background processes ahead of the first request (long-running
    /// servers only; a one-shot CLI run starts them on demand). Providers without any ignore it.
    fn prestart(&self) {}

    /// Tells a provider with a semantic model which files make up the project (directories,
    /// project or solution files). Providers without one ignore it.
    fn open_workspace(&self, _paths: &[PathBuf]) {}

    /// The answers of the semantic model for the file's current text, for the layers asked
    /// (`None` for providers without one, or without the layer). `project` adds the references
    /// that project-scope rules need.
    fn semantics(
        &self,
        _file: &SourceFile,
        _layers: Layers,
    ) -> Result<Option<FileSemantics>, ProviderError> {
        Ok(None)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FilePattern {
    /// Extension without the dot, e.g. `cs`.
    Extension(String),
    /// Exact file name, e.g. `tsconfig.json`; one `*` stands for any text: a trailing one makes it a prefix (`Dockerfile.*`), a leading one a suffix (`*.component.html`), one inside both (`tsconfig*.json`); with a `/` it is a path suffix (`.git/info/exclude`); `dir/**/*.ext` is a file with that extension anywhere below a directory named `dir` (`templates/**/*.yaml`).
    FileName(String),
    /// Any of these file names (patterns as of `FileName`, none with a `/`), found with one look
    /// at the path.
    FileNames(&'static [&'static str]),
    /// Files with this extension directly inside a directory of this name, e.g. `.vscode/*.json`.
    InDirectory { dir: String, extension: String },
}

impl FilePattern {
    /// The extension a pattern selects, if it is one.
    pub fn extension(&self) -> Option<&str> {
        match self {
            FilePattern::Extension(e) => Some(e),
            _ => None,
        }
    }

    pub fn matches(&self, path: &Path) -> bool {
        let has_extension = |e: &str| path.extension().is_some_and(|x| x.eq_ignore_ascii_case(e));
        match self {
            FilePattern::Extension(e) => has_extension(e),
            FilePattern::FileName(n) => name_matches(n, path),
            FilePattern::FileNames(names) => path
                .file_name()
                .and_then(|x| x.to_str())
                .is_some_and(|x| names.iter().any(|n| str_name_matches(n, x))),
            FilePattern::InDirectory { dir, extension } => {
                has_extension(extension)
                    && path
                        .parent()
                        .and_then(Path::file_name)
                        .is_some_and(|d| d == dir.as_str())
            }
        }
    }
}

/// A file name pattern (`Name`, `prefix*`, `*suffix`, or a path tail with `/`) against a path.
fn name_matches(n: &str, path: &Path) -> bool {
    if n.contains('/') {
        if let Some((dir, extension)) = n.split_once("/**/*.") {
            return path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case(extension))
                && path
                    .ancestors()
                    .skip(1)
                    .any(|a| a.file_name().is_some_and(|d| d == dir));
        }
        return path.ends_with(n);
    }
    file_name_matches(n, path.file_name())
}

/// [`name_matches`] of a name without `/`, against the file name of a path.
fn file_name_matches(n: &str, name: Option<&std::ffi::OsStr>) -> bool {
    name.and_then(|x| x.to_str())
        .is_some_and(|x| str_name_matches(n, x))
}

/// A file name pattern without `/` (one `*` at most) against a file name.
fn str_name_matches(n: &str, name: &str) -> bool {
    // (most names differ at the first byte: no scan for the `*`)
    if n.as_bytes().first() != name.as_bytes().first() && !n.starts_with('*') {
        return false;
    }
    match n.split_once('*') {
        Some((prefix, suffix)) => {
            name.len() >= prefix.len() + suffix.len()
                && name.starts_with(prefix)
                && name.ends_with(suffix)
        }
        None => name == n,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileMatcher {
    pub pattern: FilePattern,
    /// Dialect selected by this matcher (e.g. `jsonc`), if the language has several.
    pub dialect: Option<String>,
    /// File names (patterns as of `FileName`, such as `*.h.cmake`: a template of another
    /// language) that this matcher leaves out.
    pub except: &'static [&'static str],
}

impl FileMatcher {
    pub fn extension(ext: &str) -> Self {
        FileMatcher {
            pattern: FilePattern::Extension(ext.into()),
            dialect: None,
            except: &[],
        }
    }

    pub fn matches(&self, path: &Path) -> bool {
        self.pattern.matches(path) && !self.except.iter().any(|n| name_matches(n, path))
    }

    /// When several matchers match a file, the most specific one wins.
    pub fn specificity(&self) -> u8 {
        fn of(pattern: &FilePattern) -> u8 {
            match pattern {
                FilePattern::Extension(_) => 1,
                FilePattern::InDirectory { .. } => 2,
                FilePattern::FileName(_) | FilePattern::FileNames(_) => 3,
            }
        }
        of(&self.pattern)
    }
}

/// The capability layers a provider answers.
pub type Capabilities = Layers;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceFile {
    pub id: String,
    pub version: u64,
    /// Text without a leading byte-order mark.
    pub text: String,
    pub had_bom: bool,
    /// Provider-specific, e.g. a C# language version.
    pub language_version: Option<String>,
    /// Conditional compilation symbols (C#); empty for none.
    pub preprocessor_symbols: Vec<String>,
    /// The tree is for formatting: a language may add what only the layout reads (the code a
    /// directive carries). Lint and every other reader parse without it.
    pub for_format: bool,
}

#[derive(Debug, thiserror::Error)]
#[error(
    "{id} is not valid text: not UTF-8, or full of NUL bytes (binary, or UTF-16 without a mark)"
)]
pub struct SourceError {
    pub id: String,
}

impl SourceFile {
    pub fn new(id: impl Into<String>, version: u64, text: impl Into<String>) -> Self {
        SourceFile {
            id: id.into(),
            version,
            text: text.into(),
            had_bom: false,
            language_version: None,
            preprocessor_symbols: Vec::new(),
            for_format: false,
        }
    }

    /// Decodes UTF-8 (or UTF-16 with a mark, or Windows-1252: `encoding`) and strips a leading BOM (remembered in
    /// `had_bom` so writers can restore it).
    pub fn from_bytes(
        id: impl Into<String>,
        version: u64,
        bytes: Vec<u8>,
    ) -> Result<Self, SourceError> {
        let id = id.into();
        let mut text = match String::from_utf8(bytes) {
            // (many NUL bytes mean a binary or a wide encoding without a mark: that has one in
            // two bytes; one in a string of valid source is kept)
            Ok(text) if looks_wide(&text) => return Err(SourceError { id }),
            Ok(text) => text,
            Err(e) => crate::encoding::decode(e.as_bytes())
                .ok_or_else(|| SourceError { id: id.clone() })?,
        };
        let had_bom = text.starts_with('\u{feff}');
        if had_bom {
            text.remove(0);
        }
        Ok(SourceFile {
            id,
            version,
            text,
            had_bom,
            language_version: None,
            preprocessor_symbols: Vec::new(),
            for_format: false,
        })
    }
}

/// Whether more than one byte in sixteen of `text` is NUL.
fn looks_wide(text: &str) -> bool {
    text.bytes().filter(|&b| b == 0).count() * 16 > text.len()
}

#[derive(Clone, Debug)]
pub struct ParseResult {
    pub tree: SyntaxNode,
    pub errors: Vec<ParseError>,
}

/// What the user is told when the .NET runtime is missing (editor popup text; the CLI appends
/// where to get it).
pub const RUNTIME_MISSING: &str =
    "Sudsy needs the .NET 10 runtime to format and lint C#. JSON and YAML keep working.";
/// Where to download the runtime.
pub const RUNTIME_URL: &str = "https://dotnet.microsoft.com/download/dotnet/10.0";

#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    /// The worker cannot be used any more in this process (not installed, crashed twice in a row, refused).
    #[error("{0}")]
    Unavailable(String),
    /// The runtime the worker needs is not installed; the string says what was found missing.
    #[error("the worker's runtime is missing: {0}")]
    RuntimeMissing(String),
    #[error("worker error {code}: {message}")]
    Worker { code: String, message: String },
    /// The file is refused before or while parsing: nested too deeply, or the parser panicked.
    #[error("{0}")]
    Unparsable(String),
    #[error("invalid tree from worker: {0}")]
    InvalidTree(#[from] core_syntax::wire::WireError),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bom_is_stripped_and_remembered() {
        let f = SourceFile::from_bytes("a", 1, b"\xef\xbb\xbfclass A {}".to_vec()).unwrap();
        assert!(f.had_bom);
        assert_eq!(f.text, "class A {}");
        assert!(SourceFile::from_bytes("a", 1, vec![0xff, 0xfe, 0, 0xd8]).is_err());
        assert_eq!(
            SourceFile::from_bytes("a", 1, vec![b'a', 0xe9])
                .unwrap()
                .text,
            "a\u{e9}"
        );
    }

    #[test]
    fn directory_matcher() {
        let m = FileMatcher {
            pattern: FilePattern::InDirectory {
                dir: ".vscode".into(),
                extension: "json".into(),
            },
            dialect: None,
            except: &[],
        };
        assert!(m.matches(Path::new("repo/.vscode/settings.json")));
        assert!(!m.matches(Path::new("repo/settings.json")));
        assert!(!m.matches(Path::new("repo/.vscode/a/settings.json")));
    }

    #[test]
    fn below_directory_matcher() {
        let m = FileMatcher {
            pattern: FilePattern::FileName("templates/**/*.yaml".into()),
            dialect: None,
            except: &[],
        };
        assert!(m.matches(Path::new("chart/templates/a.yaml")));
        assert!(m.matches(Path::new("chart/templates/tests/a.YAML")));
        assert!(!m.matches(Path::new("chart/templates/a.yml")));
        assert!(!m.matches(Path::new("chart/values.yaml")));
        assert!(!m.matches(Path::new("templates.yaml")));
    }

    #[test]
    fn matchers() {
        let m = FileMatcher::extension("cs");
        assert!(m.matches(Path::new("src/A.CS")));
        assert!(!m.matches(Path::new("src/A.csx")));
    }

    #[test]
    fn a_star_inside_a_name_stands_for_any_text() {
        let m = FileMatcher {
            pattern: FilePattern::FileName("tsconfig*.json".into()),
            dialect: None,
            except: &[],
        };
        assert!(m.matches(Path::new("a/tsconfig.json")));
        assert!(m.matches(Path::new("tsconfig.build.json")));
        assert!(!m.matches(Path::new("tsconfig.jsonc")));
        assert!(!m.matches(Path::new("tsconfig")));
        let any = FilePattern::FileNames(&["a.b", "x*.json"]);
        assert!(any.matches(Path::new("q/a.b")) && any.matches(Path::new("xy.json")));
        assert!(!any.matches(Path::new("e")) && !any.matches(Path::new("b")));
    }

    #[test]
    fn excepted_names_are_not_claimed() {
        let m = FileMatcher {
            pattern: FilePattern::Extension("cmake".into()),
            dialect: None,
            except: &["*.h.cmake", "Skip.cmake"],
        };
        assert!(m.matches(Path::new("a/FindX.cmake")));
        assert!(m.matches(Path::new("a/arm.toolchain.cmake")));
        assert!(!m.matches(Path::new("a/config.h.cmake")));
        assert!(!m.matches(Path::new("Skip.cmake")));
        assert_eq!(
            m.specificity(),
            FileMatcher::extension("cmake").specificity()
        );
        assert_eq!(m.pattern.extension(), Some("cmake"));
    }
}
