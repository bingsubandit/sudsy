//! Value flow over the syntax tree: which local variables are uninitialized or null on the way to a
//! use, and which pointers hold an allocation result nobody checked. A structured abstract
//! interpreter (statements in order, branches joined, loops run to a fixed point, jumps end a path)
//! over the role tags of the grammar; nothing here names a node kind. The language gives words as
//! data ([`Spec`]): allocator and null names, calls that never return, type words.
//!
//! concept: value-flow
//! what: Per-path facts about locals (initialized, null, unchecked allocation) and the reads and dereferences that break them.
//! tools: cppcheck
//! reads: rule:uninitialized-read, rule:null-dereference, rule:unchecked-allocation

mod expr;
mod macros;
mod state;
mod stmt;

use core_syntax::{Grammar, SyntaxNode, TextRange};
use state::{Fact, St};

/// Reads the text of a macro expansion as function-body statements.
pub type ParseFn<'a> = dyn Fn(&str) -> Option<SyntaxNode> + 'a;
use std::collections::{BTreeSet, HashMap};

/// What a finding says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// A local is read before any assignment on every path to the read.
    Uninitialized,
    /// A pointer that is null on every path is dereferenced.
    NullDereference,
    /// A pointer that holds the result of an allocation function, not compared with null, is dereferenced.
    UncheckedAllocation,
}

/// One finding: the identifier that is read or dereferenced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub kind: Kind,
    pub range: TextRange,
    pub name: String,
}

/// The words of the language the analysis reads.
#[derive(Clone, Debug, Default)]
pub struct Spec {
    /// Calls whose result may be null and is a fresh object (`malloc`).
    pub allocators: Vec<String>,
    /// Names and literals that are the null pointer (`NULL`, `nullptr`, `0`).
    pub null_names: Vec<String>,
    /// Calls that never return (`exit`, `abort`).
    pub noreturn: Vec<String>,
    /// A word in the type of a declaration that leaves its variables out of the analysis (`static`, `extern`).
    pub skip_words: Vec<String>,
    /// Type names (not keywords) of the plain values the analysis follows (`size_t`, `u32`).
    pub known_types: Vec<String>,
    /// Words after which a name is the tag of a type, not a type of its own (`struct`, `union`).
    pub tag_words: Vec<String>,
    /// Node kinds whose children are alternative branches of conditional compilation (`PpGroup`).
    pub alternatives: Vec<String>,
    /// The words that start the default branch of such a group (`else`).
    pub else_words: Vec<String>,
    /// The directive words that stop the build (`error`): no path leaves a branch that has one.
    pub halt_words: Vec<String>,
    /// The directive words that define a macro (`define`); none: macros are not expanded.
    pub define_words: Vec<String>,
    /// Operators whose operand is not evaluated (`sizeof`, `typeof`).
    pub unevaluated: Vec<String>,
    /// Which findings to compute.
    pub kinds: Vec<Kind>,
}

/// Work limit of one function (visited nodes); a function over it has no findings.
const BUDGET: usize = 400_000;

/// Findings of the function `function` (a node with a `body` and `parameters`), in source order.
///
/// `parse` reads the text of a macro's expansion as the statements of a function body (the
/// language's own parser); `None` leaves macro uses unexpanded.
pub fn analyze(
    g: &Grammar,
    function: &SyntaxNode,
    spec: &Spec,
    parse: Option<&ParseFn<'_>>,
) -> Vec<Finding> {
    let Some(body) = g.slot(function, "body").and_then(|b| b.into_node()) else {
        return Vec::new();
    };
    let mut w = Walker {
        g,
        spec,
        names: HashMap::new(),
        ptr: Vec::new(),
        frames: Vec::new(),
        quiet: 0,
        steps: 0,
        seen: BTreeSet::new(),
        named: BTreeSet::new(),
        out: Vec::new(),
        parse,
        root: function
            .ancestors()
            .last()
            .unwrap_or_else(|| function.clone()),
        macros: None,
        fragments: HashMap::new(),
        stack: Vec::new(),
        expansions: 0,
        site: None,
    };
    let mut st: St = Some(Vec::new());
    w.stmt(&body, &mut st);
    if w.steps > BUDGET {
        return Vec::new();
    }
    let mut out = w.out;
    out.sort_by_key(|f| (f.range.start(), f.kind));
    out
}

/// A loop or switch the jumps of its body go to.
struct Frame {
    is_loop: bool,
    breaks: St,
    continues: St,
}

struct Walker<'a> {
    g: &'a Grammar,
    spec: &'a Spec,
    /// Tracked locals by name; the index is the position in a state.
    names: HashMap<String, usize>,
    /// Per tracked local: declared with a pointer.
    ptr: Vec<bool>,
    frames: Vec<Frame>,
    /// Above 0 while a loop body runs to find its fixed point: nothing is reported.
    quiet: u32,
    steps: usize,
    seen: BTreeSet<(u32, Kind)>,
    /// Names already reported as read before a value: one report per name and function.
    named: BTreeSet<String>,
    parse: Option<&'a ParseFn<'a>>,
    root: SyntaxNode,
    macros: Option<std::rc::Rc<macros::Macros>>,
    /// Parsed expansions by their text.
    fragments: HashMap<String, Option<SyntaxNode>>,
    /// The macros being expanded, innermost last.
    stack: Vec<String>,
    expansions: usize,
    /// Inside an expansion: the use of the macro, where its findings are reported.
    site: Option<TextRange>,
    out: Vec<Finding>,
}

impl Walker<'_> {
    fn report(&mut self, kind: Kind, range: TextRange, name: &str) {
        let range = self.site.unwrap_or(range);
        if self.quiet == 0
            && self.spec.kinds.contains(&kind)
            && self.seen.insert((range.start().into(), kind))
            && (kind != Kind::Uninitialized || self.named.insert(name.to_string()))
        {
            self.out.push(Finding {
                kind,
                range,
                name: name.to_string(),
            });
        }
    }

    fn fact(st: &St, var: usize) -> Fact {
        st.as_ref()
            .and_then(|s| s.get(var).copied())
            .unwrap_or(Fact::UNTRACKED)
    }

    fn set(st: &mut St, var: usize, fact: Fact) {
        if let Some(s) = st {
            if s.len() <= var {
                s.resize(var + 1, Fact::UNTRACKED);
            }
            s[var] = fact;
        }
    }
}
