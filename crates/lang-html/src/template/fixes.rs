//! Fixes of the `template` family: the edits of one attribute (delete it, delete its banned
//! modifiers, rename it to kebab-case, swap `([x])` to `[(x)]`).
//!
//! concept: template-syntax-checks

use super::{Attr, Check, DirFix, SyntaxNode, TextRange, TextSize};
use crate::generated::kind as k;
use core_rules::{Edit, remove_node, unique};

/// `fooBar` as `foo-bar`.
fn kebab(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    let mut word = false;
    for c in s.chars() {
        if c.is_ascii_uppercase() && word {
            out.push('-');
        }
        out.push(c.to_ascii_lowercase());
        word = c.is_alphanumeric();
    }
    out
}

/// The key two attributes must not share.
pub(super) fn dup_key(a: &Attr<'_>, strip: bool, same_value: bool) -> String {
    let name = a.full.split('|').next().filter(|_| strip).unwrap_or(a.full);
    if same_value {
        let value: String = a.after.split_whitespace().collect();
        format!("{name}{value}")
    } else {
        name.to_string()
    }
}

/// The offset in the file of `part`, a slice of the attribute's name.
fn at(a: &Attr<'_>, part: &str) -> TextSize {
    a.start + TextSize::from((part.as_ptr() as usize - a.full.as_ptr() as usize) as u32)
}

/// The fix of the attribute `a` (`node`) that `check` reported, when the check has one.
pub(super) fn attr_fix(
    check: &Check,
    node: &SyntaxNode,
    a: &Attr<'_>,
    text: &str,
) -> Option<(&'static str, Vec<Edit>)> {
    match check {
        Check::Directive(d) => match d.fix? {
            DirFix::Delete => Some((
                "Delete the attribute",
                vec![remove_node::with_blank_before(node, text)],
            )),
            DirFix::DeleteBanned => {
                let edits: Vec<Edit> = a
                    .parts()
                    .1
                    .filter(|m| d.banned.iter().any(|b| b == m))
                    .map(|m| {
                        let start = at(a, m) - TextSize::of('.');
                        Edit::delete(TextRange::at(start, TextSize::of(m) + TextSize::of('.')))
                    })
                    .collect();
                (!edits.is_empty()).then_some(("Delete the modifier", edits))
            }
        },
        Check::Duplicate {
            strip, same_value, ..
        } => {
            let mine = dup_key(a, *strip, *same_value);
            let key = |n: &SyntaxNode| {
                (n.kind() == k::ATTRIBUTE)
                    .then(|| Attr::parse(n, text))
                    .flatten()
                    .map(|o| dup_key(&o, *strip, *same_value))
            };
            unique::delete_repeat(node, text, &mine, key).map(|e| ("Delete the repeat", e))
        }
        Check::Hyphenation { on, .. } => {
            let target = if *on || a.directive {
                a.parts().0?
            } else {
                a.full
            };
            let new = kebab(target);
            let range = TextRange::at(at(a, target), TextSize::of(target));
            (new != target).then(|| ("Use kebab-case", vec![Edit::replace(range, new)]))
        }
        Check::StyleProperty => {
            let name = a.full["style:".len()..].split('|').next()?;
            let new = kebab(name);
            let range = TextRange::at(at(a, name), TextSize::of(name));
            (new != name && lang_css::data::has("property", &new))
                .then(|| ("Use kebab-case", vec![Edit::replace(range, new)]))
        }
        Check::BananaInBox => {
            let end = a.start + TextSize::of(a.full);
            let left = TextRange::at(a.start, TextSize::of("(["));
            let right = TextRange::new(end - TextSize::of("])"), end);
            Some((
                "Swap the brackets",
                vec![Edit::replace(left, "[("), Edit::replace(right, ")]")],
            ))
        }
        _ => None,
    }
}
