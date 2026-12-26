//! `uninitialized-read`, `null-dereference` and `unchecked-allocation`: the value-flow family. One
//! analysis per function (`core_flow::analyze_values`) over the role tags of the grammar; the words
//! it needs (allocator and null names, calls that never return, type words) are the values of the
//! language's `rule value-flow` row, which is also what lists the family for the language.
//!
//! concept: value-flow-rules
//! what: Value-flow family: a local read before it is assigned, a null pointer dereferenced, an allocation used unchecked.
//! rules: uninitialized-read, null-dereference, unchecked-allocation
//! reads: rule:value-flow

use crate::rule::RuleContext;
use crate::{Rule, rule};
use core_flow::{ValueKind, ValueSpec, analyze_values};
use core_syntax::{Grammar, SyntaxNode};

/// Does the language's grammar have the `rule value-flow` row?
pub fn applies(g: &Grammar) -> bool {
    g.rule_row("value-flow").is_some()
}

fn spec(g: &Grammar, kind: ValueKind) -> ValueSpec {
    let mut spec = ValueSpec {
        kinds: vec![kind],
        ..ValueSpec::default()
    };
    for (name, values) in g.rule_row("value-flow").map_or(&[][..], |r| &r.options[..]) {
        let list = match name.as_str() {
            "allocators" => &mut spec.allocators,
            "null_names" => &mut spec.null_names,
            "noreturn" => &mut spec.noreturn,
            "skip_words" => &mut spec.skip_words,
            "known_types" => &mut spec.known_types,
            "tag_words" => &mut spec.tag_words,
            "unevaluated" => &mut spec.unevaluated,
            "defines" => &mut spec.define_words,
            "halts" => &mut spec.halt_words,
            "alternatives" => &mut spec.alternatives,
            "else_words" => &mut spec.else_words,
            _ => continue,
        };
        list.extend(values.iter().cloned());
    }
    spec
}

fn check(node: &SyntaxNode, ctx: &mut RuleContext<'_>, kind: ValueKind, message: &str) {
    let file = ctx.file;
    let hooks = file.hooks;
    let parse = |code: &str| hooks.parse_fragment(code);
    for f in analyze_values(file.grammar, node, &spec(file.grammar, kind), Some(&parse)) {
        ctx.report(f.range, message.replace("{name}", &f.name));
    }
}

rule! {
    pub UninitializedRead {
        id: "uninitialized-read",
        category: Correctness,
        default: Off,
        description: "Reports a local variable that is read where no assignment reaches it on any path (`int n; return n;`). \
              Variables of class types, `static` ones and names passed on by address are left out.",
        why: "The value of a variable that was never assigned is whatever the stack held, and reading it is \
              undefined behaviour in C and C++.\n\
              To fix, give the variable a value where it is declared.",
        example: "int f(void) { int n; return n; }   // n is reported",
        tags: &["function"],
    }

    fn check(&self, node: &SyntaxNode, ctx: &mut RuleContext<'_>) {
        check(node, ctx, ValueKind::Uninitialized, "`{name}` is read before it is assigned");
    }
}

rule! {
    pub NullDereference {
        id: "null-dereference",
        category: Correctness,
        default: Off,
        description: "Reports a pointer that is null on every path to its use and is dereferenced there (`p = NULL; *p`, \
              or `if (!p) { p->x; }`).",
        why: "Dereferencing a null pointer is undefined behaviour and usually a crash.\n\
              To fix, check the pointer before the use, or do not assign null where the use follows.",
        example: "void f(void) { int *p = NULL; *p = 1; }   // p is reported",
        tags: &["function"],
    }

    fn check(&self, node: &SyntaxNode, ctx: &mut RuleContext<'_>) {
        check(node, ctx, ValueKind::NullDereference, "`{name}` is null here");
    }
}

rule! {
    pub UncheckedAllocation {
        id: "unchecked-allocation",
        category: Correctness,
        default: Off,
        description: "Reports a pointer that holds the result of an allocation function (`malloc`, `calloc`, ...) and is \
              dereferenced before it was compared with null.",
        why: "An allocation fails by returning null; using the result unchecked turns an out-of-memory condition into \
              undefined behaviour.\n\
              To fix, compare the result with null and handle the failure before the first use.",
        example: "void f(void) { int *p = malloc(4); *p = 1; }   // p is reported",
        tags: &["function"],
    }

    fn check(&self, node: &SyntaxNode, ctx: &mut RuleContext<'_>) {
        check(node, ctx, ValueKind::UncheckedAllocation, "`{name}` may be null: the allocation is not checked");
    }
}

/// The rules of the family.
pub static RULES: [&dyn Rule; 3] = [&UninitializedRead, &NullDereference, &UncheckedAllocation];
