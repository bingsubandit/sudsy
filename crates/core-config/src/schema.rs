//! Option schemas: every provider declares its format options once (name, type, default,
//! allowed values, description). Validation, resolution, docs and tests derive from it.
//!
//! concept: none (infrastructure: option schemas)

use crate::error::unknown_name;
use crate::model::OptionValue;
use crate::opt::{self, IntoOpt, OptId};
use crate::presets::Preset;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OptionKind {
    Bool,
    Int {
        min: i64,
        max: i64,
    },
    Enum(&'static [&'static str]),
    /// A list of C# identifiers-like words (preprocessor symbols).
    Words,
    /// A list of lists of words (sets of preprocessor symbols).
    WordSets,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OptionDef {
    pub name: &'static str,
    pub id: OptId,
    pub kind: OptionKind,
    pub default: OptionValue,
    pub description: &'static str,
}

impl OptionDef {
    pub fn boolean(name: impl IntoOpt, default: bool, description: &'static str) -> Self {
        let id = name.id();
        OptionDef {
            name: id.name(),
            id,
            kind: OptionKind::Bool,
            default: OptionValue::Bool(default),
            description,
        }
    }

    pub fn int(
        name: impl IntoOpt,
        default: i64,
        range: (i64, i64),
        description: &'static str,
    ) -> Self {
        let id = name.id();
        OptionDef {
            name: id.name(),
            id,
            kind: OptionKind::Int {
                min: range.0,
                max: range.1,
            },
            default: OptionValue::Int(default),
            description,
        }
    }

    /// A list of words (letters, digits, `_`).
    pub fn words(name: impl IntoOpt, default: &[&str], description: &'static str) -> Self {
        let id = name.id();
        OptionDef {
            name: id.name(),
            id,
            kind: OptionKind::Words,
            default: OptionValue::List(
                default
                    .iter()
                    .map(|w| OptionValue::String((*w).into()))
                    .collect(),
            ),
            description,
        }
    }

    /// A list of lists of words, empty by default.
    pub fn word_sets(name: impl IntoOpt, description: &'static str) -> Self {
        let id = name.id();
        OptionDef {
            name: id.name(),
            id,
            kind: OptionKind::WordSets,
            default: OptionValue::List(Vec::new()),
            description,
        }
    }

    pub fn choice(
        name: impl IntoOpt,
        values: &'static [&'static str],
        default: &'static str,
        description: &'static str,
    ) -> Self {
        debug_assert!(values.contains(&default));
        let id = name.id();
        OptionDef {
            name: id.name(),
            id,
            kind: OptionKind::Enum(values),
            default: OptionValue::String(default.into()),
            description,
        }
    }

    /// Every value worth testing: both booleans, all enum values, and the bounds and default of
    /// an integer range.
    pub fn sample_values(&self) -> Vec<OptionValue> {
        match &self.kind {
            OptionKind::Bool => vec![OptionValue::Bool(false), OptionValue::Bool(true)],
            OptionKind::Enum(values) => values
                .iter()
                .map(|v| OptionValue::String((*v).into()))
                .collect(),
            OptionKind::WordSets => vec![
                OptionValue::List(Vec::new()),
                OptionValue::List(vec![OptionValue::List(vec![OptionValue::String(
                    "DEBUG".into(),
                )])]),
            ],
            OptionKind::Words => vec![
                OptionValue::List(Vec::new()),
                OptionValue::List(vec![OptionValue::String("DEBUG".into())]),
            ],
            OptionKind::Int { min, max } => {
                let default = match self.default {
                    OptionValue::Int(d) => d,
                    _ => *min,
                };
                let mut v = vec![*min, default, (*max).min(default.saturating_mul(4))];
                v.sort_unstable();
                v.dedup();
                v.into_iter().map(OptionValue::Int).collect()
            }
        }
    }

    pub(crate) fn check(&self, value: &OptionValue) -> Result<(), String> {
        match (&self.kind, value) {
            (OptionKind::Bool, OptionValue::Bool(_)) => Ok(()),
            (OptionKind::Int { min, max }, OptionValue::Int(n)) if (min..=max).contains(&n) => {
                Ok(())
            }
            (OptionKind::Int { min, max }, OptionValue::Int(_)) => {
                Err(format!("must be between {min} and {max}"))
            }
            (OptionKind::Int { .. }, _) => Err("must be an integer".into()),
            (OptionKind::Bool, _) => Err("must be true or false".into()),
            (OptionKind::Enum(values), OptionValue::String(s)) if values.contains(&s.as_str()) => {
                Ok(())
            }
            (OptionKind::Words, OptionValue::List(items)) if items.iter().all(is_word) => Ok(()),
            (OptionKind::WordSets, OptionValue::List(sets))
                if sets.iter().all(
                    |s| matches!(s, OptionValue::List(items) if items.iter().all(is_word)),
                ) =>
            {
                Ok(())
            }
            (OptionKind::WordSets, _) => {
                Err("must be a list of lists of words made of letters, digits and `_`".into())
            }
            (OptionKind::Words, _) => {
                Err("must be a list of words made of letters, digits and `_`".into())
            }
            (OptionKind::Enum(values), _) => Err(format!("must be one of: {}", values.join(", "))),
        }
    }
}

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
#[error("format option `{option}`: {message}")]
pub struct OptionError {
    pub option: String,
    pub message: String,
}

/// The options of one provider.
#[derive(Clone, Debug, Default)]
pub struct OptionSchema {
    defs: Vec<OptionDef>,
    presets: Vec<Preset>,
    /// A schema built on first use: startup builds every provider, a file reads one schema.
    later: Option<Later>,
}

#[derive(Clone, Debug)]
struct Later {
    build: fn() -> OptionSchema,
    /// Options after the built ones (`extended` on a lazy schema).
    extra: Vec<OptionDef>,
    cell: std::sync::OnceLock<Box<OptionSchema>>,
}

impl PartialEq for OptionSchema {
    fn eq(&self, other: &Self) -> bool {
        self.defs() == other.defs() && self.presets() == other.presets()
    }
}

impl OptionSchema {
    pub fn new(defs: Vec<OptionDef>) -> Self {
        OptionSchema {
            defs,
            presets: Vec::new(),
            later: None,
        }
    }

    /// A schema that `build` makes when its options are first read.
    pub fn lazy(build: fn() -> OptionSchema) -> Self {
        OptionSchema {
            defs: Vec::new(),
            presets: Vec::new(),
            later: Some(Later {
                build,
                extra: Vec::new(),
                cell: std::sync::OnceLock::new(),
            }),
        }
    }

    /// The presets (`extends: preset:...`) of this provider.
    pub fn with_presets(mut self, presets: Vec<Preset>) -> Self {
        // Extra presets need the built options: a lazy schema is built here.
        if let Some(l) = self.later.take() {
            self.defs = l.get().defs().to_vec();
        }
        self.presets = presets;
        self
    }

    /// This schema with `defs` after its own options, keeping its presets: a dialect takes the
    /// options and the presets of its base language, so that the base's presets apply to its files.
    pub fn extended(&self, defs: Vec<OptionDef>) -> Self {
        // A lazy schema stays lazy: startup builds every provider and a dialect's base is not read.
        if let Some(l) = &self.later {
            return OptionSchema {
                defs: Vec::new(),
                presets: Vec::new(),
                later: Some(Later {
                    build: l.build,
                    extra: [l.extra.as_slice(), &defs].concat(),
                    cell: std::sync::OnceLock::new(),
                }),
            };
        }
        let mut out = OptionSchema::new([self.defs(), &defs].concat());
        out.presets = self.presets().to_vec();
        out
    }

    /// The presets of this provider after the ones the schema already has.
    pub fn add_presets(mut self, presets: Vec<Preset>) -> Self {
        // A lazy schema is built here, with its presets.
        if let Some(l) = self.later.take() {
            self.defs = l.get().defs().to_vec();
            self.presets = l.get().presets().to_vec();
        }
        self.presets.extend(presets);
        self
    }

    pub fn presets(&self) -> &[Preset] {
        match &self.later {
            Some(l) => l.get().presets(),
            None => &self.presets,
        }
    }

    pub fn defs(&self) -> &[OptionDef] {
        match &self.later {
            Some(l) => l.get().defs(),
            None => &self.defs,
        }
    }

    pub fn get(&self, name: &str) -> Option<&OptionDef> {
        self.defs().iter().find(|d| d.name == name)
    }

    pub fn defaults(&self) -> ResolvedOptions {
        let mut options = ResolvedOptions(vec![None; opt::NAMES.len()]);
        for d in self.defs() {
            options.set(d.id, d.default.clone());
        }
        options
    }

    /// Checks `value` against the declaration of `name` and stores it.
    pub fn apply(
        &self,
        into: &mut ResolvedOptions,
        name: &str,
        value: &OptionValue,
    ) -> Result<(), OptionError> {
        let def = self.get(name).ok_or_else(|| OptionError {
            option: name.into(),
            message: unknown_name("option", name, self.defs().iter().map(|d| d.name)).replacen(
                &format!("unknown option `{name}`"),
                "unknown",
                1,
            ),
        })?;
        def.check(value).map_err(|message| OptionError {
            option: name.into(),
            message,
        })?;
        into.set(def.id, value.clone());
        Ok(())
    }
}

/// Validated option values for one file, a vector indexed by [`OptId`]: every option of the
/// schema has a value, any other slot is empty. Reading is an array access; list values are
/// borrowed, never copied.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResolvedOptions(Vec<Option<OptionValue>>);

impl ResolvedOptions {
    pub fn set(&mut self, id: OptId, value: OptionValue) {
        if self.0.len() <= id.index() {
            self.0.resize(opt::NAMES.len(), None);
        }
        self.0[id.index()] = Some(value);
    }

    pub fn get(&self, id: OptId) -> Option<&OptionValue> {
        self.0.get(id.index()).and_then(Option::as_ref)
    }

    pub fn bool(&self, id: OptId) -> bool {
        match self.get(id) {
            Some(OptionValue::Bool(b)) => *b,
            other => panic!("option `{}` is not a boolean: {other:?}", id.name()),
        }
    }

    pub fn int(&self, id: OptId) -> i64 {
        match self.get(id) {
            Some(OptionValue::Int(n)) => *n,
            other => panic!("option `{}` is not an integer: {other:?}", id.name()),
        }
    }

    /// The value of `shared::max_blank_lines`.
    pub fn max_blank_lines(&self) -> usize {
        self.int(shared::MAX_BLANK_LINES) as usize
    }

    /// The items of a list option; empty when the option is absent.
    pub fn list(&self, id: OptId) -> &[OptionValue] {
        match self.get(id) {
            Some(OptionValue::List(items)) => items,
            _ => &[],
        }
    }

    /// The strings of a list option; empty when the option is absent.
    pub fn strings(&self, id: OptId) -> impl Iterator<Item = &str> {
        self.list(id).iter().filter_map(|i| match i {
            OptionValue::String(s) => Some(s.as_str()),
            _ => None,
        })
    }

    /// The lists of strings of a list-of-lists option; empty when the option is absent.
    pub fn string_lists(&self, id: OptId) -> impl Iterator<Item = impl Iterator<Item = &str>> {
        self.list(id).iter().map(|set| {
            let items: &[OptionValue] = match set {
                OptionValue::List(items) => items,
                _ => &[],
            };
            items.iter().filter_map(|i| match i {
                OptionValue::String(s) => Some(s.as_str()),
                _ => None,
            })
        })
    }

    /// Is `item` one of the strings of a list option?
    pub fn list_has(&self, id: OptId, item: &str) -> bool {
        self.strings(id).any(|s| s == item)
    }

    /// Is `(first, second)` a consecutive pair of the strings of a list option?
    pub fn list_has_pair(&self, id: OptId, first: &str, second: &str) -> bool {
        self.list(id).chunks(2).any(|p| {
            matches!(&p[0], OptionValue::String(a) if a == first)
                && matches!(p.get(1), Some(OptionValue::String(b)) if b == second)
        })
    }

    pub fn str(&self, id: OptId) -> &str {
        match self.get(id) {
            Some(OptionValue::String(s)) => s,
            other => panic!("option `{}` is not a string: {other:?}", id.name()),
        }
    }

    /// The string of an option; empty when the option is absent or not a string.
    pub fn text(&self, id: OptId) -> &str {
        match self.get(id) {
            Some(OptionValue::String(s)) => s,
            _ => "",
        }
    }

    /// Does the string option have this value?
    pub fn is(&self, id: OptId, value: &str) -> bool {
        self.text(id) == value
    }

    /// An integer option as a count; `fallback` when it is absent or negative.
    pub fn uint(&self, id: OptId, fallback: usize) -> usize {
        match self.get(id) {
            Some(OptionValue::Int(n)) => usize::try_from(*n).unwrap_or(fallback),
            _ => fallback,
        }
    }

    /// A boolean option; `fallback` when it is absent.
    pub fn flag(&self, id: OptId, fallback: bool) -> bool {
        match self.get(id) {
            Some(OptionValue::Bool(b)) => *b,
            _ => fallback,
        }
    }

    /// Does the list option hold this string?
    pub fn has(&self, id: OptId, item: &str) -> bool {
        self.list_has(id, item)
    }

    /// Does the opening brace of this element start a line? `brace_newline` says where braces go
    /// in general (`all` or `none`), the `brace_same_line` list names the elements that keep
    /// theirs on the line anyway.
    pub fn brace_on_new_line(&self, element: &str) -> bool {
        self.is(shared::BRACE_NEWLINE, "all") && !self.has(shared::BRACE_SAME_LINE, element)
    }

    /// The options that have a value, with their names.
    pub fn iter(&self) -> impl Iterator<Item = (&'static str, &OptionValue)> {
        self.0
            .iter()
            .enumerate()
            .filter_map(|(i, v)| v.as_ref().map(|v| (opt::NAMES[i], v)))
    }
}

/// Definitions of the options every language shares (the top-level `format:` section). A provider
/// includes the ones it supports, with its own default.
pub mod shared {
    use super::{OptId, OptionDef, opt};

    pub const LINE_WIDTH: OptId = opt::LINE_WIDTH;
    pub const INDENT_SIZE: OptId = opt::INDENT_SIZE;
    pub const INDENT_STYLE: OptId = opt::INDENT_STYLE;
    pub const FINAL_NEWLINE: OptId = opt::FINAL_NEWLINE;
    pub const END_OF_LINE: OptId = opt::END_OF_LINE;
    pub const BRACKET_SPACING: OptId = opt::BRACKET_SPACING;
    pub const ARRAY_BRACKET_SPACING: OptId = opt::ARRAY_BRACKET_SPACING;
    /// Not a top-level `format:` option: only providers that list it have it.
    pub const MAX_BLANK_LINES: OptId = opt::MAX_BLANK_LINES;
    pub const BRACE_NEWLINE: OptId = opt::BRACE_NEWLINE;
    pub const BRACE_SAME_LINE: OptId = opt::BRACE_SAME_LINE;
    pub const NAMES: [&str; 7] = [
        "line_width",
        "indent_size",
        "indent_style",
        "final_newline",
        "end_of_line",
        "bracket_spacing",
        "array_bracket_spacing",
    ];

    pub fn line_width(default: i64) -> OptionDef {
        OptionDef::int(
            LINE_WIDTH,
            default,
            (20, 1000),
            "Preferred maximum line width in columns.",
        )
    }

    pub fn indent_size(default: i64) -> OptionDef {
        OptionDef::int(
            INDENT_SIZE,
            default,
            (1, 16),
            "Columns per indentation level (also the width of a tab).",
        )
    }

    pub fn indent_style() -> OptionDef {
        OptionDef::choice(
            INDENT_STYLE,
            &["space", "tab"],
            "space",
            "Indent with spaces or tabs.",
        )
    }

    pub fn final_newline(default: bool) -> OptionDef {
        OptionDef::boolean(FINAL_NEWLINE, default, "End the file with a newline.")
    }

    pub fn max_blank_lines(default: i64, description: &'static str) -> OptionDef {
        OptionDef::int(MAX_BLANK_LINES, default, (0, 10), description)
    }

    pub fn end_of_line() -> OptionDef {
        OptionDef::choice(
            END_OF_LINE,
            &["auto", "lf", "crlf"],
            "auto",
            "Line break style of the output: `lf`, `crlf`, or `auto` to keep the file's first              line break.",
        )
    }

    pub fn bracket_spacing(default: bool) -> OptionDef {
        OptionDef::boolean(
            BRACKET_SPACING,
            default,
            "Spaces inside the braces of a one-line mapping or object: `{ a: 1 }` or `{a: 1}`.",
        )
    }

    pub fn member_chain_style(default: &'static str) -> OptionDef {
        OptionDef::choice(
            opt::MEMBER_CHAIN_STYLE,
            &["fluent", "grouped", "wrapped", "soft", "fitted"],
            default,
            "Layout of a chain of member accesses and calls that does not fit: `soft` keeps the accesses in front of the first call with the head and, once there are `member_chain_min_groups` groups after it, puts every access that follows a call or an index on a line of its own, without indentation of its own; `fluent` breaks before every dot once there are `member_chain_min_calls` calls; `grouped` keeps the head, its calls and indexes in the first group and puts a call group per line after it (a chain of up to two groups stays on one line); `wrapped` keeps the accesses in front of the first call with the head and puts every later dot on a line of its own, a call after a block or argument list that ends on a line of its own staying on that line; `fitted` keeps a chain on one line within `member_chain_width` columns, else puts every link below the head on a line of its own when each fits (the last one may run over lines).",
        )
    }

    pub fn member_chain_force_links(default: i64) -> OptionDef {
        OptionDef::int(
            opt::MEMBER_CHAIN_FORCE_LINKS,
            default,
            (0, 1000),
            "A chain of member accesses and calls with at least this many dots always breaks (`wrapped` style; 0: never).",
        )
    }

    pub fn member_chain_min_groups(default: i64) -> OptionDef {
        OptionDef::int(
            opt::MEMBER_CHAIN_MIN_GROUPS,
            default,
            (0, 1000),
            "A chain of member accesses and calls with fewer groups after the one on the head's line is never broken at the dots (`soft` style).",
        )
    }

    pub fn member_chain_min_calls(default: i64) -> OptionDef {
        OptionDef::int(
            opt::MEMBER_CHAIN_MIN_CALLS,
            default,
            (1, 1000),
            "A chain of member accesses and calls with at least this many calls is broken one call per line when it does not fit on a line (`fluent` style).",
        )
    }

    pub fn member_chain_keep_accesses(default: &'static str) -> OptionDef {
        OptionDef::choice(
            opt::MEMBER_CHAIN_KEEP_ACCESSES,
            &["never", "head", "always"],
            default,
            "In a broken member chain an access stays on the line of the call after it (`.a.b()` is one group) instead of starting a line of its own: `always`, or `head` in the first group only (which stays on the line of the head when the head name is short or a type name).",
        )
    }

    pub fn member_chain_break_on_block(default: &'static str) -> OptionDef {
        OptionDef::choice(
            opt::MEMBER_CHAIN_BREAK_ON_BLOCK,
            &["never", "inner", "any"],
            default,
            "Break a member chain one call per line when it has an argument with a block body (a lambda or an anonymous class) even if the chain would fit: `inner` when a call other than the last has one, `any` when any call has one.",
        )
    }

    pub fn type_use_annotations(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::TYPE_USE_ANNOTATIONS,
            default,
            "Annotations that belong to the type after them, not to the declaration (`@Nullable String name`): the fully qualified names the file imports them under, `*` standing for any text. They stay on the line of the declaration.",
        )
    }

    pub fn signature_wrap_annotated(default: bool) -> OptionDef {
        OptionDef::boolean(
            opt::SIGNATURE_WRAP_ANNOTATED,
            default,
            "A signature with an annotated parameter puts each parameter on a line of its own, even when it fits.",
        )
    }

    pub fn redundant_template_braces(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::REDUNDANT_TEMPLATE_BRACES,
            default,
            "String template entries of these kinds (`${name}`) lose their braces when they hold one plain name and the text after them cannot continue it.",
        )
    }

    pub fn semicolon_keep_parents(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::SEMICOLON_KEEP_PARENTS,
            default,
            "`;` between and after statements is redundant: one at the end of a line is removed, one between two statements of a line becomes a line break, except in nodes of these kinds (where it separates other things).",
        )
    }

    pub fn single_line_body_kinds(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::SINGLE_LINE_BODY_KINDS,
            default,
            "Node kinds of entries a braced body made only of them keeps on one line when the source has it on one line (`enum class E { A, B }`).",
        )
    }

    pub fn trailing_comma_last_entry(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::TRAILING_COMMA_LAST_ENTRY,
            default,
            "Pairs of a body kind and an entry kind (`ClassBody` `EnumEntry`): the last entry gets a trailing comma when the entries are one per line or several over several lines.",
        )
    }

    pub fn trailing_comma_before(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::TRAILING_COMMA_BEFORE,
            default,
            "Pairs of a node kind and the token that ends its comma-separated list (`WhenEntry` `->`): a list that spans lines gets a trailing comma and the token goes on a line of its own.",
        )
    }

    pub fn raw_string_calls(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::RAW_STRING_CALLS,
            default,
            "Names of the calls (`trimIndent`) that strip the common indentation of a multi-line raw string they follow: its lines are written at the indentation of the code around it.",
        )
    }

    pub fn open_comment_inside_parents(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::OPEN_COMMENT_INSIDE_PARENTS,
            default,
            "Node kinds whose braced body moves a comment after its `{` to the first body line; a body of any other kind keeps the comment on the `{` line. Empty: every body moves it.",
        )
    }

    pub fn comment_space_exempt(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::COMMENT_SPACE_EXEMPT,
            default,
            "Prefixes of line comments (`//region`) that the rule `comment-space` leaves as they are when the formatter runs it. With the option set, a comment with a repeated marker (`///`) or `--` after it gets its space too.",
        )
    }

    pub fn ctor_own_line_kinds(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::CTOR_OWN_LINE_KINDS,
            default,
            "Node kinds among the modifiers of a primary constructor (annotations) that put the constructor below the type name, one level in, with the supertypes and the body under that level.",
        )
    }

    pub fn continued_block_words(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::CONTINUED_BLOCK_WORDS,
            default,
            "Words (`if`, `done`) that open or close a block of the code in a continued command: a command with one keeps the indentation of its continued lines, which shows the nesting.",
        )
    }

    pub fn wrapped_body_indent_words(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::WRAPPED_BODY_INDENT_WORDS,
            default,
            "Words (`constructor`) that start a primary constructor which, when the supertypes go one per line, puts the body one level further in (its closing brace under the supertypes).",
        )
    }

    pub fn comment_trim_lines(default: bool) -> OptionDef {
        OptionDef::boolean(
            opt::COMMENT_TRIM_LINES,
            default,
            "The lines of a block comment lose their trailing blanks.",
        )
    }

    pub fn comment_keep_unicode_blanks(default: bool) -> OptionDef {
        OptionDef::boolean(
            opt::COMMENT_KEEP_UNICODE_BLANKS,
            default,
            "A comment loses only trailing ASCII whitespace; a no-break space at its end stays.",
        )
    }

    pub fn block_comment_keep_tight(default: bool) -> OptionDef {
        OptionDef::boolean(
            opt::BLOCK_COMMENT_KEEP_TIGHT,
            default,
            "A block comment written against the token after it (`f(/*name=*/x)`) stays against it; otherwise one blank follows the comment.",
        )
    }

    pub fn skip_generated(default: bool) -> OptionDef {
        OptionDef::boolean(
            opt::SKIP_GENERATED,
            default,
            "Leave generated files as written when formatting: a file whose name matches `generated_names` or whose leading comments contain one of `generated_header_markers`. A file named on the command line, read from stdin or open in the editor is treated the same. `false` formats them.",
        )
    }

    pub fn skip_generated_lint(default: bool) -> OptionDef {
        OptionDef::boolean(
            opt::SKIP_GENERATED_LINT,
            default,
            "Report nothing in generated files: a file whose name matches `generated_names` or whose leading comments contain one of `generated_header_markers`.",
        )
    }

    pub fn generated_names(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::GENERATED_NAMES,
            default,
            "Patterns of the names of generated files, matched case-insensitively against the file name without its last extension; `*` only at the start or the end (`*.g`, `Temp_*`). Read when `skip_generated` or `skip_generated_lint` is on.",
        )
    }

    pub fn generated_header_markers(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::GENERATED_HEADER_MARKERS,
            default,
            "Texts (`<auto-generated`) that mark a generated file when they occur, case-insensitively, in the comments at the start of the file; a `*` stands for any text within one line (`code generated *do not edit.`). Read when `skip_generated` or `skip_generated_lint` is on.",
        )
    }

    pub fn generated_header_skip(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::GENERATED_HEADER_SKIP,
            default,
            "Line prefixes (`#` for preprocessor lines) that do not end the leading comments when looking for `generated_header_markers`.",
        )
    }

    pub fn single_block_comment_as_line(default: bool) -> OptionDef {
        OptionDef::boolean(
            opt::SINGLE_BLOCK_COMMENT_AS_LINE,
            default,
            "A block comment that sits on one line and ends its line in the output is written as a line comment (`/* note */` becomes `// note`). Documentation comments (`/**`) and empty comments stay.",
        )
    }

    pub fn comment_reindent_lines(default: bool) -> OptionDef {
        OptionDef::boolean(
            opt::COMMENT_REINDENT_LINES,
            default,
            "The lines of a block comment keep their indentation relative to the comment's own line when the comment moves.",
        )
    }

    pub fn format_rules(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::FORMAT_RULES,
            default,
            "Ids of shared rules that rewrite the source before the layout (their fixes), besides those the language has a section for in `format.rules`.",
        )
    }

    pub fn redundant_return_types(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::REDUNDANT_RETURN_TYPES,
            default,
            "Return types (`Unit`) that a function with a block body has anyway: the rule `redundant-return-type` leaves them out when the formatter runs it (`format_rules`).",
        )
    }

    pub fn curly_style(default: &'static str) -> OptionDef {
        OptionDef::choice(
            opt::CURLY_STYLE,
            &["always", "chain"],
            default,
            "How the `curly` rule braces a body when the formatter runs it: `always` every body, `chain` the branches of a chain where one has braces, spans lines or passes the line width, and a loop body on its own line.",
        )
    }

    pub fn settle_keywords(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::SETTLE_KEYWORDS,
            default,
            "Keywords of statements whose braces depend on the line width. A file whose formatted output has a line that starts with one, has a body after its head on the same line (no `{`) and is followed by a deeper-indented line is rewritten once more, since the layout moved the code; so is one with a line wider than the line width that holds an `else` and a keyword's `(`.",
        )
    }

    pub fn annotation_inline(default: &'static str) -> OptionDef {
        OptionDef::choice(
            opt::ANNOTATION_INLINE,
            &["never", "single"],
            default,
            "A declaration whose only annotation has no arguments keeps its declaration on the line of the annotation when the source has it there (`@Test fun f()`); `never`: every annotation of a declaration has a line of its own.",
        )
    }

    pub fn annotation_source_kinds(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::ANNOTATION_SOURCE_KINDS,
            default,
            "Node kinds of declarations whose annotations stay on the lines where the source has them.",
        )
    }

    pub fn member_chain_head_calls(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::MEMBER_CHAIN_HEAD_CALLS,
            default,
            "Calls that stay on the line of the head of a broken member chain when they are among its first two groups (`list.stream()`).",
        )
    }

    pub fn member_chain_width(default: i64) -> OptionDef {
        OptionDef::int(
            opt::MEMBER_CHAIN_WIDTH,
            default,
            (0, 1000),
            "The links of a member chain on one line are at most this many columns wide, else the chain breaks (`fitted` style; 0: no limit).",
        )
    }

    pub fn member_chain_short_head(default: i64) -> OptionDef {
        OptionDef::int(
            opt::MEMBER_CHAIN_SHORT_HEAD,
            default,
            (0, 100),
            "A name of at most this many characters at the head of a broken member chain stays on the line of the first call (`x.foo()`); a capitalized name, `this`, `base`, `super` and a keyword type always do.",
        )
    }

    pub fn member_chain_factory_heads(default: bool) -> OptionDef {
        OptionDef::boolean(
            opt::MEMBER_CHAIN_FACTORY_HEADS,
            default,
            "A capitalized name or `this` at the head of a chain stays on the line of the first call (`Foo.Bar()`; `grouped` style).",
        )
    }

    pub fn member_chain_hug_calls(default: i64) -> OptionDef {
        OptionDef::int(
            opt::MEMBER_CHAIN_HUG_CALLS,
            default,
            (0, 1000),
            "A chain with at most this many calls keeps the last call's arguments on the line of the chain when they break (`Foo.Bar(\n args\n)`); a chain with more calls that does not fit on a line is broken at its dots (`grouped` style; 0: the chain's groups decide, as in Prettier).",
        )
    }

    pub fn member_chain_indent_head(default: bool) -> OptionDef {
        OptionDef::boolean(
            opt::MEMBER_CHAIN_INDENT_HEAD,
            default,
            "The first group of a chain broken at its dots is indented like the groups after it, so the arguments and blocks in it are one level deeper (`grouped` style).",
        )
    }

    pub fn member_chain_indent(default: i64) -> OptionDef {
        OptionDef::int(
            opt::MEMBER_CHAIN_INDENT,
            default,
            (0, 4),
            "Levels of indentation of the lines of a broken member chain.",
        )
    }

    pub fn assignment_layout(default: &'static str) -> OptionDef {
        OptionDef::choice(
            opt::ASSIGNMENT_LAYOUT,
            &["compact", "fluid", "break", "multiline", "below"],
            default,
            "Where the value after `=` (or `=>`) goes when the line is too long: `compact` moves a binary expression, a conditional or a query to the next line and leaves any other value on the line; `fluid` also moves strings, collection expressions and property initializers, and any other value whose first line does not fit after the operator (a string that spans lines stays on the operator's line; the body of an expression lambda moves below `=>`; chains `a = b = c` get layouts of their own); `break` moves every value that does not fit; `multiline` does the same except for a value with no place to break a line, which stays; `below` moves a value that does not fit on the operator's line below it only when it then fits on one line.",
        )
    }

    pub fn assignment_conditional(default: &'static str) -> OptionDef {
        OptionDef::choice(
            opt::ASSIGNMENT_CONDITIONAL,
            &["always", "binary_test"],
            default,
            "A conditional (`a ? b : c`) as the value of an assignment moves below the operator when it does not fit: `always`, or `binary_test` only when its test is an operator chain.",
        )
    }

    pub fn assignment_conditional_test_kinds(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::ASSIGNMENT_CONDITIONAL_TEST_KINDS,
            default,
            "Node kinds, besides operator chains, that make a conditional's test count as an operator chain for `assignment_conditional: binary_test` (a parenthesized test).",
        )
    }

    pub fn paren_line_end_parents(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::PAREN_LINE_END_PARENTS,
            default,
            "Node kinds whose parenthesized operand ends the logical line with a comment after the closing parenthesis: the pair goes and the comment is the line's.",
        )
    }

    pub fn assignment_keep_break_kinds(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::ASSIGNMENT_KEEP_BREAK_KINDS,
            default,
            "Node kinds of assignments and declarations whose value stays below the operator when the source has it there, whether or not it would fit on the line.",
        )
    }

    pub fn assignment_left_min_parameters(default: i64) -> OptionDef {
        OptionDef::int(
            opt::ASSIGNMENT_LEFT_MIN_PARAMETERS,
            default,
            (0, 1000),
            "A declaration whose parameter list has at least this many parameters keeps a value that spans lines on the line of the operator (0: off).",
        )
    }

    pub fn assignment_left_unless_kinds(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::ASSIGNMENT_LEFT_UNLESS_KINDS,
            default,
            "Node kinds among the children of a declaration (a return type's colon) that turn off `assignment_left_min_parameters`.",
        )
    }

    pub fn assignment_op_token_skip_kinds(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::ASSIGNMENT_OP_TOKEN_SKIP_KINDS,
            default,
            "Node kinds of assignments whose operator is not searched for a line comment after it (the comment stays where it is); every other assignment keeps its value below the operator when a line comment follows the operator.",
        )
    }

    pub fn assignment_destructure_kinds(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::ASSIGNMENT_DESTRUCTURE_KINDS,
            default,
            "Node kinds of a destructuring on the left of an assignment: one of more than two entries with a renamed or defaulted entry breaks in preference to the value.",
        )
    }

    pub fn assignment_generic_closure_kinds(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::ASSIGNMENT_GENERIC_CLOSURE_KINDS,
            default,
            "Node kinds of declarations whose generic closure value (`const f = <T>(a: T) => b`) stays on the operator's line while the left side breaks.",
        )
    }

    pub fn type_argument_complex_kinds(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::TYPE_ARGUMENT_COMPLEX_KINDS,
            default,
            "Node kinds of a lone type argument that make a call chain worth breaking inside (several type arguments always do).",
        )
    }

    pub fn rewrite_parenthesize_pairs(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::REWRITE_PARENTHESIZE_PAIRS,
            default,
            "Pairs of node kinds (child, parent, child, parent, ...): a node of the first kind directly inside one of the second gets parentheses around it.",
        )
    }

    pub fn assignment_hug_except_kinds(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::ASSIGNMENT_HUG_EXCEPT_KINDS,
            default,
            "Kinds of assignment (a declaration) whose value does not stay on the operator's line when its kind is in `assignment_hug_kinds`.",
        )
    }

    pub fn assignment_hug_kinds(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::ASSIGNMENT_HUG_KINDS,
            default,
            "Node kinds of a value that stays on the operator's line and breaks inside (an array literal: `entries = [`).",
        )
    }

    pub fn assignment_indent(default: i64) -> OptionDef {
        OptionDef::int(
            opt::ASSIGNMENT_INDENT,
            default,
            (1, 4),
            "Levels of indentation of a value that moves below the operator of an assignment.",
        )
    }

    pub fn conditional_layout(default: &'static str) -> OptionDef {
        OptionDef::choice(
            opt::CONDITIONAL_LAYOUT,
            &["indented", "chained", "ladder"],
            default,
            "Layout of a conditional (`a ? b : c`) that does not fit: `indented` puts the branches one level below the test, each conditional a group of its own; `chained` aligns the branches after `? ` and `: ` and breaks a chain of conditionals in the `else` branch as one; `ladder` is `indented`, except that a chain of conditionals in the `else` branch puts every `: test ? value` on a line of its own at the level of the first test.",
        )
    }

    pub fn conditional_indent(default: i64) -> OptionDef {
        OptionDef::int(
            opt::CONDITIONAL_INDENT,
            default,
            (1, 4),
            "Levels of indentation of the branches of a broken conditional in the `indented` layout.",
        )
    }

    pub fn binary_operator_line(default: &'static str) -> OptionDef {
        OptionDef::choice(
            opt::BINARY_OPERATOR_LINE,
            &["start", "end"],
            default,
            "Where an operator of a chain (`a + b + c`) that does not fit goes: `start` breaks before it and puts one operand per line; `end` keeps it at the end of the line and moves an operand down only when it does not fit (a chain that mixes node kinds breaks at every operator).",
        )
    }

    pub fn binary_indent(default: i64) -> OptionDef {
        OptionDef::int(
            opt::BINARY_INDENT,
            default,
            (1, 4),
            "Levels of indentation of the continuation lines of a broken operator chain.",
        )
    }

    pub fn label_blank_line(default: bool) -> OptionDef {
        OptionDef::boolean(
            opt::LABEL_BLANK_LINE,
            default,
            "A blank line between a label and the statement it labels stays (at most one).",
        )
    }

    pub fn binary_break_kinds(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::BINARY_BREAK_KINDS,
            default,
            "Node kinds of an operand that make a chain break at its operators whatever its width (`a && let Some(x) = y && b`); an operator stays on the line of a left side no longer than an indentation.",
        )
    }

    pub fn binary_inline_right_kinds(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::BINARY_INLINE_RIGHT_KINDS,
            default,
            "Node kinds of a right operand that stays on the operator's line, whatever its length (`x is {` ... `}`), unless the operation is an operand of another chain or the test of a conditional: the operand breaks, the operation does not.",
        )
    }

    pub fn binary_open_kinds(default: &[&str]) -> OptionDef {
        OptionDef::words(
            opt::BINARY_OPEN_KINDS,
            default,
            "Node kinds of operator chains that, as an operand of another chain, print their operators in the group of that chain, indented, with no group of their own (`x is A or B`: a break puts every `or` on its own line).",
        )
    }

    pub fn binary_group_mixed_chains(default: bool) -> OptionDef {
        OptionDef::boolean(
            opt::BINARY_GROUP_MIXED_CHAINS,
            default,
            "A single binary operation (`a.length > 0` in `a.length > 0 || b`) is grouped also when its parent or a side is an operation of another kind; off: it is not when any of them is an operator chain of whatever kind.",
        )
    }

    pub fn binary_group_single(default: bool) -> OptionDef {
        OptionDef::boolean(
            opt::BINARY_GROUP_SINGLE,
            default,
            "A single binary operation (`a(...) == b`) whose parent, left and right side are no operation of its kind breaks before its operator only when the operator and the right side do not fit on the line where the left side ends, however the left side breaks (an operator at the start of a line only; one at the end always does this).",
        )
    }

    pub fn binary_hug(default: &'static str) -> OptionDef {
        OptionDef::choice(
            opt::BINARY_HUG,
            &["never", "assignment", "statement"],
            default,
            "A broken operator chain leaves the indentation of its continuation lines to the layout around it: `assignment` for the value of an assignment, declaration or entry, `statement` also for the value of `return` and `throw`.",
        )
    }

    pub fn hug_first_argument(default: bool) -> OptionDef {
        OptionDef::boolean(
            opt::HUG_FIRST_ARGUMENT,
            default,
            "A function that is the first of two arguments stays on the call's line while its body breaks (`setTimeout(() => {...}, 500)`), when the other argument is short.",
        )
    }

    pub fn hug_last_argument(default: &'static str) -> OptionDef {
        OptionDef::choice(
            opt::HUG_LAST_ARGUMENT,
            &["never", "sole", "sole_bare", "last"],
            default,
            "A function, object or array that is the last argument stays on the call's line while its body breaks: `last` for the last of any number of arguments, `sole` only for an argument that is alone, `sole_bare` only for a function alone that has no parameters or one without parentheses (`x => ...`, `() => ...`), `never` not at all.",
        )
    }

    pub fn initializer_fill_width(default: i64) -> OptionDef {
        OptionDef::int(
            opt::INITIALIZER_FILL_WIDTH,
            default,
            (0, 100),
            "The elements of an array initializer are filled (as many as fit on a line) when each is shorter than this many characters in the source; 0: never.",
        )
    }

    pub fn indent_nested_binary(default: bool) -> OptionDef {
        OptionDef::boolean(
            opt::INDENT_NESTED_BINARY,
            default,
            "Indent the operands of a binary expression that is itself an operand of a binary expression with an operator of another precedence (`a && b || c`).",
        )
    }

    pub fn array_bracket_spacing(default: bool) -> OptionDef {
        OptionDef::boolean(
            ARRAY_BRACKET_SPACING,
            default,
            "Spaces inside the brackets of a one-line sequence or array: `[ 1, 2 ]` or `[1, 2]`.",
        )
    }
}
impl Later {
    fn get(&self) -> &OptionSchema {
        self.cell.get_or_init(|| {
            let built = (self.build)();
            Box::new(if self.extra.is_empty() {
                built
            } else {
                built.extended(self.extra.clone())
            })
        })
    }
}

impl OptionSchema {
    /// The preset named `language/name`.
    pub fn find_preset(&self, name: &str) -> Option<&Preset> {
        self.presets().iter().find(|p| p.name == name)
    }
}

fn is_word(value: &OptionValue) -> bool {
    matches!(value, OptionValue::String(s)
        if !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '_'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schema() -> OptionSchema {
        OptionSchema::new(vec![
            shared::line_width(80),
            shared::indent_size(2),
            OptionDef::choice("embed_mode", &["a", "b"], "a", "A mode."),
        ])
    }

    #[test]
    fn defaults_and_checked_values() {
        let s = schema();
        let mut r = s.defaults();
        assert_eq!(r.int(opt::LINE_WIDTH), 80);
        s.apply(&mut r, "embed_mode", &OptionValue::String("b".into()))
            .unwrap();
        assert_eq!(r.str(opt::EMBED_MODE), "b");
        for (name, value, needle) in [
            (
                "nope",
                OptionValue::Bool(true),
                "format option `nope`: unknown",
            ),
            (
                "line_widht",
                OptionValue::Int(90),
                "did you mean `line_width`",
            ),
            (
                "embed_mode",
                OptionValue::String("c".into()),
                "one of: a, b",
            ),
            ("line_width", OptionValue::Int(5), "between 20 and 1000"),
            ("line_width", OptionValue::Bool(true), "integer"),
        ] {
            let e = s.apply(&mut r, name, &value).unwrap_err();
            assert!(e.to_string().contains(needle), "{e}");
        }
    }
}
