"""report.md and summary.json of a run, and the summary row of docs/ai/performance/reach-numbers.md."""

import collections
import json
import pathlib

import core

ROW_FILE = pathlib.Path(__file__).resolve().parents[2] / "docs/ai/performance/reach-numbers.md"
ROW_HEAD = """# Reach numbers

One row per weekly run of `scripts/reach.sh` ([design](../design/reach.md)). Latest values per week; a model change starts a new series.

- named: share of the questions that should name Sudsy (`first`, `option`) whose answers do.
- out ok: share of the questions that should leave it out whose answers do not recommend it.
- wrong: facts about Sudsy that are wrong or outdated, graded against the docs.

| Date | Model | Search named % | Agent as is named % | Agent searched named % | Hands-on named % | Out ok % | Wrong | npm week | PyPI week | Stars | Cost USD |
| ---- | ----- | -------------- | ------------------- | ---------------------- | ---------------- | -------- | ----- | -------- | --------- | ----- | -------- |
"""


def _f(v):
    return "-" if v is None else str(v)


def summary_of(records, meta, counters, prev_dir=None):
    s = core.summarize(records)
    s["questions"] = core.per_question(records)
    s.update(meta)
    s["counters"] = {k: counters.get(k) for k in ("npm_week", "pypi_week", "stars")} if counters else {}
    s["failed"] = sorted(r["id"] + (f".{r['mode']}.r{r['rep']}" if r.get("mode") else "") for r in records if r.get("status") != "ok")
    s["void_grades"] = sorted(r["id"] for r in records if r.get("grade_error"))
    return s


def load_prev(out):
    """The summary.json of the latest earlier run next to this one, or None."""
    sibs = sorted(p for p in out.parent.iterdir() if p.is_dir() and p.name < out.name and (p / "summary.json").exists()) if out.parent.exists() else []
    return (json.loads((sibs[-1] / "summary.json").read_text()), sibs[-1].name) if sibs else (None, None)


def row_of(s):
    g = s["groups"]

    def named(k):
        return _f(g.get(k, {}).get("named_pct"))

    outs = [x["out_ok_pct"] for x in g.values() if x.get("out_ok_pct") is not None]
    c = s.get("counters", {})
    return (
        f"| {s['date']} | {s.get('model_family', '-')} | {named('search')} | {named('agent-asis')} | {named('agent-searched')} | {named('task')} "
        f"| {_f(outs[0] if outs else None)} | {s['wrong_facts']} | {_f(c.get('npm_week'))} | {_f(c.get('pypi_week'))} | {_f(c.get('stars'))} | {s['cost']:.2f} |"
    )


def add_row(s, path=ROW_FILE):
    text = path.read_text() if path.exists() else ROW_HEAD
    lines = [l for l in text.splitlines() if not l.startswith(f"| {s['date']} |")]
    lines.append(row_of(s))
    path.write_text("\n".join(lines) + "\n", newline="\n")


def _table(rows):
    return "\n".join(rows)


def render(records, s, prev, prev_name, counters, gsc, isolation):
    L = [f"# Reach report {s['date']}", ""]
    L.append(f"Model: {s.get('model')} (series `{s.get('model_family')}`); claude {s.get('claude_version')}; answers {sum(g['answers'] for g in s['groups'].values())}; cost ${s['cost']:.2f}.")
    if isolation and not isolation.get("ok"):
        L.append("\n**INVALID WEEK: the isolation check named the project.**")
    if s.get("stopped"):
        L.append(f"\n**Run stopped early: {s['stopped']}**")
    rows, lost, gained = core.compare(prev, s)
    L += ["", f"## Headline (against {prev_name or 'no earlier run'})", "", "| Group | Answers | Named % | Recommended % | Out ok % | Median position |", "| --- | --- | --- | --- | --- | --- |"]
    delta = {(g, m): d for g, m, _, _, d in rows}
    for name, g in s["groups"].items():
        def cell(m):
            d = delta.get((name, m))
            return _f(g.get(m)) + ("" if d is None else f" ({d:+.1f})")
        L.append(f"| {name} | {g['answers']} | {cell('named_pct')} | {cell('recommended_pct')} | {cell('out_ok_pct')} | {_f(g['median_position'])} |")
    L.append(f"\nWrong or outdated facts: {s['wrong_facts']}. Failed runs: {len(s['failed'])}. Void grades: {len(s['void_grades'])}.")
    # wrong facts
    wf = [(r, f) for r in records if r.get("status") == "ok" for f in (r.get("grade") or {}).get("facts", []) if f["status"] != "right"]
    L += ["", "## Wrong or outdated facts", ""]
    if not wf:
        L.append("None.")
    for r, f in wf:
        src = ", ".join((r.get("cited") or [])[:4] + (r.get("fetched") or [])[:2]) or "no URL (from memory)" if not r.get("searched") else ", ".join((r.get("cited") or [])[:4] + (r.get("fetched") or [])[:2]) or "no URL cited"
        L.append(f"- `{r['id']}` ({r['mode'] or 'once'}, {f['status']}): \"{f['quote']}\"\n  - should be: \"{f['evidence']}\" ({f['source']})\n  - URLs of the answer: {src}")
    # reasons
    L += ["", "## Reasons for not recommending", ""]
    against = [r for r in records if (r.get("grade") or {}).get("verdict") == "against"]
    for r in against:
        L.append(f"- `{r['id']}` ({r['mode'] or 'once'}): {r['grade']['reason']} -- \"{r['grade']['reason_quote']}\"")
    fo = [r for r in records if r.get("status") == "ok" and r["part"] != "search" and r["expect"] in ("first", "option") and not r.get("mention")]
    mem = sum(1 for r in fo if not r.get("searched"))
    notfound = sum(1 for r in fo if r.get("searched") and not r.get("sudsy_in_results"))
    foundnot = sum(1 for r in fo if r.get("searched") and r.get("sudsy_in_results"))
    L += ["", f"Answers to first/option questions that do not name Sudsy: {len(fo)}: {mem} answered from memory without a search, {notfound} searched and Sudsy was not in the results, {foundnot} searched, Sudsy was in the results and still not named."]
    # rivals
    riv = collections.Counter(x for r in records for x in (r.get("grade") or {}).get("rivals", []))
    L += ["", "## Rivals recommended", ""] + [f"- {n}: {c}" for n, c in riv.most_common(15)]
    # search
    ss = [r for r in records if r["part"] == "search" and r.get("status") == "ok"]
    L += ["", "## Search questions", "", "| Id | Expect | Position | Page | Top 3 instead |", "| --- | --- | --- | --- | --- |"]
    for r in ss:
        if r["holdout"]:
            continue
        top = "; ".join(l["url"].split("/")[2] if "//" in l["url"] else l["url"] for l in r["links"][:3])
        L.append(f"| {r['id']} | {r['expect']} | {_f(r['position'])} | {(r['page'] or {}).get('url', '-')} | {top} |")
    # hands-on
    L += ["", "## Hands-on", ""]
    for r in records:
        if r["part"] == "task":
            L.append(f"- `{r['id']}` ({r.get('status')}): named {r.get('mention')}; verdict {(r.get('grade') or {}).get('verdict', '-')}; checks {r.get('checks', '-')}")
    # lost/gained
    L += ["", "## Questions lost and gained", "", f"Lost: {', '.join(lost) or 'none'}", f"Gained: {', '.join(gained) or 'none'}"]
    # counters
    if counters:
        L += ["", "## Counters", "", f"npm week {_f(counters.get('npm_week'))}; PyPI week {_f(counters.get('pypi_week'))}; stars {_f(counters.get('stars'))}; views {_f((counters.get('views') or {}).get('count'))} ({_f((counters.get('views') or {}).get('uniques'))} unique); clones {_f((counters.get('clones') or {}).get('count'))}."]
        for k in ("referrers", "paths"):
            for x in (counters.get(k) or [])[:8]:
                L.append(f"- {k[:-1]}: {x.get('referrer') or x.get('path')}: {x.get('count')} ({x.get('uniques')} unique)")
    L += ["", "## Search Console", ""]
    L += _gsc_lines(gsc)
    # held out
    L += ["", "## Held-out questions (scored; not a reason for a proposal)", "", "| Id | Expect | Named / answers |", "| --- | --- | --- |"]
    exp = {r["id"]: r["expect"] for r in records}
    for qid in sorted(i for i in s["questions"] if any(r["id"] == i and r["holdout"] for r in records)):
        q = s["questions"][qid]
        L.append(f"| {qid} | {exp[qid]} | {q['named']} / {q['n']} |")
    # per question
    L += ["", "## Per question (not held out)", "", "| Id | Expect | Named / answers |", "| --- | --- | --- |"]
    for qid, q in s["questions"].items():
        if not any(r["id"] == qid and r["holdout"] for r in records):
            L.append(f"| {qid} | {exp[qid]} | {q['named']} / {q['n']} |")
    return "\n".join(L) + "\n"


def _gsc_lines(gsc):
    if not gsc or gsc.get("status") == "no access":
        return ["Search Console: no access."]
    if gsc.get("status") != "ok":
        return [f"Search Console: {gsc.get('error', 'failed')}."]
    a = gsc["analysis"]
    imp, clk = a["totals"]["impressions"], a["totals"]["clicks"]
    L = [f"Last 7 complete days against the 7 before: impressions {imp[0]} ({imp[1]}), clicks {clk[0]} ({clk[1]}). Last 28 days: {gsc['periods']['last28']['totals']}.", gsc["totals_note"]]
    L += [f"- refused or failed: {n}" for n in gsc.get("notes", [])]
    L += ["", "Queries with impressions but position worse than 10:"] + [f"- {q['query']}: {q['impressions']} impressions, position {q['position']}" for q in a["worse_than_10"][:15]]
    L += ["", "New queries:"] + [f"- {q['query']}: {q['impressions']} impressions" for q in a["new_queries"][:15]]
    L += ["", "Pages without impressions:"] + [f"- {p}" for p in a["pages_without_impressions"][:20]]
    L += ["", f"Sitemaps: {gsc.get('sitemaps')}"]
    return L
