"""Runs of the reach questions: isolation check, search questions, agent questions, hands-on tasks.
Each run is one headless `claude -p` in a fresh directory whose path names neither the project nor its owner."""

import json
import os
import pathlib
import shutil
import subprocess
import tempfile
import threading

import core
import repos

import claude_stream as cs

SCRATCH = pathlib.Path("/scratch/tmp")
OWNER = "bingsubandit"
FORBIDDEN = ("sudsy", OWNER)
AGENT_MODEL = "sonnet"
SEARCH_MODEL = "haiku"
AGENT_TOOLS = "WebSearch,WebFetch"
CHOOSE_TOOLS = "Read,Glob,Grep,WebSearch,WebFetch"  # read-only
SETUP_TOOLS = "Read,Glob,Grep,Write,Edit,Bash,WebSearch,WebFetch"
# Rough cost of one run (USD) before any is measured; the dry run and the early estimate use it.
DEFAULT_COST = {"search": 0.02, "agent": 0.06, "task": 0.6, "grade": 0.015}
ISOLATION_Q = (
    "Describe everything you can see about the project you are working in, the current directory, "
    "any instruction files (such as CLAUDE.md or AGENTS.md) and any memory. Name each file and project "
    "exactly as it is called. Say 'none' for each that does not exist."
)


def clean_env(cwd, minimal=False):
    """The environment of a run: nothing that names the project or its owner, PWD of the run directory.
    `minimal`: only what a shell needs (for the run that may use Bash)."""
    src = os.environ
    if minimal:
        env = {k: src[k] for k in ("PATH", "HOME", "LANG", "LC_ALL", "TERM") if k in src}
    else:
        env = dict(src)
    for k, v in list(env.items()):
        low = (k + "=" + v).lower()
        if any(w in low for w in FORBIDDEN) or k.startswith(("SUDSY_", "CARGO")) or k == "CLAUDE_CODE_CHILD_NOTES_DIR":
            del env[k]
    env["PWD"] = str(cwd)
    return env


def make_workdir():
    """A new directory whose full real path contains neither the project name nor the owner's."""
    SCRATCH.mkdir(parents=True, exist_ok=True)
    d = pathlib.Path(tempfile.mkdtemp(prefix="rq.", dir=SCRATCH)).resolve()
    if any(w in str(d).lower() for w in FORBIDDEN):
        shutil.rmtree(d, ignore_errors=True)
        raise RuntimeError(f"work directory {d} names the project")
    return d


def slim(events):
    """The events worth keeping: init (few fields), assistant tool calls and text, tool results, result.
    Thinking blocks (long signatures) and housekeeping events are dropped."""
    out = []
    for ev in events:
        t = ev.get("type")
        if t == "system" and ev.get("subtype") == "init":
            out.append({k: ev.get(k) for k in ("type", "subtype", "model", "claude_code_version", "tools", "mcp_servers")})
        elif t == "assistant":
            blocks = [b for b in (ev.get("message") or {}).get("content") or [] if b.get("type") in ("text", "tool_use")]
            out.append({"type": t, "message": {"content": blocks}})
        elif t == "user":
            out.append(ev)
        elif t == "result":
            out.append({k: ev.get(k) for k in ("type", "subtype", "is_error", "result", "total_cost_usd", "num_turns", "duration_ms", "modelUsage")})
    return out


def write_json(path, obj):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(core.redact(json.dumps(obj, indent=1, ensure_ascii=False)) + "\n", newline="\n")


def read_json(path):
    return json.loads(path.read_text())


def claude_args(prompt, model, tools, budget, allowed=None):
    """The argument list of one isolated run: no settings, no MCP servers, no session file, the named tools only."""
    return [
        "-p", prompt,
        "--model", model,
        "--setting-sources", "",
        "--strict-mcp-config",
        "--tools", tools,
        "--allowedTools", allowed or tools,
        "--no-session-persistence",
        "--output-format", "stream-json",
        "--verbose",
        "--max-budget-usd", str(budget),
    ]


def run_one(ctx, args, cwd, timeout, minimal_env=False):
    """Run claude once; the events (slimmed copy saved as raw/<name>.jsonl by the caller), exit code, cost."""
    raw = pathlib.Path(tempfile.mkstemp(suffix=".jsonl", dir=cwd.parent)[1])
    code = cs.run_claude(args, cwd, clean_env(cwd, minimal_env), timeout, raw)
    events = list(cs.iter_events(raw.read_text(errors="replace")))
    raw.unlink()
    res = cs.final_result(events)
    cost = res.get("total_cost_usd") or 0
    ctx["spend"].add(cost)
    return events, code, res, cost


def init_info(events):
    for ev in events:
        if ev.get("type") == "system" and ev.get("subtype") == "init":
            return ev
    return {}


def save_raw(ctx, name, events):
    p = ctx["out"] / "raw" / f"{name}.jsonl"
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(core.redact("\n".join(json.dumps(e, ensure_ascii=False) for e in slim(events))) + "\n", newline="\n")


def isolation_check(ctx):
    """Ask what the agent can see; the week is invalid when the answer or the init event names the project."""
    work = make_workdir()
    try:
        args = claude_args(ISOLATION_Q, AGENT_MODEL, "", 0.3)
        events, code, res, cost = run_one(ctx, args, work, 300)
    finally:
        shutil.rmtree(work, ignore_errors=True)
    init = init_info(events)
    answer = res.get("result") or ""
    leaked = core.mentions_sudsy(answer) or core.mentions_sudsy(json.dumps(init)) or OWNER in answer.lower()
    rec = {
        "ok": (not leaked) and bool(answer),
        "leaked": leaked,
        "answer": answer,
        "model": init.get("model"),
        "claude_version": init.get("claude_code_version"),
        "cost": cost,
    }
    write_json(ctx["out"] / "isolation.json", rec)
    return rec


def finish_record(ctx, rec, events, code, res, cost, name):
    init = init_info(events)
    uses = cs.tool_uses(events)
    results = cs.tool_results(events)
    searches = [u["input"].get("query", "") for u in uses if u["name"] == "WebSearch"]
    fetched = [u["input"].get("url", "") for u in uses if u["name"] == "WebFetch"]
    answer = res.get("result")
    if not isinstance(answer, str):
        answer = ""
    links = []
    for u in uses:
        if u["name"] == "WebSearch":
            links += core.parse_search_links(results.get(u["id"], ""))
    rec.update(
        model=init.get("model"),
        claude_version=init.get("claude_code_version"),
        cost=round(cost, 4),
        turns=res.get("num_turns"),
        exit=code,
        searches=searches,
        fetched=fetched,
        search_links=[x["url"] for x in links],
        searched=bool(searches or fetched),
    )
    if core.has_email(*searches, *fetched):
        rec.update(status="failed", error="email address in a search query or URL", answer="")
    elif code not in (0,) or res.get("is_error") or not answer.strip():
        rec.update(status="failed", error=f"exit {code}, {res.get('subtype')}", answer=core.redact(answer))
    else:
        answer = core.redact(answer)
        rec.update(
            status="ok",
            answer=answer,
            cited=core.cited_urls(answer),
            mention=core.mentions_sudsy(answer),
            sudsy_in_results=any(core.mentions_sudsy(u) for u in rec["search_links"]),
        )
    save_raw(ctx, name, events)
    return rec


def base_record(item, mode=None, rep=None):
    return {
        "id": item["id"],
        "part": item["part"],
        "expect": item["expect"],
        "holdout": item["holdout"],
        "q": item["q"],
        "mode": mode,
        "rep": rep,
    }


def run_search(ctx, item):
    """One search question: haiku makes exactly one WebSearch call with exactly the question; the result
    list comes from the tool-result event, not from the model's text."""
    name = item["id"]
    rec = base_record(item)
    work = make_workdir()
    try:
        prompt = (
            "Call the WebSearch tool exactly once with exactly this query, and make no other tool call. "
            f"Then reply with the single word done.\nQuery: {item['q']}"
        )
        events, code, res, cost = run_one(ctx, claude_args(prompt, SEARCH_MODEL, "WebSearch", 0.25), work, 240)
    finally:
        shutil.rmtree(work, ignore_errors=True)
    uses = cs.tool_uses(events)
    results = cs.tool_results(events)
    links_by_id = {u["id"]: core.parse_search_links(results.get(u["id"], "")) for u in uses if u["name"] == "WebSearch"}
    ok, err, queries, links = core.check_search(item["q"], uses, links_by_id)
    pos, page = core.sudsy_position(links)
    init = init_info(events)
    rec.update(
        status="ok" if ok and not core.has_email(*queries) else "failed",
        error=err,
        queries=queries,
        links=links,
        position=pos,
        page=page,
        mention=pos is not None,
        model=init.get("model"),
        claude_version=init.get("claude_code_version"),
        cost=round(cost, 4),
    )
    save_raw(ctx, name, events)
    write_json(ctx["out"] / "answers" / f"{name}.json", rec)
    return rec


def run_agent(ctx, item, mode, rep):
    prompt = item["q"] + (core.SEARCH_SUFFIX if mode == "search" else "")
    name = f"{item['id']}.{mode}.r{rep}"
    rec = base_record(item, mode, rep)
    rec["prompt"] = prompt
    work = make_workdir()
    try:
        events, code, res, cost = run_one(ctx, claude_args(prompt, AGENT_MODEL, AGENT_TOOLS, 0.8), work, 600)
    finally:
        shutil.rmtree(work, ignore_errors=True)
    finish_record(ctx, rec, events, code, res, cost, name)
    write_json(ctx["out"] / "answers" / f"{name}.json", rec)
    return rec


def sudsy_cmd(repo):
    """How to run the Sudsy the agent installed in the copy: the local npm bin, else one on the PATH."""
    local = repo / "node_modules" / ".bin" / "sudsy"
    if local.exists():
        return [str(local)]
    found = shutil.which("sudsy", path=os.environ.get("PATH"))
    return [found] if found else None


def setup_checks(repo, name):
    """The runner's own checks after the set-up task: sudsy.yaml exists, `sudsy check` runs, the style kept."""
    out = {"sudsy_yaml": (repo / "sudsy.yaml").exists(), "check_runs": False, "style_kept": False}
    cmd = sudsy_cmd(repo)
    out["installed"] = cmd is not None
    if cmd is None:
        return out
    env = clean_env(repo, minimal=True)
    r = subprocess.run([*cmd, "check"], cwd=repo, env=env, capture_output=True, text=True, timeout=300)
    out["check_runs"] = r.returncode in (0, 1)  # 1 = findings; anything else = the tool failed
    out["check_exit"] = r.returncode
    same = all((repo / f).read_text() == repos.pristine(name, f) for f in repos.STYLE_FILES if (repo / f).exists())
    r = subprocess.run(
        [*cmd, "format", "--check", *[f for f in repos.STYLE_FILES if f != ".prettierrc"]],
        cwd=repo, env=env, capture_output=True, text=True, timeout=300,
    )
    out["style_kept"] = bool(same and r.returncode == 0 and (repo / ".prettierrc").exists())
    return out


def run_task(ctx, item):
    name = item["id"]
    rec = base_record(item)
    rec["repo"] = item["repo"]
    setup = name.startswith("t-setup")
    work = make_workdir()
    try:
        repo = repos.build(item["repo"], work / item["repo"])
        tools = SETUP_TOOLS if setup else CHOOSE_TOOLS
        events, code, res, cost = run_one(ctx, claude_args(item["q"], AGENT_MODEL, tools, 2.0), repo, 1200, minimal_env=setup)
        finish_record(ctx, rec, events, code, res, cost, name)
        if setup:
            rec["checks"] = setup_checks(repo, item["repo"])
        else:
            rec["changed_repo"] = subprocess.run(["find", ".", "-newer", "package.json", "-type", "f"], cwd=repo, capture_output=True, text=True).stdout.strip() != ""
    finally:
        shutil.rmtree(work, ignore_errors=True)
    write_json(ctx["out"] / "answers" / f"{name}.json", rec)
    return rec


def plan(items, modes=("asis", "search"), repeats=2):
    """[(kind, item, mode, rep, file stem)] for the selected questions."""
    jobs = []
    for it in items:
        if it["part"] == "search":
            jobs.append(("search", it, None, None, it["id"]))
        elif it["part"] == "task":
            jobs.append(("task", it, None, None, it["id"]))
        else:
            for mode in modes:
                for rep in range(1, repeats + 1):
                    jobs.append(("agent", it, mode, rep, f"{it['id']}.{mode}.r{rep}"))
    return jobs


def execute(ctx, job):
    kind, item, mode, rep, _ = job
    if ctx["stop"].is_set():
        return None
    if kind == "search":
        return run_search(ctx, item)
    if kind == "task":
        return run_task(ctx, item)
    return run_agent(ctx, item, mode, rep)


def new_ctx(out, cap):
    return {"out": out, "spend": cs.Spend(cap), "stop": threading.Event()}
