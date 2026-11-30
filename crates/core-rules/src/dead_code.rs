//! The `dead-code` family: code written after a statement that always leaves the block. Params:
//! `containers` (kind names of the nodes whose children are statements) and `jumps` (kind names
//! of the statement nodes that end the flow: `return`, `throw`, `break`, `continue`).
//!
//! The first element after a jump that is not trivia, a `;` or a closing bracket is reported, once
//! per container and jump: the code after it is dead too, and one report covers the run.
//!
//! concept: dead-code-after-jump
//! what: Reports a statement that follows a return, throw, break or continue in the same block.
//! tools: CodeNarc DeadCode
//! reads: rule:no-dead-code

use crate::{Family, FileContext, Params, Rule, RuleContext, RuleMeta};
use core_syntax::SyntaxKind;
use rowan::NodeOrToken;

pub const FAMILY: Family = Family {
    name: "dead-code",
    build,
};

struct DeadCode {
    meta: &'static RuleMeta,
    message: String,
    containers: Vec<String>,
    jumps: Vec<String>,
}

fn build(meta: &'static RuleMeta, mut p: Params) -> Result<Box<dyn Rule>, String> {
    let (message, containers, jumps) =
        (p.text("message")?, p.list("containers")?, p.list("jumps")?);
    p.done()?;
    Ok(Box::new(DeadCode {
        meta,
        message,
        containers,
        jumps,
    }))
}

impl Rule for DeadCode {
    fn meta(&self) -> &'static RuleMeta {
        self.meta
    }

    fn check_file(&self, file: &FileContext<'_>, ctx: &mut RuleContext<'_>) {
        let g = file.grammar;
        let named = |k: SyntaxKind, list: &[String]| list.iter().any(|n| n == g.name(k));
        for node in file.root.descendants() {
            if !named(node.kind(), &self.containers) {
                continue;
            }
            let mut jumped = false;
            for child in node.children_with_tokens() {
                match child {
                    NodeOrToken::Node(n) if jumped => {
                        ctx.report(crate::tree::significant_range(&n, g), self.message.clone());
                        break;
                    }
                    NodeOrToken::Node(n) => jumped = named(n.kind(), &self.jumps),
                    NodeOrToken::Token(t) => {
                        let k = t.kind();
                        let skip = g.is_trivia(k) || g.has_tag(k, "punctuation") || t.text() == ";";
                        if jumped && !skip {
                            ctx.report(t.text_range(), self.message.clone());
                            break;
                        }
                    }
                }
            }
        }
    }
}
