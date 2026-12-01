//! Grammar descriptions (`grammars/<lang>.grammar`).
//!
//! ```text
//! // comment
//! language json 1 "JSON"              // name, LanguageId (1..=31), display name (optional)
//! comments line "//" block "/*" "*/"   // either part optional
//! trivia Comment line "#" block "/*" "*/"   // text between tokens: see `trivia_row`
//! rule no-print level off calls "print" // a rule's level and option values in this language (optional rows)
//! imports by-kind keywords "import" modifiers "static" alias-after "as"   // the words of an import statement (optional)
//! case-insensitive                    // command and function names compare without case (PowerShell; optional)
//! hoisted "var"                        // declaration keywords whose bare declarations hoist (optional)
//! suppress disable-next-line "sudsy-disable-next-line"   // role, marker; roles: disable-next-line,
//!                                                        // disable-line, disable, enable, disable-file, ignore*,
//!                                                        // and for other tools' forms disable-line-or-next,
//!                                                        // disable-line-or-block, disable-all, enable-all
//!                                                        // `directive` marks the comments of another tool
//!                                                        // (`"rubocop:"`), `directive-group` lists the groups
//!                                                        // its rule names may start with; a row takes several markers
//!                                                        // and ends in `from <catalog> ["prefix"] ...` for the
//!                                                        // markers of another tool, whose rule names are
//!                                                        // catalog entries
//! token Whitespace #trivia #whitespace // variable-text token with tags
//! token LBrace "{" #punctuation        // fixed-text token
//! format percent operator "%"         // format strings: see `FormatRow`
//! string String quote "\"" escape "\\" map "n" 10 hex "u" 4   // a string kind: see `string_row`
//! node Member #key-value = key:String Colon value:#value
//! node Array #value #delimited-list = LBracket elements:#value* RBracket
//! roles                                // opt in: every node kind has a role tag or #opaque
//! node Call #call = callee:#value args=arguments:ArgList   // `args` fills the role field `arguments`
//! ```
//!
//! A node body is a list of items `[label:]Ref[?|*]`. `Ref` is a node or token
//! name, or `#tag` meaning "any kind carrying that tag" (all nodes or all
//! tokens, or a union of both, which has no typed accessor). Labeled items become typed
//! accessors; unlabeled ones document the shape. A declaration may continue on following indented
//! lines. A body is matched against a node's children in order (see [`crate::ast::assign`]), so the same type may appear in several
//! items; bodies are not enforced against trees, the conformance suites check them.
//!
//! Kind ids are assigned in declaration order, see [`crate::kind`]. The
//! grammar's version is a SHA-256 over its lexemes (comments and layout do not
//! change it; declaration order does).
//!
//! concept: none (infrastructure: grammar model)

mod parse;

use crate::containers::ContainerRow;
use crate::embed_rows::EmbedRow;
use crate::kind::{LanguageId, SyntaxKind};
use crate::regex::{RegexCall, RegexRow};
use crate::scan::{TriviaRow, TriviaSyntax};
use crate::strings::{StringSyntax, Unknown};
use crate::tree::{SyntaxElement, SyntaxNode};
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

pub use parse::GrammarError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cardinality {
    One,
    Optional,
    Many,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    Kind(SyntaxKind),
    Tag(Arc<str>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub label: Option<String>,
    /// The role field the item fills when its label differs (`label=field:Type`).
    pub field: Option<String>,
    pub target: Target,
    pub cardinality: Cardinality,
}

#[derive(Clone, Debug)]
pub struct KindDef {
    pub name: String,
    pub kind: SyntaxKind,
    /// Fixed text of a token (punctuation, keywords).
    pub text: Option<String>,
    pub tags: Vec<Arc<str>>,
    /// Shape of a node; empty for tokens.
    pub body: Vec<Item>,
}

impl KindDef {
    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| &**t == tag)
    }

    /// Labeled body items, i.e. the ones that become accessors.
    pub fn fields(&self) -> impl Iterator<Item = &Item> {
        self.body.iter().filter(|i| i.label.is_some())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommentSyntax {
    pub line: Option<String>,
    pub block: Option<(String, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suppression {
    pub role: String,
    pub marker: String,
    /// The parity catalogs (and the prefix their entries carry in a comment) whose rule names
    /// follow a marker of another tool; empty for Sudsy's own markers.
    pub from: Vec<(String, String)>,
}

/// A `rule` row: the language's level and option values of a shared rule (`level`; each option's
/// strings, read as the option's type).
#[derive(Debug, Clone)]
pub struct RuleRow {
    pub id: String,
    pub level: Option<String>,
    pub options: Vec<(String, Vec<String>)>,
}

/// How operators of one precedence level join into a chain (`precedence` lines).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Assoc {
    /// `a op b op c` is `(a op b) op c`; every operator of the level flattens.
    Left,
    /// `a op (b op c)`: flattens down the right side.
    Right,
    /// Only repeats of the same operator flatten (`a * b * c`, not `a * b / c`).
    Same,
    /// Never flattens (`a == b == c`).
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Precedence {
    /// Higher binds tighter.
    pub level: u8,
    pub assoc: Assoc,
}

/// The `keys` line: how the name of an entry's key is read from the text (see `core_rules::names`).
/// A key is its text with one pair of quotes stripped; the options change that.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeySyntax {
    /// Names are case-insensitive.
    pub lowercase: bool,
    /// Escapes of a `#string` key are decoded (`"a\u0062"` is `ab`).
    pub decode: bool,
    /// A key is a node with a static name (an identifier, a string or number literal) or none (a
    /// computed key): `names::static_name`.
    pub static_names: bool,
    /// A prefix that is not part of the name (a GraphQL variable's `$`).
    pub strip: Option<String>,
    /// The node kind of an alias an entry may have, which is its name instead (a GraphQL response name).
    pub alias: Option<SyntaxKind>,
    pub(crate) alias_name: Option<String>,
    /// The node kinds that have an alias in their body: the only entries to look for one in.
    pub alias_in: Vec<SyntaxKind>,
    /// A key that merges other mappings and may repeat (YAML `<<`).
    pub merge: Option<String>,
    /// Words that make an entry a getter or a setter, in that order (`get`, `set`); a getter and
    /// a setter may share a name.
    pub accessors: Vec<String>,
    /// The grammar has `#key-part` tokens: its keys may be paths.
    pub parts: bool,
    /// No option applies: a key is its text with the quotes stripped.
    pub plain: bool,
}

/// The `imports` line: the words an import statement is made of (see `core_rules::imports`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportSyntax {
    /// Words that open a statement (`import`, `using`, `from`).
    pub keywords: Vec<String>,
    /// Words in front of the path that are not part of it (`static`, `global`, `public`).
    pub modifiers: Vec<String>,
    /// A word between the path and the alias (`as`).
    pub alias_after: Vec<String>,
    /// A word between the alias and the path (`=`).
    pub alias_before: Vec<String>,
    /// A word after the path that starts a list of members (`from m import a, b`).
    pub members: Vec<String>,
    /// A run of statements ends where the kind of node changes (`use` and `mod` lines sort apart).
    pub by_kind: bool,
}

/// One `precedence <level> <assoc> "op"...` line.
#[derive(Clone, Debug)]
pub struct PrecedenceRow {
    pub level: u8,
    pub assoc: Assoc,
    pub operators: Vec<String>,
}

/// Where the arguments of a format string are, in a `format <flavor> <via> "<name>"` row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatVia {
    /// `"text" <name> arguments`: a `#binary` whose left operand is the string and whose operator
    /// text is the name (`%`).
    Operator,
    /// `"text".<name>(arguments)`: a `#call` of a `#member-access` on the string with that member.
    Method,
}

/// A `format` row: strings of the flavor (the placeholder syntax of `core_rules::format_strings`:
/// `percent`, `brace`) are checked against the arguments found the way `via` says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormatRow {
    pub flavor: String,
    pub via: FormatVia,
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct Grammar {
    pub language: String,
    pub language_id: LanguageId,
    /// The language's name for people (`C#`); the `language` name when the grammar gives none.
    pub title: String,
    pub comments: CommentSyntax,
    pub suppressions: Vec<Suppression>,
    /// The grammar declared `roles`: [`Grammar::check_roles`] applies.
    pub requires_roles: bool,
    /// Operator text to operator kind (`operators` lines).
    operators: HashMap<String, String>,
    /// Declaration keywords whose declarations hoist (`hoisted` line: JS `var`).
    hoisted: Vec<String>,
    /// Names compare without case (`case-insensitive` line).
    case_insensitive: bool,
    /// The `rule` rows: a shared rule's level and option values for this language.
    rule_rows: Vec<RuleRow>,
    /// The `precedence` lines (a handful of rows: scanned) and the bytes their operators start with.
    precedence_rows: Vec<PrecedenceRow>,
    precedence_starts: [bool; 256],
    keys: KeySyntax,
    imports: ImportSyntax,
    /// The `string` rows, grouped by token kind.
    strings: Vec<(SyntaxKind, StringSyntax)>,
    /// The `regex` and `regex-call` rows.
    regex_rows: Vec<RegexRow>,
    regex_calls: Vec<RegexCall>,
    /// Per token index, where its rows start in `strings` (`u32::MAX`: none).
    string_first: Vec<u32>,
    /// The `trivia` rows.
    pub trivia: TriviaSyntax,
    /// The `format` rows: how a format string and its arguments are written.
    pub formats: Vec<FormatRow>,
    /// The `embed` rows: where the code of other languages is.
    embeds: Vec<EmbedRow>,
    /// The `container` rows.
    containers: Vec<ContainerRow>,
    nodes: Vec<KindDef>,
    tokens: Vec<KindDef>,
    by_name: HashMap<String, SyntaxKind>,
    /// The grammar text: the hash is computed from it on demand.
    source: Box<str>,
    hash: OnceLock<String>,
    /// Hot tags per kind, indexed like `tokens` and `nodes`.
    token_flags: Vec<u32>,
    node_flags: Vec<u32>,
    /// Bit `i` set: token `i` is trivia (the first 64 tokens; a parser reads it per token).
    trivia_mask: u64,
    /// Does a node kind carry `trivia` (a structured comment)?
    trivia_nodes: bool,
    /// Per body item of every node, in node order: the range of `pool` holding the sorted kinds
    /// the item accepts. `body_start[i]..body_start[i + 1]` are the items of node `i`.
    bodies: Vec<(u32, u32)>,
    body_start: Vec<u32>,
    pool: Vec<SyntaxKind>,
    /// Trivia and `ERROR`, sorted: invisible to bodies.
    skip: Vec<SyntaxKind>,
    /// Node kinds per tag, in id order.
    tag_nodes: HashMap<String, Vec<SyntaxKind>>,
}

/// Tags that formatting code asks about for every token or node: answered from a bit set
/// instead of scanning the tag strings.
const HOT_TAGS: [&str; 30] = [
    "trivia",
    "separator",
    "optional",
    "restyle",
    "comment",
    "delimited-list",
    "block",
    "key-value",
    "verbatim-trivia",
    "glue",
    "close",
    "indentable",
    "parenthesized",
    "stray",
    "list-prefix",
    "string",
    "transparent",
    "key-part",
    "number",
    "hole",
    "final",
    "wrapper",
    "binary-chain",
    "member-chain",
    "assignment",
    "initializer-expression",
    "statement",
    "type-declaration",
    "namespace",
    "switch-label",
];

/// The index of a hot tag in [`HOT_TAGS`]: a `match`, which compiles to a length switch where a scan
/// of the table would compare every name (the rule dispatch asks for tags that are not hot too).
#[inline(always)]
fn hot_index(tag: &str) -> Option<usize> {
    Some(match tag {
        "trivia" => 0,
        "separator" => 1,
        "optional" => 2,
        "restyle" => 3,
        "comment" => 4,
        "delimited-list" => 5,
        "block" => 6,
        "key-value" => 7,
        "verbatim-trivia" => 8,
        "glue" => 9,
        "close" => 10,
        "indentable" => 11,
        "parenthesized" => 12,
        "stray" => 13,
        "list-prefix" => 14,
        "string" => 15,
        "transparent" => 16,
        "key-part" => 17,
        "number" => 18,
        "hole" => 19,
        "final" => 20,
        "wrapper" => 21,
        "binary-chain" => 22,
        "member-chain" => 23,
        "assignment" => 24,
        "initializer-expression" => 25,
        "statement" => 26,
        "type-declaration" => 27,
        "namespace" => 28,
        "switch-label" => 29,
        _ => return None,
    })
}

/// The bit of a hot tag, found by its name (a tag missing from the table fails the build).
const fn hot_bit(tag: &str) -> u32 {
    let mut i = 0;
    while i < HOT_TAGS.len() {
        if HOT_TAGS[i].len() == tag.len() {
            let (a, b) = (HOT_TAGS[i].as_bytes(), tag.as_bytes());
            let mut j = 0;
            while j < a.len() && a[j] == b[j] {
                j += 1;
            }
            if j == a.len() {
                return 1 << i;
            }
        }
        i += 1;
    }
    panic!("not a hot tag")
}

const TRIVIA: u32 = hot_bit("trivia");

fn hot_flags(defs: &[KindDef]) -> Vec<u32> {
    defs.iter()
        .map(|d| {
            HOT_TAGS
                .iter()
                .enumerate()
                .filter(|(_, t)| d.has_tag(t))
                .fold(0u32, |acc, (i, _)| acc | 1 << i)
        })
        .collect()
}

/// Where a labelled body item is (see [`Grammar::slot`], [`Grammar::field_at`]).
#[derive(Clone, Copy)]
pub struct FieldAt {
    item: usize,
    /// The child position when each item before it and it are `One`.
    fixed: Option<usize>,
}

impl FieldAt {
    /// The position among the children that are not skipped, when the item is at a fixed one.
    pub fn fixed(&self) -> Option<usize> {
        self.fixed
    }
}

/// One node kind's body as [`crate::ast::assign`] sees it.
#[derive(Clone, Copy)]
struct GrammarBody<'g> {
    grammar: &'g Grammar,
    kinds: &'g [(u32, u32)],
    body: &'g [Item],
}

impl crate::ast::Body for GrammarBody<'_> {
    fn slots(&self) -> usize {
        self.kinds.len()
    }
    fn accepts(&self, slot: usize, kind: SyntaxKind) -> bool {
        match self.grammar.range(self.kinds[slot]) {
            [only] => *only == kind,
            kinds => kinds.binary_search(&kind).is_ok(),
        }
    }
    fn many(&self, slot: usize) -> bool {
        self.body[slot].cardinality == Cardinality::Many
    }
    fn skips(&self, kind: SyntaxKind) -> bool {
        kind == SyntaxKind::ERROR || self.grammar.is_trivia(kind)
    }
}

impl Grammar {
    /// Fills the tables derived from the kinds: resolved bodies, the skipped kinds and the nodes
    /// per tag. One pass collects the kinds of every tag; a body item takes its range of the pool.
    fn resolve(&mut self) {
        let mut all: HashMap<&str, Vec<SyntaxKind>> = HashMap::new();
        let mut of_nodes: HashMap<&str, Vec<SyntaxKind>> = HashMap::new();
        for d in self.tokens.iter().chain(&self.nodes) {
            for t in &d.tags {
                all.entry(t).or_default().push(d.kind);
            }
        }
        for d in &self.nodes {
            for t in &d.tags {
                of_nodes.entry(t).or_default().push(d.kind);
            }
        }
        // The pool holds each tag's sorted kinds once; a body item of that tag shares the range.
        let mut pool: Vec<SyntaxKind> = Vec::new();
        let mut ranges: HashMap<&str, (u32, u32)> = HashMap::new();
        let mut bodies = Vec::new();
        let mut body_start = Vec::with_capacity(self.nodes.len() + 1);
        for d in &self.nodes {
            body_start.push(bodies.len() as u32);
            for i in &d.body {
                bodies.push(match &i.target {
                    Target::Kind(k) => {
                        pool.push(*k);
                        (pool.len() as u32 - 1, pool.len() as u32)
                    }
                    Target::Tag(t) => *ranges.entry(t).or_insert_with(|| {
                        let start = pool.len() as u32;
                        let mut kinds = all.get(&**t).cloned().unwrap_or_default();
                        kinds.sort();
                        pool.extend(kinds);
                        (start, pool.len() as u32)
                    }),
                });
            }
        }
        body_start.push(bodies.len() as u32);
        let mut skip: Vec<SyntaxKind> = std::iter::once(SyntaxKind::ERROR)
            .chain(all.get("trivia").into_iter().flatten().copied())
            .collect();
        skip.sort();
        let tag_nodes = of_nodes
            .into_iter()
            .map(|(t, v)| (t.to_string(), v))
            .collect();
        self.bodies = bodies;
        self.body_start = body_start;
        self.pool = pool;
        self.skip = skip;
        self.tag_nodes = tag_nodes;
    }

    fn range(&self, (start, end): (u32, u32)) -> &[SyntaxKind] {
        &self.pool[start as usize..end as usize]
    }

    fn body_ranges(&self, node: SyntaxKind) -> Option<&[(u32, u32)]> {
        let i = node.index() as usize;
        let (a, b) = (*self.body_start.get(i)?, *self.body_start.get(i + 1)?);
        self.bodies.get(a as usize..b as usize)
    }

    /// For each body item of a node kind, the sorted kinds it accepts.
    pub fn body_kinds(&self, node: SyntaxKind) -> Option<impl Iterator<Item = &[SyntaxKind]>> {
        self.def(node)?;
        Some(self.body_ranges(node)?.iter().map(|r| self.range(*r)))
    }

    /// Trivia kinds and `ERROR`, sorted: they take no part in matching bodies.
    pub fn skipped_kinds(&self) -> &[SyntaxKind] {
        &self.skip
    }

    /// The node kinds carrying `tag`, in id order (precomputed; empty for an unknown tag).
    pub fn nodes_with_tag(&self, tag: &str) -> &[SyntaxKind] {
        self.tag_nodes.get(tag).map_or(&[], Vec::as_slice)
    }

    /// The language's `rule` row of the rule `id`.
    pub fn rule_row(&self, id: &str) -> Option<&RuleRow> {
        self.rule_rows.iter().find(|r| r.id == id)
    }

    /// Do names compare without case (`case-insensitive` line)?
    pub fn is_case_insensitive(&self) -> bool {
        self.case_insensitive
    }

    /// Is `keyword` one of the `hoisted` declaration keywords?
    pub fn is_hoisted(&self, keyword: &str) -> bool {
        self.hoisted.iter().any(|h| h == keyword)
    }

    /// Does the body of `kind` have an item labelled `label` or filling the field `label`?
    pub fn has_field(&self, kind: SyntaxKind, label: &str) -> bool {
        self.def(kind).is_some_and(|d| {
            d.body
                .iter()
                .any(|i| i.label.as_deref() == Some(label) || i.field.as_deref() == Some(label))
        })
    }

    /// The child of `node` in a body item labelled `label` or filling the role field `label` (the
    /// first, for a repeated item or several items of one field: a postfix `operator` after the
    /// operand and a prefix one before it are two items of the field `operator`).
    /// Found with the routine the generated accessors use, so it agrees with them.
    pub fn slot(&self, node: &SyntaxNode, label: &str) -> Option<SyntaxElement> {
        let def = self.def(node.kind())?;
        let body = GrammarBody {
            grammar: self,
            kinds: self.body_ranges(node.kind())?,
            body: &def.body,
        };
        crate::ast::assign(node, body)
            .find(|(i, _)| {
                let item = &def.body[*i];
                item.label.as_deref() == Some(label) || item.field.as_deref() == Some(label)
            })
            .map(|(_, e)| e)
    }

    /// [`Grammar::slot`] on the non-trivia children of `node` already collected (`children`):
    /// no second walk of the tree; an item that follows only single required items is read at its
    /// fixed child position.
    pub fn slot_in(
        &self,
        kind: SyntaxKind,
        children: &[SyntaxElement],
        label: &str,
    ) -> Option<SyntaxElement> {
        let at = self.field_at(kind, label)?;
        if let Some(p) = at.fixed {
            let e = children.get(p)?;
            if e.kind() != SyntaxKind::ERROR && self.accepts(kind, at.item, e.kind()) {
                return Some(e.clone());
            }
        }
        self.slot_slow(kind, children.iter().cloned(), label)
    }

    /// Where the body item labelled `label` (or filling the field `label`) of `kind` is.
    pub fn field_at(&self, kind: SyntaxKind, label: &str) -> Option<FieldAt> {
        let def = self.def(kind)?;
        let mut all_one = true;
        for (i, item) in def.body.iter().enumerate() {
            all_one &= item.cardinality == Cardinality::One;
            if item.label.as_deref() == Some(label) || item.field.as_deref() == Some(label) {
                return Some(FieldAt {
                    item: i,
                    fixed: all_one.then_some(i),
                });
            }
        }
        None
    }

    /// The kinds the body item at `at` takes, sorted.
    pub fn accepted(&self, kind: SyntaxKind, at: FieldAt) -> &[SyntaxKind] {
        let (start, end) = self.bodies[self.body_start[kind.index() as usize] as usize + at.item];
        &self.pool[start as usize..end as usize]
    }

    /// Is `kind` left out of the child positions (trivia, `ERROR`)?
    #[inline]
    pub fn is_skipped(&self, kind: SyntaxKind) -> bool {
        self.skip.binary_search(&kind).is_ok()
    }

    fn accepts(&self, kind: SyntaxKind, item: usize, child: SyntaxKind) -> bool {
        let (start, end) = self.bodies[self.body_start[kind.index() as usize] as usize + item];
        let kinds = &self.pool[start as usize..end as usize];
        match kinds {
            [only] => *only == child,
            _ => kinds.binary_search(&child).is_ok(),
        }
    }

    fn slot_slow(
        &self,
        kind: SyntaxKind,
        children: impl Iterator<Item = SyntaxElement>,
        label: &str,
    ) -> Option<SyntaxElement> {
        let def = self.def(kind)?;
        let body = GrammarBody {
            grammar: self,
            kinds: self.body_ranges(kind)?,
            body: &def.body,
        };
        crate::ast::assign_of(children, body)
            .find(|(i, _)| {
                let item = &def.body[*i];
                item.label.as_deref() == Some(label) || item.field.as_deref() == Some(label)
            })
            .map(|(_, e)| e)
    }

    /// Every child of `node` in the items of the field `label`, in order (the `cases` of a switch).
    pub fn slots<'a>(
        &'a self,
        node: &'a SyntaxNode,
        label: &'a str,
    ) -> impl Iterator<Item = SyntaxElement> + 'a {
        let def = self.def(node.kind());
        let body = def.and_then(|def| {
            Some(GrammarBody {
                grammar: self,
                kinds: self.body_ranges(node.kind())?,
                body: &def.body,
            })
        });
        body.into_iter().flat_map(move |body| {
            crate::ast::assign(node, body).filter_map(move |(i, e)| {
                let item = &body.body[i];
                (item.label.as_deref() == Some(label) || item.field.as_deref() == Some(label))
                    .then_some(e)
            })
        })
    }

    /// The operator kind (`equality`, `logical`, ...; [`crate::roles::OPERATOR_KINDS`]) of operator
    /// text: the grammar's `operators` lines, then the common table.
    pub fn operator_kind(&self, text: &str) -> Option<&str> {
        match self.operators.get(text) {
            Some(kind) => Some(kind),
            None => crate::roles::common_operator_kind(text),
        }
    }

    /// The grammar's `keys` line (all defaults without one).
    pub fn keys(&self) -> &KeySyntax {
        &self.keys
    }

    /// The grammar's `imports` line (empty without one).
    pub fn imports(&self) -> &ImportSyntax {
        &self.imports
    }

    /// The precedence level and associativity of binary operator text (the grammar's `precedence`
    /// lines); `None` for text with no entry.
    pub fn precedence(&self, text: &str) -> Option<Precedence> {
        if !self.precedence_starts[*text.as_bytes().first()? as usize] {
            return None;
        }
        self.precedence_rows
            .iter()
            .find(|r| r.operators.iter().any(|o| o == text))
            .map(|r| Precedence {
                level: r.level,
                assoc: r.assoc,
            })
    }

    /// The first of the `string` rows of the token kind `kind`.
    fn first_string(&self, kind: SyntaxKind) -> usize {
        match self.string_first.get(kind.index() as usize) {
            Some(&i) if i != u32::MAX && kind.is_token() && kind.lang() == self.language_id => {
                i as usize
            }
            _ => self.strings.len(),
        }
    }

    /// The `string` rows of the token kind `kind`.
    pub fn string_rows(&self, kind: SyntaxKind) -> impl Iterator<Item = &StringSyntax> {
        (self.strings[self.first_string(kind)..].iter())
            .take_while(move |(k, _)| *k == kind)
            .map(|(_, s)| s)
    }

    /// The first `string` row of the token kind `kind`.
    pub fn string_row(&self, kind: SyntaxKind) -> &StringSyntax {
        let row = self.string_rows(kind).next();
        row.expect("the grammar has a string row for the token")
    }

    /// The `regex` row of the token kind `kind`.
    pub fn regex_row(&self, kind: SyntaxKind) -> Option<&RegexRow> {
        self.regex_rows.iter().find(|r| r.kind == Some(kind))
    }

    /// The `container` rows.
    pub fn containers(&self) -> &[ContainerRow] {
        &self.containers
    }

    /// The `embed` rows.
    pub fn embed_rows(&self) -> &[EmbedRow] {
        &self.embeds
    }

    /// The `regex-call` rows: calls whose first argument is a regex source.
    pub fn regex_calls(&self) -> &[RegexCall] {
        &self.regex_calls
    }

    /// The value of a string token of kind `kind`: [`StringSyntax::value_of`] of the first of its
    /// rows whose delimiter the text starts with (`None`: no row, or an invalid escape).
    pub fn string_value<'a>(&self, kind: SyntaxKind, text: &'a str) -> Option<Cow<'a, str>> {
        for (k, row) in &self.strings[self.first_string(kind)..] {
            if *k != kind {
                break;
            }
            if let Some(inner) = row.unescaped(text) {
                return Some(Cow::Borrowed(inner));
            }
            if let Some(lit) = row.split(text) {
                return row.value_of(lit);
            }
        }
        None
    }

    /// What is wrong with the roles of a grammar that declared `roles`: a node kind with no role
    /// tag and no `#opaque`, an opaque one with a role, a role whose required fields its body
    /// lacks. Empty for a grammar that did not opt in.
    pub fn check_roles(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if !self.requires_roles {
            return errors;
        }
        for n in &self.nodes {
            let roles: Vec<_> = n
                .tags
                .iter()
                .filter_map(|t| crate::roles::role(t))
                .collect();
            let opaque = n.has_tag(crate::roles::OPAQUE);
            match (roles.is_empty(), opaque) {
                (true, false) => errors.push(format!("{}: no role and not #opaque", n.name)),
                (false, true) => errors.push(format!("{}: #opaque with a role", n.name)),
                _ => {}
            }
            for r in roles {
                for (field, required) in r.fields() {
                    let has = n.body.iter().any(|i| {
                        i.label.as_deref() == Some(field) || i.field.as_deref() == Some(field)
                    });
                    if required && !has {
                        errors.push(format!(
                            "{}: role #{} needs field `{field}`",
                            n.name, r.name
                        ));
                    }
                }
            }
        }
        errors
    }

    pub fn parse(source: &str) -> Result<Grammar, GrammarError> {
        parse::parse(source)
    }

    /// Content hash (hex SHA-256); the grammar's version.
    pub fn hash(&self) -> &str {
        self.hash.get_or_init(|| parse::content_hash(&self.source))
    }

    pub fn nodes(&self) -> &[KindDef] {
        &self.nodes
    }

    /// The root node of the language: the first node of the grammar.
    pub fn root(&self) -> SyntaxKind {
        self.nodes[0].kind
    }

    pub fn tokens(&self) -> &[KindDef] {
        &self.tokens
    }

    pub fn kind_by_name(&self, name: &str) -> Option<SyntaxKind> {
        self.by_name.get(name).copied()
    }

    /// Definition of a kind of this language; `None` for core or foreign kinds.
    pub fn def(&self, kind: SyntaxKind) -> Option<&KindDef> {
        if kind.lang() != self.language_id {
            return None;
        }
        let list = if kind.is_token() {
            &self.tokens
        } else {
            &self.nodes
        };
        list.get(kind.index() as usize)
    }

    /// Always inlined: at a call site with a literal tag the hot-tag lookup folds to one bit test,
    /// and a cold tag becomes a call; left to the compiler's choice, the cost of every `has_tag` in
    /// a language's lint flips with unrelated code growth elsewhere in the crate.
    #[inline(always)]
    pub fn has_tag(&self, kind: SyntaxKind, tag: &str) -> bool {
        if let Some(bit) = hot_index(tag) {
            return self.flags_of(kind) & (1 << bit) != 0;
        }
        self.has_cold_tag(kind, tag)
    }

    #[inline(never)]
    fn has_cold_tag(&self, kind: SyntaxKind, tag: &str) -> bool {
        self.def(kind).is_some_and(|d| d.has_tag(tag))
    }

    #[inline]
    fn flags_of(&self, kind: SyntaxKind) -> u32 {
        if kind.lang() != self.language_id {
            return 0;
        }
        let list = if kind.is_token() {
            &self.token_flags
        } else {
            &self.node_flags
        };
        list.get(kind.index() as usize).copied().unwrap_or(0)
    }

    /// The text of a comment without its delimiters (`//`, or `/*` and `*/`), trimmed.
    pub fn comment_body<'a>(&self, text: &'a str) -> &'a str {
        let body = match (self.comments.line.as_deref(), &self.comments.block) {
            (Some(prefix), _) if text.starts_with(prefix) => &text[prefix.len()..],
            (_, Some((open, close))) => text
                .strip_prefix(open.as_str())
                .map(|t| t.strip_suffix(close.as_str()).unwrap_or(t))
                .unwrap_or(text),
            _ => text,
        };
        body.trim()
    }

    #[inline]
    /// Is any node kind trivia (a doc comment that is a node)?
    pub fn has_trivia_nodes(&self) -> bool {
        self.trivia_nodes
    }

    /// The trivia tokens (of the first 64) as a bit set, by token index; codegen writes it as
    /// `kind::TRIVIA_MASK` when every trivia token fits.
    #[inline]
    pub fn trivia_mask(&self) -> u64 {
        self.trivia_mask
    }

    #[inline]
    pub fn is_trivia(&self, kind: SyntaxKind) -> bool {
        self.flags_of(kind) & TRIVIA != 0
    }

    /// All kinds (tokens first, then nodes) carrying `tag`, in id order.
    pub fn kinds_with_tag<'a>(&'a self, tag: &'a str) -> impl Iterator<Item = &'a KindDef> {
        self.tokens
            .iter()
            .chain(&self.nodes)
            .filter(move |d| d.has_tag(tag))
    }

    pub fn name(&self, kind: SyntaxKind) -> &str {
        if kind == SyntaxKind::ERROR {
            return "ERROR";
        }
        self.def(kind).map_or("?", |d| d.name.as_str())
    }
}

#[cfg(test)]
mod hot_tests {
    #[test]
    fn hot_index_matches_the_table() {
        for (i, t) in super::HOT_TAGS.iter().enumerate() {
            assert_eq!(super::hot_index(t), Some(i));
        }
    }
}
