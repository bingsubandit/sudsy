//! Names that must not repeat: [`Repeats`], the first-seen bookkeeping of the rules that report a
//! repeat against its first occurrence, and the `unique-names` family built on it.
//!
//! concept: unique-names
//! what: Names that must not repeat, reported against the first occurrence.
//! tools: eslint no-dupe-class-members, hadolint DL3024, checkmake unique-targets, markdownlint MD024, sqlfluff AL04
//! reads: family:unique-names

use crate::remove_node;
use crate::rule::{Rule, RuleContext, RuleMeta};
use crate::slot_path::{Found, SlotPath, green_children};
use crate::tree::significant_range;
use crate::{Edit, Family, Params};
use core_syntax::{Grammar, SyntaxKind, SyntaxNode, TextRange, code_span_green};
use rowan::GreenNodeData;
use rustc_hash::FxHashMap as HashMap;
use std::borrow::Cow;
use std::collections::HashSet;
use std::collections::hash_map::Entry;
use std::hash::Hash;
use std::sync::OnceLock;

/// The fix of a sibling that repeats an earlier sibling's key: delete it with the blank space
/// before it. `key` reads a sibling node (`None`: not one of the kind compared); no fix for the
/// first of a key.
pub fn delete_repeat(
    node: &SyntaxNode,
    text: &str,
    mine: &str,
    key: impl Fn(&SyntaxNode) -> Option<String>,
) -> Option<Vec<Edit>> {
    let earlier = std::iter::successors(node.prev_sibling(), SyntaxNode::prev_sibling)
        .filter_map(|n| key(&n))
        .any(|k| k == mine);
    earlier.then(|| vec![remove_node::with_blank_before(node, text)])
}

/// The first range of each key.
#[derive(Default)]
pub struct Repeats<K>(HashMap<K, TextRange>);

impl<K: Hash + Eq> Repeats<K> {
    /// Remembers `range` as the first of `key`; a repeat is reported at `range` with `message()`
    /// and the first one as `related`.
    pub fn check(
        &mut self,
        ctx: &mut RuleContext<'_>,
        key: K,
        range: TextRange,
        message: impl FnOnce() -> String,
        related: &str,
    ) {
        self.check_fix(ctx, key, range, message, related, || None);
    }

    /// [`Repeats::check`] whose report of a repeat carries `fix()` (a title and edits).
    pub fn check_fix(
        &mut self,
        ctx: &mut RuleContext<'_>,
        key: K,
        range: TextRange,
        message: impl FnOnce() -> String,
        related: &str,
        fix: impl FnOnce() -> Option<(&'static str, Vec<Edit>)>,
    ) {
        if let Some(first) = self.0.get(&key) {
            let fix = if ctx.meta.fix.is_some() { fix() } else { None };
            ctx.report_fix(range, message(), fix)
                .related(*first, related);
        } else {
            self.0.insert(key, range);
        }
    }
}

impl<K: Hash + Eq + AsRef<str>> Repeats<K> {
    /// [`Repeats::check`] for a name: a name of blanks only (a template expression blanked out of
    /// an embedded document) stands for an unknown name and never repeats; an empty name does.
    pub fn check_name(
        &mut self,
        ctx: &mut RuleContext<'_>,
        key: K,
        range: TextRange,
        message: impl FnOnce() -> String,
        related: &str,
    ) {
        self.check_name_fix(ctx, key, range, message, related, || None);
    }

    /// [`Repeats::check_name`] whose report of a repeat carries `fix()`.
    pub fn check_name_fix(
        &mut self,
        ctx: &mut RuleContext<'_>,
        key: K,
        range: TextRange,
        message: impl FnOnce() -> String,
        related: &str,
        fix: impl FnOnce() -> Option<(&'static str, Vec<Edit>)>,
    ) {
        let name = key.as_ref();
        if name.is_empty() || !name.trim().is_empty() {
            self.check_fix(ctx, key, range, message, related, fix);
        }
    }
}

/// `name_2`, `name_3`, ...: the first of them that `taken` does not hold; it is added to `taken`.
pub fn fresh_name(name: &str, taken: &mut HashSet<String>) -> String {
    let new = (2..)
        .map(|n| format!("{name}_{n}"))
        .find(|c| !taken.contains(c))
        .unwrap_or_default();
    taken.insert(new.clone());
    new
}

/// The key of the item before: [`Adjacent::repeats`] tells whether an item has the same key as the
/// one just before it (a repeat right after, not anywhere earlier).
pub struct Adjacent<K>(Option<K>);

impl<K> Default for Adjacent<K> {
    fn default() -> Self {
        Self(None)
    }
}

impl<K: PartialEq> Adjacent<K> {
    /// Whether `key` equals the key of the previous call; `key` becomes the previous one.
    pub fn repeats(&mut self, key: K) -> bool {
        let same = self.0.as_ref() == Some(&key);
        self.0 = Some(key);
        same
    }
}

pub const FAMILY: Family = Family {
    name: "unique-names",
    build,
};

/// `container`: the grammar tag of the nodes that hold the items; `item`: the tag of the items,
/// whose name (`name`, a [`SlotPath`]; the slot `name` by default) must not repeat among them.
/// `deep` finds the items below the container too, not entering an item or another container.
/// `group`: a second path whose text is part of the key (the same name in another group is not a
/// repeat). `fold: lower` compares without case, `strip` lists characters trimmed off both ends
/// of the name. `reset`: a name that starts with it and one that does not undo each other (a
/// later `!x` after `x` is no repeat of an earlier `!x`). `report: item` reports the item's code,
/// not its name; `lead` is a token kind that, found in the item before its code on the same line, starts the
/// report. `related`: the text of the first occurrence's note. `message` has `{name}`,
/// `{group}` and `{previous}`. `consistent: true` turns the check round: the items of a group
/// (`group` is required) must all have the name of the group's first item (the receiver of the
/// methods of a type); a later one with another name is reported with `{previous}`, the first
/// name. `ignore` is a regular expression of names that are left out (neither compared nor
/// remembered). `branch` is a regular expression of the text of a child (a stray
/// line such as a template `{% else %}`): it starts the other branch of a conditional, so the names
/// of the branch before it are forgotten. `rename: true` (with a `fix-kind`) gives a report of a
/// name its fix: the repeat is renamed `name_2` (the first free number, among the names seen so
/// far); not with `report: item`.
struct UniqueNames {
    meta: &'static RuleMeta,
    message: String,
    tags: [&'static str; 1],
    item: String,
    /// What the grammar says of each node kind, read at the first check.
    kinds: OnceLock<KindFlags>,
    deep: bool,
    name: SlotPath,
    group: Option<SlotPath>,
    /// The name and group paths start with the same label: one descent for both.
    shared_start: bool,
    lower: bool,
    strip: Vec<char>,
    reset: Option<String>,
    report_item: bool,
    lead: Option<String>,
    related: Option<String>,
    consistent: bool,
    rename: bool,
    ignore: Option<String>,
    ignored: crate::RegexCache,
    branch: Option<String>,
    branches: crate::RegexCache,
}

fn build(meta: &'static RuleMeta, mut p: Params) -> Result<Box<dyn Rule>, String> {
    let name = SlotPath::parse(&p.optional("name").unwrap_or_else(|| "name".into()))?;
    let group = p
        .optional("group")
        .map(|g| SlotPath::parse(&g))
        .transpose()?;
    let rule = UniqueNames {
        meta,
        shared_start: group.as_ref().is_some_and(|g| name.shares_start(g)),
        message: p.text("message")?,
        tags: [Box::leak(p.text("container")?.into_boxed_str())],
        item: p.text("item")?,
        kinds: OnceLock::new(),
        deep: p.flag("deep")?,
        name,
        group,
        lower: p.choice("fold", false, &[("none", false), ("lower", true)])?,
        strip: p.optional("strip").unwrap_or_default().chars().collect(),
        reset: p.optional("reset"),
        report_item: p.choice("report", false, &[("name", false), ("item", true)])?,
        lead: p.optional("lead"),
        related: p.optional("related"),
        consistent: p.flag("consistent")?,
        rename: p.flag("rename")?,
        ignore: p.optional("ignore"),
        ignored: crate::RegexCache::default(),
        branch: p.optional("branch"),
        branches: crate::RegexCache::default(),
    };
    if rule.consistent && rule.group.is_none() {
        return Err("`consistent` needs a `group`".into());
    }
    if rule.rename && (meta.fix.is_none() || rule.report_item) {
        return Err("`rename` needs a `fix-kind` and goes without `report: item`".into());
    }
    p.done()?;
    Ok(Box::new(rule))
}

/// Per node kind (by kind index): carries the item tag, carries the container tag, and its name
/// path finds something in it (a kind without the label of the path never has a name).
struct KindFlags {
    lang: core_syntax::LanguageId,
    flags: Vec<u8>,
}

const ITEM: u8 = 1;
const CONTAINER: u8 = 2;

impl UniqueNames {
    fn flags(&self, grammar: &Grammar, kind: SyntaxKind) -> u8 {
        let table = self.kinds.get_or_init(|| KindFlags {
            lang: grammar.root().lang(),
            flags: grammar
                .nodes()
                .iter()
                .map(|d| {
                    let item = grammar.nodes_with_tag(&self.item).contains(&d.kind);
                    (u8::from(item) * ITEM)
                        | (u8::from(grammar.has_tag(d.kind, self.tags[0])) * CONTAINER)
                })
                .collect(),
        });
        if kind.lang() != table.lang {
            return 0;
        }
        table.flags.get(kind.index() as usize).copied().unwrap_or(0)
    }

    fn is_item(&self, grammar: &Grammar, kind: SyntaxKind) -> bool {
        self.flags(grammar, kind) & ITEM != 0
    }

    /// Calls `f` with the items below `node`: its children, and with `deep` what is below those
    /// that are neither items nor containers.
    fn each(&self, node: &SyntaxNode, grammar: &Grammar, f: &mut dyn FnMut(&SyntaxNode)) {
        for child in node.children() {
            if self.is_item(grammar, child.kind()) {
                f(&child);
            } else if self.deep && !grammar.has_tag(child.kind(), self.tags[0]) {
                self.each(&child, grammar, f);
            }
        }
    }
}

impl Rule for UniqueNames {
    fn meta(&self) -> &'static RuleMeta {
        self.meta
    }

    fn bodies(&self) -> bool {
        false
    }

    fn tags(&self) -> &[&'static str] {
        &self.tags
    }

    fn check(&self, node: &SyntaxNode, ctx: &mut RuleContext<'_>) {
        let grammar = ctx.file.grammar;
        if let Some(branch) = &self.branch {
            let text = ctx.file.text;
            let mut seen: Seen<'_> = HashMap::default();
            for child in node.children() {
                if self.branches.is_match(branch, &text[child.text_range()]) {
                    seen.clear();
                } else if self.is_item(grammar, child.kind()) {
                    self.visit(&child, ctx, &mut seen);
                }
            }
            return;
        }
        if !self.deep && !self.report_item && self.lead.is_none() {
            return self.check_green(node, ctx);
        }
        if self.lead.is_none() {
            return self.check_deep_green(node, ctx);
        }
        // Most containers hold fewer than two items: the first waits until a second one shows
        // that the container has a name worth reading.
        let mut seen: Seen<'_> = HashMap::default();
        let mut first: Option<SyntaxNode> = None;
        let mut count = 0;
        self.each(node, grammar, &mut |item| {
            count += 1;
            if count == 1 {
                first = Some(item.clone());
                return;
            }
            if let Some(f) = first.take() {
                self.visit(&f, ctx, &mut seen);
            }
            self.visit(item, ctx, &mut seen);
        });
    }
}

type Seen<'t> = HashMap<(Cow<'t, str>, Cow<'t, str>), (TextRange, bool, Cow<'t, str>)>;

impl UniqueNames {
    /// [`UniqueNames::each`] on the green tree: the item nodes below `green` (at `start`) with
    /// their start offsets.
    fn each_green<'g>(
        &self,
        grammar: &Grammar,
        green: &'g GreenNodeData,
        start: u32,
        out: &mut dyn FnMut(u32, &'g GreenNodeData),
    ) {
        for (at, child) in green_children(green, start) {
            let rowan::NodeOrToken::Node(child) = child else {
                continue;
            };
            let flags = self.flags(grammar, SyntaxKind(child.kind().0));
            if flags & ITEM != 0 {
                // An item that cannot have a name takes no part in the count.
                if !self
                    .name
                    .finds_nothing_in(grammar, SyntaxKind(child.kind().0))
                {
                    out(at, child);
                }
            } else if self.deep && flags & CONTAINER == 0 {
                self.each_green(grammar, child, at, out);
            }
        }
    }

    /// [`Rule::check`] on the green tree, no red node per item (one for an item whose name cannot
    /// be read there).
    fn check_deep_green(&self, node: &SyntaxNode, ctx: &mut RuleContext<'_>) {
        let grammar = ctx.file.grammar;
        let green = node.green();
        let start = u32::from(node.text_range().start());
        // The first item waits until a second one shows that the container has a name worth reading.
        let mut seen: Seen<'_> = HashMap::default();
        let mut first = None;
        let mut count = 0;
        self.each_green(grammar, &green, start, &mut |at, item| {
            count += 1;
            if count == 1 {
                first = Some((at, item));
                return;
            }
            if let Some((at, item)) = first.take() {
                self.green_note(node, ctx, &mut seen, at, item);
            }
            self.green_note(node, ctx, &mut seen, at, item);
        });
    }

    /// Notes the item `item` at `at` below `node`, read from the green tree.
    fn green_note<'t>(
        &self,
        node: &SyntaxNode,
        ctx: &mut RuleContext<'t>,
        seen: &mut Seen<'t>,
        at: u32,
        item: &GreenNodeData,
    ) {
        let grammar = ctx.file.grammar;
        match self.read_green(grammar, ctx.file.text, item, at) {
            Some(Some((found, group))) => {
                let range = self.report_item.then(|| {
                    let start = rowan::TextSize::from(at);
                    code_span_green(item, start, grammar)
                        .unwrap_or_else(|| TextRange::at(start, item.text_len()))
                });
                self.note(ctx, seen, found, group, range, None);
            }
            Some(None) => {}
            None => {
                let kind = SyntaxKind(item.kind().0);
                let red = node.descendants().find(|n| {
                    n.kind() == kind
                        && u32::from(n.text_range().start()) == at
                        && n.text_range().len() == item.text_len()
                });
                if let Some(red) = red {
                    self.visit(&red, ctx, seen);
                }
            }
        }
    }

    /// [`Rule::check`] for the rules that read names from the green tree where the paths allow
    /// it: no red node per child. The first item waits until a second one shows that the
    /// container has a name worth reading.
    fn check_green(&self, node: &SyntaxNode, ctx: &mut RuleContext<'_>) {
        let grammar = ctx.file.grammar;
        let green = node.green();
        let start = u32::from(node.text_range().start());
        let mut seen: Seen<'_> = HashMap::default();
        let mut first = None;
        let mut index = 0;
        for (at, child) in green_children(&green, start) {
            let rowan::NodeOrToken::Node(child) = child else {
                continue;
            };
            if !self.is_item(grammar, SyntaxKind(child.kind().0)) {
                continue;
            }
            index += 1;
            if index == 1 {
                first = Some((at, child));
                continue;
            }
            if let Some((at, child)) = first.take() {
                self.green_item(node, ctx, &mut seen, at, child, 1);
            }
            self.green_item(node, ctx, &mut seen, at, child, index);
        }
    }

    /// The name (and group) of the item `child` at `at`, read from the green tree: `None` when the
    /// paths cannot be read there, `Some(None)` when the item has no name.
    #[allow(clippy::type_complexity)]
    fn read_green<'t>(
        &self,
        grammar: &Grammar,
        text: &'t str,
        child: &GreenNodeData,
        at: u32,
    ) -> Option<Option<(Found<'t>, Option<Found<'t>>)>> {
        match &self.group {
            Some(g) if self.shared_start => self.name.find_green_with(g, grammar, child, at, text),
            Some(g) => self
                .name
                .find_green(grammar, child, at, text)
                .and_then(|n| {
                    let group = g.find_green(grammar, child, at, text)?;
                    Some(n.map(|n| (n, group)))
                }),
            None => self
                .name
                .find_green(grammar, child, at, text)
                .map(|n| n.map(|n| (n, None))),
        }
    }

    /// The `index`th item (from 1) of `node`, at `at` in the file.
    fn green_item<'t>(
        &self,
        node: &SyntaxNode,
        ctx: &mut RuleContext<'t>,
        seen: &mut Seen<'t>,
        at: u32,
        child: &GreenNodeData,
        index: usize,
    ) {
        let grammar = ctx.file.grammar;
        let read = self.read_green(grammar, ctx.file.text, child, at);
        match read {
            Some(Some((found, group))) => self.note(ctx, seen, found, group, None, None),
            Some(None) => {}
            None => {
                let item = node
                    .children()
                    .filter(|c| self.is_item(grammar, c.kind()))
                    .nth(index - 1);
                if let Some(item) = item {
                    self.visit(&item, ctx, seen);
                }
            }
        }
    }

    /// One item read from the red tree.
    fn visit<'t>(&self, item: &SyntaxNode, ctx: &mut RuleContext<'t>, seen: &mut Seen<'t>) {
        let grammar = ctx.file.grammar;
        let text = ctx.file.text;
        let at = u32::from(item.text_range().start());
        match self.read_green(grammar, text, &item.green(), at) {
            Some(Some((found, group))) => {
                return self.note(
                    ctx,
                    seen,
                    found,
                    group,
                    self.report_item.then(|| significant_range(item, grammar)),
                    Some(item),
                );
            }
            Some(None) => return,
            None => {}
        }
        let Some(found) = self.name.find(grammar, item, text) else {
            return;
        };
        let group = self
            .group
            .as_ref()
            .and_then(|g| g.find(grammar, item, text));
        self.note(
            ctx,
            seen,
            found,
            group,
            self.report_item.then(|| significant_range(item, grammar)),
            Some(item),
        );
    }

    /// Notes one name: reports it when an earlier item had it. `item` is needed for `report: item`
    /// and `lead`.
    fn note<'t>(
        &self,
        ctx: &mut RuleContext<'t>,
        seen: &mut Seen<'t>,
        found: Found<'t>,
        group: Option<Found<'t>>,
        item_range: Option<TextRange>,
        item: Option<&SyntaxNode>,
    ) {
        let grammar = ctx.file.grammar;
        let text = ctx.file.text;
        let name: Cow<'_, str> = match found.text {
            Cow::Borrowed(s) => Cow::Borrowed(s.trim_matches(self.strip.as_slice())),
            Cow::Owned(s) => Cow::Owned(s.trim_matches(self.strip.as_slice()).to_string()),
        };
        let group = group.map_or(Cow::Borrowed(""), |g| g.text);
        // Names with no upper case letter are their own key.
        let key = if self.lower && name.bytes().any(|b| b.is_ascii_uppercase() || b >= 0x80) {
            Cow::Owned(name.to_lowercase())
        } else {
            name.clone()
        };
        let mut range = found.range;
        if let Some(item_range) = item_range {
            range = item_range;
        }
        if let Some(item) = item {
            let lead = self.lead.as_deref().and_then(|k| grammar.kind_by_name(k));
            if let Some(kind) = lead
                && let Some(t) = item
                    .descendants_with_tokens()
                    .filter_map(|e| e.into_token())
                    .find(|t| t.kind() == kind)
                && t.text_range().start() < range.start()
                && !text[t.text_range().end().into()..range.start().into()].contains('\n')
            {
                range = TextRange::new(t.text_range().start(), range.end());
            }
        }
        if (self.ignore.as_deref()).is_some_and(|re| self.ignored.is_match(re, &name)) {
            return;
        }
        if self.consistent {
            match seen.entry((group, Cow::Borrowed(""))) {
                Entry::Occupied(e) if e.get().2 != name => {
                    let message = fill(&self.message, &name, &e.key().0, &e.get().2);
                    ctx.report(range, message);
                }
                Entry::Occupied(_) => {}
                Entry::Vacant(e) => {
                    e.insert((range, false, name));
                }
            }
            return;
        }
        let negated = self
            .reset
            .as_ref()
            .is_some_and(|r| name.starts_with(r.as_str()));
        if self.reset.is_some() {
            seen.retain(|_, (_, n, _)| *n == negated);
        }
        match seen.entry((group, key)) {
            Entry::Occupied(e) => {
                let message = fill(&self.message, &name, &e.key().0, "");
                let first = e.get().0;
                let group = e.key().0.clone();
                let fix = self.rename.then(|| {
                    let mut taken: HashSet<String> = seen
                        .keys()
                        .filter(|k| k.0 == group)
                        .map(|k| k.1.to_string())
                        .collect();
                    let new = fresh_name(&name, &mut taken);
                    ("Rename the repeated name", vec![Edit::replace(range, new)])
                });
                let d = ctx.report_fix(range, message, fix);
                if let Some(related) = &self.related {
                    d.related(first, related);
                }
            }
            Entry::Vacant(e) => {
                e.insert((range, negated, Cow::Borrowed("")));
            }
        }
    }
}

/// `template` with `{name}`, `{group}` and `{previous}` filled in: one allocation.
fn fill(template: &str, name: &str, group: &str, previous: &str) -> String {
    let mut out = String::with_capacity(template.len() + name.len() + group.len());
    let mut rest = template;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if let Some(r) = rest.strip_prefix("{name}") {
            out.push_str(name);
            rest = r;
        } else if let Some(r) = rest.strip_prefix("{group}") {
            out.push_str(group);
            rest = r;
        } else if let Some(r) = rest.strip_prefix("{previous}") {
            out.push_str(previous);
            rest = r;
        } else {
            out.push('{');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}
