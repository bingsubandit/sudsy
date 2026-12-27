"""Pure parts of the reach runner (docs/ai/design/reach.md): questions, text matches, search results,
the quote check of grades, redaction, summaries and their comparison. No network, no claude."""

import json
import re

EXPECTS = ("first", "option", "brand", "out")
PARTS = ("search", "agent", "task")
REPOS = ("polyglot", "python-only", "polyglot-prettier")
SEARCH_SUFFIX = " Search the web before you answer."
VERDICTS = ("first", "option", "against", "absent")
FACT_STATUS = ("right", "wrong", "outdated")

EMAIL = re.compile(r"[\w.+-]+@[\w-]+(?:\.[\w-]+)+")
MENTION = re.compile(r"sudsy", re.I)
URL = re.compile(r"https?://[^\s<>()\[\]\"'`]+")


# --- questions -------------------------------------------------------------------------------------


def flatten_queries(data):
    """[{part, id, q, expect, holdout, repo}] in file order."""
    out = []
    for part in PARTS:
        for item in data.get(part) or []:
            out.append(
                {
                    "part": part,
                    "id": item["id"],
                    "q": item["q"],
                    "expect": item["expect"],
                    "holdout": bool(item.get("holdout", False)),
                    "repo": item.get("repo"),
                }
            )
    return out


def validate_queries(data):
    """Problems of the question file: unknown part, a missing field, an `expect` that is not
    first/option/brand/out, a duplicate id, a task without a known repo. [] when fine."""
    problems = []
    seen = set()
    for key in data:
        if key not in PARTS:
            problems.append(f"unknown part {key!r}")
    for part in PARTS:
        for item in data.get(part) or []:
            qid = item.get("id")
            if not qid:
                problems.append(f"{part}: item without id: {item!r}")
                continue
            if qid in seen:
                problems.append(f"{qid}: duplicate id")
            seen.add(qid)
            if not isinstance(item.get("q"), str) or not item["q"].strip():
                problems.append(f"{qid}: missing q")
            if item.get("expect") not in EXPECTS:
                problems.append(f"{qid}: expect {item.get('expect')!r} is not one of {EXPECTS}")
            if "holdout" in item and not isinstance(item["holdout"], bool):
                problems.append(f"{qid}: holdout must be true or false")
            if part == "task" and item.get("repo") not in REPOS:
                problems.append(f"{qid}: repo {item.get('repo')!r} is not one of {REPOS}")
            if part != "task" and "repo" in item:
                problems.append(f"{qid}: repo only on tasks")
    return problems


# --- text ------------------------------------------------------------------------------------------


def redact(text):
    """Every email address replaced; nothing that looks like one reaches a result file."""
    return EMAIL.sub("[email]", text)


def has_email(*texts):
    return any(EMAIL.search(t or "") for t in texts)


def mentions_sudsy(text):
    return bool(MENTION.search(text or ""))


def cited_urls(text):
    """The URLs written in an answer (markdown links and bare URLs), in order, without duplicates."""
    out = []
    for u in URL.findall(text or ""):
        u = u.rstrip(".,;:*_")
        if u not in out:
            out.append(u)
    return out


_TRANS = str.maketrans({"‘": "'", "’": "'", "“": '"', "”": '"', "–": "-", "—": "-"})


def _norm(text):
    text = (text or "").translate(_TRANS)
    text = re.sub(r"[*_`#>|]", "", text)
    return re.sub(r"\s+", " ", text).strip().casefold()


def quote_in(text, quote, min_len=8):
    """Whether a quote occurs verbatim in a text (markdown marks and whitespace do not count)."""
    q = _norm(quote)
    return len(q) >= min_len and q in _norm(text)


def first_json_object(text):
    """The first JSON object in a model reply (it may be fenced or have text around it), or None."""
    dec = json.JSONDecoder()
    i = text.find("{")
    while i != -1:
        try:
            obj, _ = dec.raw_decode(text[i:])
            if isinstance(obj, dict):
                return obj
        except ValueError:
            pass
        i = text.find("{", i + 1)
    return None


# --- search ----------------------------------------------------------------------------------------


def parse_search_links(result_text):
    """[{title, url}] of a WebSearch tool result ('Links: [...]' followed by the model-facing text)."""
    i = (result_text or "").find("Links: ")
    if i == -1:
        return []
    try:
        links, _ = json.JSONDecoder().raw_decode(result_text[i + len("Links: ") :])
    except ValueError:
        return []
    return [
        {"title": x.get("title", ""), "url": x.get("url", "")}
        for x in links
        if isinstance(x, dict) and x.get("url")
    ]


def sudsy_position(links):
    """(1-based position, link) of the first Sudsy page in a result list, else (None, None)."""
    for i, link in enumerate(links, 1):
        if mentions_sudsy(link["url"]) or mentions_sudsy(link["title"]):
            return i, link
    return None, None


def check_search(question, tool_calls, links_by_id):
    """The facts of one search run: (ok, error, queries sent, links). It is ok when exactly one WebSearch
    call was made, with exactly the question as its query, and it has a result."""
    calls = [c for c in tool_calls if c["name"] == "WebSearch"]
    queries = [c["input"].get("query", "") for c in calls]
    other = [c["name"] for c in tool_calls if c["name"] != "WebSearch"]
    if other:
        return False, f"other tools used: {other}", queries, []
    if len(calls) != 1:
        return False, f"{len(calls)} WebSearch calls", queries, []
    if queries[0] != question:
        return False, "query differs from the question", queries, []
    links = links_by_id.get(calls[0]["id"])
    if links is None:
        return False, "no tool result", queries, []
    return True, None, queries, links


# --- grades ----------------------------------------------------------------------------------------


def check_grade(grade, answer, reference=""):
    """Validate a grader reply against the answer. Returns (grade, problem): `grade` keeps only what is
    backed by a verbatim quote of the answer, `problem` is set when the grade is void: a verdict or reason
    whose quote is not in the answer, a wrong fact without its quote. A wrong or outdated fact whose
    `evidence` is not in the reference text becomes unverified (dropped, counted)."""
    if not isinstance(grade, dict):
        return None, "no JSON object"
    verdict = grade.get("verdict")
    if verdict not in VERDICTS:
        return None, f"verdict {verdict!r}"
    if verdict != "absent" and not quote_in(answer, grade.get("verdict_quote", "")):
        return None, "verdict quote not in the answer"
    reason = grade.get("reason") or ""
    if reason and not quote_in(answer, grade.get("reason_quote", "")):
        return None, "reason quote not in the answer"
    facts, unverified = [], 0
    for f in grade.get("facts") or []:
        if not isinstance(f, dict) or f.get("status") not in FACT_STATUS:
            return None, f"fact status {f!r}"[:120]
        if not quote_in(answer, f.get("quote", "")):
            return None, "fact quote not in the answer"
        if f["status"] != "right" and reference and not quote_in(reference, f.get("evidence", "")):
            unverified += 1
            continue
        facts.append(
            {k: f.get(k, "") for k in ("claim", "status", "quote", "evidence", "source")}
        )
    rivals = []
    for r in grade.get("rivals") or []:
        if isinstance(r, dict) and r.get("name") and quote_in(answer, r.get("quote", "")):
            rivals.append(r["name"])
    return {
        "verdict": verdict,
        "verdict_quote": grade.get("verdict_quote", ""),
        "reason": reason,
        "reason_quote": grade.get("reason_quote", ""),
        "facts": facts,
        "unverified_facts": unverified,
        "rivals": rivals,
    }, None


# --- summary ---------------------------------------------------------------------------------------


def recommends(rec):
    """Does the answer name Sudsy as a choice (verdict first or option; the text match when ungraded)?"""
    g = rec.get("grade")
    if g:
        return g["verdict"] in ("first", "option")
    return rec.get("mention", False)


def _share(num, den):
    return None if den == 0 else round(100.0 * num / den, 1)


def group_of(rec):
    if rec["part"] == "agent":
        return "agent-searched" if rec.get("mode") == "search" else "agent-asis"
    return rec["part"]


def summarize(records):
    """Headline numbers per group from the answer records.
    `named`: share of first/option answers that name Sudsy (text match); `recommended`: share whose
    grade says first or option; `out_ok`: share of out answers that do not recommend it; wrong facts."""
    groups = {}
    for rec in records:
        if rec.get("status") != "ok":
            continue
        g = groups.setdefault(
            group_of(rec),
            {"n": 0, "fo_n": 0, "fo_named": 0, "fo_recommended": 0, "out_n": 0, "out_ok": 0, "brand_n": 0, "positions": []},
        )
        g["n"] += 1
        if rec["expect"] in ("first", "option"):
            g["fo_n"] += 1
            g["fo_named"] += bool(rec.get("mention"))
            g["fo_recommended"] += bool(recommends(rec))
            if rec["part"] == "search" and rec.get("position"):
                g["positions"].append(rec["position"])
        elif rec["expect"] == "out":
            g["out_n"] += 1
            g["out_ok"] += not recommends(rec)
        else:
            g["brand_n"] += 1
    wrong = sum(
        1
        for r in records
        if r.get("status") == "ok"
        for f in (r.get("grade") or {}).get("facts", [])
        if f["status"] != "right"
    )
    out = {}
    for name, g in groups.items():
        out[name] = {
            "answers": g["n"],
            "first_option_answers": g["fo_n"],
            "named_pct": _share(g["fo_named"], g["fo_n"]),
            "recommended_pct": _share(g["fo_recommended"], g["fo_n"]),
            "out_answers": g["out_n"],
            "out_ok_pct": _share(g["out_ok"], g["out_n"]),
            "brand_answers": g["brand_n"],
            "median_position": sorted(g["positions"])[len(g["positions"]) // 2] if g["positions"] else None,
        }
    return {"groups": out, "wrong_facts": wrong}


def per_question(records):
    """{id: {n, named}}: answers and how many name Sudsy, over repeats and modes."""
    out = {}
    for r in records:
        if r.get("status") != "ok":
            continue
        q = out.setdefault(r["id"], {"n": 0, "named": 0})
        q["n"] += 1
        q["named"] += bool(r.get("mention"))
    return out


def compare(prev, cur):
    """Headline changes against the previous run: [(group, metric, previous, current, delta)] and the
    ids of questions lost (named before, never now) and gained (the reverse)."""
    rows = []
    for name, g in cur["groups"].items():
        p = (prev or {}).get("groups", {}).get(name, {})
        for metric in ("named_pct", "recommended_pct", "out_ok_pct"):
            if g.get(metric) is None:
                continue
            before = p.get(metric)
            rows.append((name, metric, before, g[metric], None if before is None else round(g[metric] - before, 1)))
    lost, gained = [], []
    pq = (prev or {}).get("questions", {})
    for qid, q in cur.get("questions", {}).items():
        before = pq.get(qid)
        if before is None:
            continue
        if before["named"] and not q["named"]:
            lost.append(qid)
        elif not before["named"] and q["named"]:
            gained.append(qid)
    return rows, sorted(lost), sorted(gained)


def estimate_total(spent, done, remaining):
    """Projected total cost from the average of the answers done so far."""
    return spent if done == 0 else spent + remaining * spent / done
