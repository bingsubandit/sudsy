//! JSON rules on values: the opt-in `unsafe-numbers`.
//!
//! concept: new unsafe-numbers
//! what: A number that a double-precision parser (JavaScript, most JSON libraries) cannot hold: an integer beyond 2^53 - 1, a value that overflows to infinity, underflows to zero

use crate::generated::{Literal, kind};
use core_rules::RuleContext;
use core_rules::rule;
use core_syntax::SyntaxNode;
use core_syntax::ast::AstNode;

const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

/// Why a number literal does not survive a round trip through `f64`, if it does not.
fn unsafe_reason(text: &str) -> Option<&'static str> {
    let value: f64 = text.parse().ok()?;
    let mantissa = text.split(['e', 'E']).next().unwrap_or(text);
    if value.is_infinite() {
        Some("overflows to infinity")
    } else if value == 0.0 && mantissa.bytes().any(|b| (b'1'..=b'9').contains(&b)) {
        Some("underflows to zero")
    } else if value != 0.0 && value.abs() < f64::MIN_POSITIVE {
        Some("is subnormal and loses precision")
    } else if !text.contains(['.', 'e', 'E']) && value.abs() > MAX_SAFE_INTEGER {
        Some("is beyond 2^53 - 1 and loses precision")
    } else {
        None
    }
}

rule! {
    pub UnsafeNumbers {
        id: "unsafe-numbers",
        category: Suspicious,
        default: Warn,
        description: "Reports a number that a double-precision parser (JavaScript and most JSON libraries) \
                  cannot hold exactly: an integer beyond 2^53 - 1, a value that overflows to infinity, \
                  or one that underflows to zero or is subnormal.",
        why: "JSON allows any number of digits, but most parsers read numbers as 64-bit floating \
                  point. A large integer such as an id then changes silently (`12345678901234567890` \
                  becomes `12345678901234567000`), and `1e999` becomes infinity, so the receiver sees \
                  a different value from the one that was written.\n\
                  To fix, write the value as a string.",
        example: "{ \"id\": 12345678901234567890, \"x\": 1e999 }   // both reported",
        kinds: &[kind::LITERAL],
    }

    fn check(&self, node: &SyntaxNode, ctx: &mut RuleContext<'_>) {
        let Some(token) = Literal::cast(node.clone()).and_then(|l| l.value()) else {
            return;
        };
        if token.kind() != kind::NUMBER {
            return;
        }
        if let Some(reason) = unsafe_reason(token.text()) {
            ctx.report(
                token.text_range(),
                format!("number `{}` {reason}", token.text()),
            );
        }
    }
}
