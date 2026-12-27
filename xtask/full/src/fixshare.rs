//! The fix share table of `docs/rules.md`: per reference tool, the share of the findings both Sudsy and the tool report that each of them
//! fixes, from `tests/parity/<tool>/fix-share.yaml` (`COVERAGE_FIXES=write scripts/parity.sh coverage <tool>`, docs/ai/development/parity.md).

use anyhow::Result;
use languages::catalog::Catalog;
use serde::Deserialize;

#[derive(Deserialize)]
struct Side {
    suggestion: u64,
    #[serde(rename = "fixes-safe")]
    fixes_safe: Option<u64>,
    #[serde(rename = "fixes-unsafe")]
    fixes_unsafe: Option<u64>,
}

/// One cell of a `rules:` row: a count or a class name (null when the tool's fixer did not run).
#[derive(Deserialize)]
#[serde(untagged)]
enum Cell {
    Count(u64),
    Class(serde::de::IgnoredAny),
    Other(()),
}

impl Cell {
    fn count(&self) -> u64 {
        if let Cell::Count(n) = self { *n } else { 0 }
    }
}

#[derive(Deserialize)]
struct Share {
    #[serde(default)]
    rules: std::collections::BTreeMap<String, Vec<Cell>>,
    tool: String,
    pairs: u64,
    sudsy: Side,
    reference: Side,
}

fn pct(n: u64, of: u64) -> String {
    if of == 0 {
        return "-".into();
    }
    format!("{:.1}%", 100.0 * n as f64 / of as f64)
}

fn cell(n: Option<u64>, of: u64) -> String {
    n.map_or("not run".into(), |n| pct(n, of))
}

/// The table: one row per tool with a fix-share file, then the total over the tools whose fixer fixed a finding and the rules that decide it.
pub(crate) fn table(catalogs: &[Catalog]) -> Result<String> {
    let dir = xtask::repo_root().join("tests/parity");
    let mut shares = Vec::new();
    for entry in std::fs::read_dir(&dir)? {
        let path = entry?.path().join("fix-share.yaml");
        if let Ok(text) = std::fs::read_to_string(&path) {
            let share: Share = serde_saphyr::from_str(&text)
                .map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
            shares.push(share);
        }
    }
    shares.sort_by(|a, b| a.tool.cmp(&b.tool));
    let mut out = String::from(
        "| Language | Reference tool | Findings both report | Sudsy fixes (safe) | Sudsy fixes (with unsafe) | Tool fixes (safe) | Tool fixes (with unsafe) | Sudsy suggests | Tool suggests |\n|---|---|---:|---:|---:|---:|---:|---:|---:|\n",
    );
    let mut total = [0u64; 5];
    let (mut used, mut top) = (Vec::new(), Vec::new());
    for s in &shares {
        let language = catalogs
            .iter()
            .find(|c| c.tool == s.tool)
            .and_then(|c| c.languages.first())
            .map_or("", String::as_str);
        let (r, p) = (&s.reference, s.pairs);
        out += &format!(
            "| {language} | {} | {p} | {} | {} | {} | {} | {} | {} |\n",
            s.tool,
            pct(s.sudsy.fixes_safe.unwrap_or(0), p),
            pct(s.sudsy.fixes_unsafe.unwrap_or(0), p),
            cell(r.fixes_safe, p),
            cell(r.fixes_unsafe, p),
            pct(s.sudsy.suggestion, p),
            pct(r.suggestion, p),
        );
        if r.fixes_unsafe.unwrap_or(0) > 0 {
            used.push(s.tool.as_str());
            for (t, n) in total.iter_mut().zip([
                p,
                s.sudsy.fixes_safe.unwrap_or(0),
                s.sudsy.fixes_unsafe.unwrap_or(0),
                r.fixes_safe.unwrap_or(0),
                r.fixes_unsafe.unwrap_or(0),
            ]) {
                *t += n;
            }
            for (rule, cells) in &s.rules {
                top.push((
                    cells.get(4).map_or(0, Cell::count),
                    format!("{}: {rule}", s.tool),
                ));
            }
        }
    }
    top.sort_by(|a, b| b.cmp(a));
    let p = total[0];
    out += &format!(
        "\nOver the {} tools whose fixer fixed at least one finding ({}): {p} findings both report; Sudsy fixes {} ({} with unsafe fixes), the tools fix {} ({} with unsafe fixes). A few rules decide this total, by findings the tool fixed: {}.\n",
        used.len(),
        used.join(", "),
        total[1],
        total[2],
        total[3],
        total[4],
        top.iter()
            .take(6)
            .map(|(n, r)| format!("{r} ({n})"))
            .collect::<Vec<_>>()
            .join(", "),
    );
    Ok(out)
}
