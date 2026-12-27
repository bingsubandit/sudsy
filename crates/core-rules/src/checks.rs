//! Shared parts of the `check` family of a language: a rule that runs one function of a table on
//! the nodes of given kinds (`params: { check: <name> }`; `{name}` in the message is what the
//! function passes to [`NodeCheck::hit`]), and the cache of a per-file analysis that several
//! checks read (a scope model, the findings of one walk).
//!
//! concept: check-family
//! what: A rule family that runs one function of a language table on nodes of given kinds.
//! tools: none (plumbing of Rust checks)
//! reads: family:check

use crate::sentinel_default::SentinelFix;
use crate::text_fix::{InsertFix, TextFix};
use crate::tree::significant_range;
use crate::{Diagnostic, Edit, FileContext, Params, Rule, RuleContext, RuleMeta};
use core_syntax::{SyntaxKind, SyntaxNode, TextRange, TextSize};
use std::cell::RefCell;
use std::rc::Rc;

/// The function of one check.
pub type Run = fn(&NodeCheck, &SyntaxNode, &mut RuleContext<'_>);

/// A row of a language's table: the check's name, the node kinds it runs on, its function.
pub type Entry = (&'static str, &'static [SyntaxKind], Run);

pub struct NodeCheck {
    pub meta: &'static RuleMeta,
    pub message: String,
    kinds: &'static [SyntaxKind],
    run: Run,
    whole_file: bool,
    /// Param `needs`: the file's text holds one of these words, or the check is skipped.
    needs: Vec<String>,
    fix: Option<TextFix>,
    /// `fix-statement`: the fix deletes the statement the report covers.
    delete_statement: bool,
    /// `fix-sentinel` and `fix-guard`: [`NodeCheck::hit_default`] carries the fix of [`SentinelFix`].
    sentinel: Option<SentinelFix>,
    /// `fix-insert`: the fix inserts a text at the start of the reported range.
    insert: Option<InsertFix>,
}

/// The `build` of a `check` family over `table`; the rule's remaining param is `message`.
pub fn build(
    table: &'static [Entry],
    meta: &'static RuleMeta,
    mut p: Params,
) -> Result<Box<dyn Rule>, String> {
    let name = p.text("check")?;
    let Some((_, kinds, run)) = table.iter().find(|(n, ..)| *n == name) else {
        return Err(format!("param `check`: unknown check `{name}`"));
    };
    let rule = NodeCheck {
        meta,
        message: p.text("message")?,
        kinds,
        run: *run,
        whole_file: p.flag("whole-file")?,
        needs: p.optional("needs").map_or_else(Vec::new, |n| {
            n.split(',').map(|w| w.trim().to_string()).collect()
        }),
        fix: TextFix::read_for(&mut p, meta)?,
        delete_statement: p.flag("fix-statement")?,
        sentinel: SentinelFix::read_for(&mut p, meta)?,
        insert: InsertFix::read_for(&mut p, meta)?,
    };
    if rule.delete_statement && meta.fix.is_none() {
        return Err("`fix-statement` needs a `fix-kind`".into());
    }
    p.done()?;
    Ok(Box::new(rule))
}

impl Rule for NodeCheck {
    fn meta(&self) -> &'static RuleMeta {
        self.meta
    }

    fn bodies(&self) -> bool {
        false
    }

    fn whole_file(&self) -> bool {
        self.whole_file
    }

    fn applies_to_text(&self, text: &str) -> bool {
        self.needs.is_empty() || self.needs.iter().any(|w| text.contains(w.as_str()))
    }

    fn kinds(&self) -> &[SyntaxKind] {
        self.kinds
    }

    fn check(&self, node: &SyntaxNode, ctx: &mut RuleContext<'_>) {
        (self.run)(self, node, ctx);
    }
}

/// Whether the text holds a heredoc opener (`<<~TEXT`, `<<-'EOS'`, `<<ID`): its body lies after
/// the end of the line, so an edit that moves the line end across it changes the code.
fn has_heredoc_opener(text: &str) -> bool {
    text.match_indices("<<").any(|(i, _)| {
        let rest = text[i + 2..].trim_start_matches(['~', '-']);
        rest.starts_with(|c: char| c == '\'' || c == '"' || c == '_' || c.is_alphabetic())
    })
}

impl NodeCheck {
    /// Reports at `range` with the fix `(title, edits)` of the kind the rule's `fix-kind` names.
    pub fn hit_edits<'a>(
        &self,
        ctx: &'a mut RuleContext<'_>,
        range: TextRange,
        name: &str,
        fix: Option<(&str, Vec<Edit>)>,
    ) -> &'a mut Diagnostic {
        ctx.report_fix(range, self.message.replace("{name}", name), fix)
    }

    /// Reports at `range` with the fix that puts parentheses around the arguments of a command
    /// call: the blanks between `head_end` (the end of the method name) and `args` become `(` and
    /// `)` follows the arguments. No fix when something but blanks lies between them.
    pub fn hit_parenthesize<'a>(
        &self,
        ctx: &'a mut RuleContext<'_>,
        range: TextRange,
        name: &str,
        head_end: TextSize,
        args: TextRange,
    ) -> &'a mut Diagnostic {
        let gap = (head_end <= args.start()).then(|| TextRange::new(head_end, args.start()));
        let fix = gap
            .filter(|g| {
                let blanks = &ctx.file.text[*g];
                !blanks.is_empty()
                    && blanks.chars().all(|c| c == ' ' || c == '\t')
                    && !has_heredoc_opener(&ctx.file.text[range])
            })
            .map(|g| {
                (
                    "Add parentheses",
                    vec![Edit::replace(g, "("), Edit::insert(args.end(), ")")],
                )
            });
        self.hit_edits(ctx, range, name, fix)
    }

    /// Reports at `range`; the message's `{name}` is `name`. A rule with `fix-regex` and `fix`
    /// params carries the fix of [`TextFix`] when the text of `range` matches.
    pub fn hit<'a>(
        &self,
        ctx: &'a mut RuleContext<'_>,
        range: TextRange,
        name: &str,
    ) -> &'a mut Diagnostic {
        let message = self.message.replace("{name}", name);
        if self.delete_statement {
            let file = ctx.file;
            let edits = crate::remove_node::statement_at(file.root, range, file.grammar, file.text)
                .or_else(|| crate::remove_node::item_at(file.root, range, file.grammar, file.text));
            return ctx.report_fix(range, message, edits.map(|e| ("Delete the statement", e)));
        }
        if self.insert.is_some() {
            return InsertFix::report(
                self.insert.as_ref(),
                Some(range.start()),
                ctx,
                range,
                message,
            );
        }
        TextFix::report(self.fix.as_ref(), ctx, range, message)
    }

    /// Reports each statement of `hits` (range, name) of a body of `body_len` statements; when
    /// they are all of the body, the last one has no fix, so the fixes that delete them leave a
    /// statement.
    pub fn hit_removals(
        &self,
        ctx: &mut RuleContext<'_>,
        hits: &[(TextRange, &str)],
        body_len: usize,
    ) {
        for (i, (range, name)) in hits.iter().enumerate() {
            if hits.len() == body_len && i + 1 == hits.len() {
                self.hit_edits(ctx, *range, name, None);
            } else {
                self.hit(ctx, *range, name);
            }
        }
    }

    /// Reports the statement `node` when an earlier sibling `blocks(index, sibling)` it, and a rule
    /// with a `fix-kind` moves it before the first such sibling
    /// ([`crate::remove_node::move_before`]). Returns whether it was reported.
    pub fn hit_blocked(
        &self,
        ctx: &mut RuleContext<'_>,
        node: &SyntaxNode,
        name: &str,
        blocks: impl Fn(usize, &SyntaxNode) -> bool,
    ) -> bool {
        let Some(parent) = node.parent() else {
            return false;
        };
        let Some(target) = parent
            .children()
            .take_while(|s| s != node)
            .enumerate()
            .find(|(i, s)| blocks(*i, s))
            .map(|(_, s)| s)
        else {
            return false;
        };
        let file = ctx.file;
        let range = crate::tree::significant_range(node, file.grammar);
        let edits = self
            .meta
            .fix
            .and_then(|_| crate::remove_node::move_before(node, &target, file.grammar, file.text));
        let message = self.message.replace("{name}", name);
        ctx.report_fix(range, message, edits.map(|e| ("Move it up", e)));
        true
    }

    /// Reports at `range` a default of a parameter `name` of `function`; a rule with the
    /// `fix-sentinel` params fixes it when `range` is the whole default.
    pub fn hit_default<'a>(
        &self,
        ctx: &'a mut RuleContext<'_>,
        function: &SyntaxNode,
        name: &str,
        default: &SyntaxNode,
        range: TextRange,
        message_name: &str,
    ) -> &'a mut Diagnostic {
        let message = self.message.replace("{name}", message_name);
        let file = ctx.file;
        let edits = self
            .sentinel
            .as_ref()
            .filter(|_| range == significant_range(default, file.grammar))
            .and_then(|s| {
                s.edits(function, name, default, file.grammar, file.text)
                    .map(|e| (s.title.clone(), e))
            });
        ctx.report_fix(range, message, edits)
    }

    /// Reports one item of a list at `item` (its range, when the item has one), else at the
    /// significant range of `node`, the whole list.
    pub fn hit_item<'a>(
        &self,
        ctx: &'a mut RuleContext<'_>,
        item: Option<TextRange>,
        node: &SyntaxNode,
        name: &str,
    ) -> &'a mut Diagnostic {
        let range = item.unwrap_or_else(|| significant_range(node, ctx.file.grammar));
        self.hit(ctx, range, name)
    }
}

/// The last analysis of a file, kept for the rules that run on the same tree after it. Declare
/// it in a `thread_local!`; a request for another tree computes and replaces it.
pub struct FileCache<T>(RefCell<Option<(SyntaxNode, Rc<T>)>>);

impl<T> FileCache<T> {
    pub const fn new() -> Self {
        FileCache(RefCell::new(None))
    }

    /// The analysis of `file`, from `build` when the cache holds another tree's.
    pub fn get(&self, file: &FileContext<'_>, build: impl FnOnce() -> T) -> Rc<T> {
        let mut slot = self.0.borrow_mut();
        if let Some((root, value)) = &*slot
            && root == file.root
        {
            return value.clone();
        }
        let value = Rc::new(build());
        *slot = Some((file.root.clone(), value.clone()));
        value
    }
}

impl<T> Default for FileCache<T> {
    fn default() -> Self {
        Self::new()
    }
}
