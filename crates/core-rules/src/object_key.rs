//! The fix that gives an object-like value a key whose value follows from another key: a bare
//! value `String` becomes `{ type: String, default: '' }`, and a mapping `{ type: String }` gets
//! `, default: ''`. The keys and the table of values (`String` to `''`) are params of the rule
//! (`fix-key-from`, `fix-key`, `fix-key-values` as `text:value|...`, `fix-title`). The mapping and
//! its entries are read by the grammar tags `mapping` and `key-value` and the slots `key` and
//! `value`. No fix when the value is not in the table.
//!
//! concept: object-key-fix
//! what: Give a mapping, or a bare value wrapped as one, a key whose value follows from another key.
//! tools: eslint-plugin-vue require-default-prop
//! reads: tag:mapping, tag:key-value

use crate::tree::significant_range;
use crate::{Edit, Params, RuleMeta};
use core_syntax::{Grammar, SyntaxElement, SyntaxNode, TextRange};

pub struct ObjectKeyFix {
    from: String,
    key: String,
    values: Vec<(String, String)>,
    pub title: String,
}

impl ObjectKeyFix {
    /// Reads the params `fix-key-from`, `fix-key` and `fix-key-values` (all or none).
    pub fn read_for(p: &mut Params, meta: &RuleMeta) -> Result<Option<ObjectKeyFix>, String> {
        let (from, key) = (p.optional("fix-key-from"), p.optional("fix-key"));
        let (values, title) = (p.optional("fix-key-values"), p.optional("fix-title"));
        let (from, key, values) = match (from, key, values) {
            (None, None, None) => return Ok(None),
            (Some(a), Some(b), Some(c)) => (a, b, c),
            _ => return Err("`fix-key-from`, `fix-key` and `fix-key-values` go together".into()),
        };
        if meta.fix.is_none() {
            return Err("`fix-key` needs a `fix-kind`".into());
        }
        let values = values
            .split('|')
            .map(|p| {
                p.split_once(':')
                    .map(|(a, b)| (a.trim().to_string(), b.trim().to_string()))
                    .ok_or_else(|| format!("fix-key-values: `{p}` is not `text:value`"))
            })
            .collect::<Result<_, _>>()?;
        Ok(Some(ObjectKeyFix {
            from,
            key,
            values,
            title: title.unwrap_or_else(|| "Add the key".into()),
        }))
    }

    fn value_of(&self, text: &str) -> Option<&str> {
        let text = text.trim();
        self.values
            .iter()
            .find(|(k, _)| k == text)
            .map(|(_, v)| v.as_str())
    }

    /// The edit for `value`, in the offsets of its tree.
    pub fn edits(&self, value: &SyntaxNode, g: &Grammar) -> Option<Vec<Edit>> {
        let slot = |n: &SyntaxNode, name: &str| match g.slot(n, name)? {
            SyntaxElement::Node(c) => Some(c),
            SyntaxElement::Token(_) => None,
        };
        let text = value.text().to_string();
        let origin = value.text_range().start();
        let own = |r: TextRange| {
            let (a, b) = (r.start() - origin, r.end() - origin);
            text[usize::from(a)..usize::from(b)].trim().to_string()
        };
        if !g.has_tag(value.kind(), "mapping") {
            let range = significant_range(value, g);
            let ty = own(range);
            let default = self.value_of(&ty)?;
            let (from, key) = (&self.from, &self.key);
            let code = format!("{{ {from}: {ty}, {key}: {default} }}");
            return Some(vec![Edit::replace(range, code)]);
        }
        let entries: Vec<SyntaxNode> = value
            .children()
            .filter(|c| g.has_tag(c.kind(), "key-value"))
            .collect();
        let ty = entries.iter().find_map(|e| {
            let key = own(significant_range(&slot(e, "key")?, g));
            let v = slot(e, "value")?;
            (key == self.from).then(|| own(significant_range(&v, g)))
        })?;
        let default = self.value_of(&ty)?;
        let end = significant_range(entries.last()?, g).end();
        Some(vec![Edit::replace(
            TextRange::empty(end),
            format!(", {}: {default}", self.key),
        )])
    }
}
