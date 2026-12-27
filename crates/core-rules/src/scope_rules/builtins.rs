//! `redefines-builtin`: a declaration named like an identifier the language predeclares (the
//! `globals` of the language: Go `len`, `string`, `nil`; Python `list`, `id`). Options: `allow`
//! (names that may be declared), `kinds` (what is checked, as in `shadowed-variable`; empty: all)
//! `except_parents` (grammar kinds whose direct declarations are left out: a Go receiver),
//! `except_scopes` (grammar kinds of scopes whose own names are left out: a Python class body) and
//! `assigned_by` (grammar kinds of statements whose left side names are checked too: a Go
//! assignment `len = 1`).
//!
//! concept: redefines-builtin
//! what: A declaration whose name is one the language predeclares.
//! rules: redefines-builtin-id
//! reads: rule:redefines-builtin-id

use super::cx::Cx;
use super::shadowed::of_kind;
use core_syntax::TextRange;

pub(super) struct Opts<'a> {
    pub allow: Vec<&'a str>,
    pub kinds: Vec<&'a str>,
    pub except_parents: Vec<&'a str>,
    pub except_scopes: Vec<&'a str>,
    pub assigned_by: Vec<&'a str>,
}

pub(super) fn run(cx: &Cx, o: &Opts) -> Vec<(TextRange, String)> {
    let mut hits = Vec::new();
    for id in cx.m.symbol_ids() {
        let s = cx.m.symbol(id);
        if o.allow.contains(&&*s.name) || !cx.lang.is_global(&s.name, cx.file.path) {
            continue;
        }
        // the scope's own names (a class body's attributes) are left out
        if o.except_scopes
            .contains(&cx.file.grammar.name(cx.m.scope(s.scope).kind))
        {
            continue;
        }
        for d in &s.decls {
            let left_out = cx
                .decl_node(d)
                .parent()
                .is_some_and(|p| o.except_parents.contains(&cx.file.grammar.name(p.kind())));
            // a parameter of an overload signature repeats the implementation's
            let overload = d.flags.contains(core_semantics::scopes::Flags::PARAMETER)
                && cx
                    .decl_node(d)
                    .ancestors()
                    .find(|a| cx.is_function(a))
                    .is_some_and(|f| super::ordered::is_overloaded(cx, &f));
            if of_kind(d.flags, &o.kinds) && !left_out && !overload {
                hits.push((d.name, s.name.to_string()));
            }
        }
    }
    for (name, range) in &cx.m.assigned {
        if cx.lang.is_global(name, cx.file.path) {
            hits.push((*range, name.to_string()));
        }
    }
    hits.sort_by_key(|(r, _)| r.start());
    hits.dedup();
    hits
}
