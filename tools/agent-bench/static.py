"""static.py --sudsy PATH [--write] [TASK...]: the deterministic layer of the agent bench. No agent, no cost.

Per scenario (tasks/v3) and stack (native: the stack's own tools at their documented best, Sudsy: the matched
config), on the start tree the scenario's seeded damage leaves:
  report      tokens of what the stack's check commands print, and the findings they report (lint findings
              plus unformatted files, counted by the verifier's own parsers)
  commands    the commands of check, fix and check again; the findings the safe fixes remove, the ones the
              unsafe fixes remove too, and what is left for an edit
  feedback    tokens of what the post-edit hook shows the agent after an edit that adds one finding to a file
              that already has some (hook.py for the native tools, `sudsy hook post-edit`)
Tokens are counted with one pinned tokenizer (bench.lock.toml [static]); paths in the output are normalized.
--write puts the tables in docs/ai/performance/agent-numbers.md (latest values only); a second run on the
same versions prints the same numbers."""

import argparse
import json
import os
import pathlib
import platform
import re
import shutil
import subprocess
import sys

import arms
from common import (
    CACHE,
    REPO_ROOT,
    apply_edits,
    handles,
    load_task,
    lock,
    repos,
    run_env,
    sh,
    task_ids,
    work_root,
)
from setup_run import setup
from verify import lint, unformatted

DOC = REPO_ROOT / "docs" / "ai" / "performance" / "agent-numbers.md"
VERSION = "v3"
STACKS = {"native": "native", "sudsy": "sudsy"}


def tokenizer():
    """The pinned encoder; when tiktoken is missing, re-run this script in a venv that has it."""
    cfg = lock()["static"]
    try:
        import tiktoken
    except ImportError:
        venv = CACHE / "venv" / "_tokenizer"
        py = venv / "bin" / "python"
        if not py.exists():
            subprocess.run(
                ["uv", "venv", "-q", "--python", "3.13", str(venv)], check=True
            )
            subprocess.run(
                [
                    "uv",
                    "pip",
                    "install",
                    "-q",
                    "--python",
                    str(py),
                    cfg["package"],
                    "pyyaml",
                ],
                check=True,
            )
        os.execv(str(py), [str(py), *sys.argv])
    os.environ.setdefault("TIKTOKEN_CACHE_DIR", str(CACHE / "tiktoken"))
    enc = tiktoken.get_encoding(cfg["encoding"])
    return lambda text: len(enc.encode(text, disallowed_special=()))


def count(fam, run, env):
    """(lint findings, unformatted files) on every file the family handles."""
    files = [
        f
        for f in sh(["git", "ls-files"], cwd=run).stdout.split()
        if handles(fam["exts"], f)
    ]
    found = lint(fam, run, files, env) or []
    bad = unformatted(fam, run, run / ".missing", files, env)
    return len(found), len(bad)


def report(fam, run, env):
    text = ""
    for c in fam["check"]:
        r = sh(c, cwd=run, env=env)
        text += r.stdout + r.stderr
    return text.replace(str(run), "/work")


def fix_round(cmds, fam, run, env):
    """The findings left after the fix commands ran on a copy of the tree."""
    copy = pathlib.Path(str(run) + ".fix")
    shutil.rmtree(copy, ignore_errors=True)
    shutil.copytree(run, copy, symlinks=True)
    for c in cmds:
        sh(c, cwd=copy, env=env, timeout=300)
    n = sum(count(fam, copy, env))
    shutil.rmtree(copy, ignore_errors=True)
    return n


def hook_feedback(arm, run, meta, rel, sudsy, env):
    """What the agent reads after the post-edit hook: stderr on exit 2, else the note of exit 0."""
    event = json.dumps(
        {
            "cwd": str(run),
            "tool_input": {"file_path": str(run / rel)},
            "hook_event_name": "PostToolUse",
        }
    )
    here = pathlib.Path(__file__).resolve().parent / "hook.py"
    cmd = (
        [sys.executable, "-I", str(here), "post", str(meta)]
        if arm == "native"
        else [sudsy, "hook", "post-edit"]
    )
    r = subprocess.run(
        cmd, cwd=run, env=env, input=event, capture_output=True, text=True
    )
    if r.returncode == 2:
        return r.stderr
    try:
        return json.loads(r.stdout)["hookSpecificOutput"]["additionalContext"]
    except (ValueError, KeyError):
        return r.stdout + r.stderr


def measure(task, arm, sudsy, root, tok):
    run, meta = setup(VERSION, task["id"], arm, 0, root, sudsy)
    fam = arms.family(task["repo"], arm)
    env = run_env(
        {**repos()["repo"][task["repo"]], "name": task["repo"]},
        [pathlib.Path(sudsy).parent],
    )
    text = report(fam, run, env)
    lint_n, fmt_n = count(fam, run, env)
    safe = fam.get("fix_safe", fam["fix"])
    unsafe = fam.get("fix_unsafe", safe)
    left_safe, left_unsafe = fix_round(safe, fam, run, env), fix_round(
        unsafe, fam, run, env
    )
    total = lint_n + fmt_n
    path, old, new = task["feedback"]
    apply_edits(run, [[path, old, new]])
    feedback = hook_feedback(arm, run, meta, path, sudsy, env).replace(
        str(run), "/work"
    )
    return {
        "report_tokens": tok(text),
        "findings": total,
        "fix_commands": len(safe),
        "commands": len(fam["check"]) * (2 if total else 1)
        + (len(safe) if total else 0),
        "fixed_safe": total - left_safe,
        "fixed_unsafe": total - left_unsafe,
        "left": left_unsafe,
        "feedback_tokens": tok(feedback),
    }


def ratio(a, b):
    return f"{a / b:.2f}" if b else "-"


def render(rows, header):
    lines = [
        "# Agent benchmark: deterministic numbers",
        "",
        "What each stack prints and needs on fixed scenarios, with no agent in the loop ([design](../design/agent-integration.md#step-1-the-agent-benchmark)). "
        "Latest values only; `scripts/agent-bench.sh --static --write` regenerates this file, and a second run on the same versions prints the same numbers.",
        "",
        *header,
        "",
        "- *report*: tokens of the output of the stack's check commands on the start tree (native: concise modes where the tool has one) and the findings in it (lint findings plus unformatted files).",
        "- *commands*: the check commands, the fix commands the stack documents, and the check again (the fix commands: native ruff `--fix` and `format`, ESLint `--fix` and Prettier, `shfmt -w`; Sudsy `fix`).",
        "- *fixed*: findings gone after the safe fix commands / after the unsafe ones too (native: ruff `--unsafe-fixes`; ESLint has no unsafe fixes); *left*: findings an edit has to remove.",
        "- *feedback*: tokens the post-edit hook shows after an edit that adds one finding to a file with old findings (native: every finding of the file; Sudsy: only the new one).",
        "- Ratios are Sudsy / native; below 1.00 means Sudsy prints less.",
        "",
    ]
    by_kind = {}
    for t, kind, res in rows:
        by_kind.setdefault(kind, []).append((t, res))
    lines += [
        "| Scenario | Class | report tokens (native / Sudsy) | findings | commands | fixed safe / unsafe | left | feedback tokens |",
        "| -------- | ----- | ------------------------------ | -------- | -------- | ------------------- | ---- | --------------- |",
    ]
    for t, kind, res in rows:
        n, s = res["native"], res["sudsy"]
        lines.append(
            f"| {t} | {kind} | {n['report_tokens']} / {s['report_tokens']} ({ratio(s['report_tokens'], n['report_tokens'])}) "
            f"| {n['findings']} / {s['findings']} | {n['commands']} / {s['commands']} "
            f"| {n['fixed_safe']} / {n['fixed_unsafe']} vs {s['fixed_safe']} / {s['fixed_unsafe']} | {n['left']} / {s['left']} "
            f"| {n['feedback_tokens']} / {s['feedback_tokens']} ({ratio(s['feedback_tokens'], n['feedback_tokens'])}) |"
        )
    lines += [
        "",
        "Per class (sum over the class's scenarios, Sudsy / native):",
        "",
        "| Class | scenarios | report tokens | commands | feedback tokens |",
        "| ----- | --------- | ------------- | -------- | --------------- |",
    ]
    for kind, items in by_kind.items():
        agg = {
            k: {
                m: sum(r[k][m] for _, r in items)
                for m in ("report_tokens", "commands", "feedback_tokens")
            }
            for k in ("native", "sudsy")
        }
        lines.append(
            f"| {kind} | {len(items)} | {ratio(agg['sudsy']['report_tokens'], agg['native']['report_tokens'])} "
            f"| {ratio(agg['sudsy']['commands'], agg['native']['commands'])} | {ratio(agg['sudsy']['feedback_tokens'], agg['native']['feedback_tokens'])} |"
        )
    lines += [
        "",
        "Reading the numbers (all printed by the script's own rows, none tuned):",
        "",
        "- Short reports: Sudsy prints one line per finding with a fix marker, the unformatted files in one line, a short summary and nothing else on a clean tree; it is at or below the native concise modes except where a native tool prints fewer findings.",
        "- Long reports and feedback: Sudsy collapses a long report by rule and shows the hook only the new finding; the native tools list every finding of the file (long-report: 20-40x fewer tokens).",
        "- Fixes: Sudsy fixes `prefer-const`, `no-var`, `no-extra-boolean-cast` and unused imports; its other lint rules have few fixes, so `fixed` can be lower than the native tools' on lint debt (`left` is what the agent edits by hand); formatting damage is fixed completely on both sides.",
        "- Commands: native counts one fix command per tool (ruff `--fix`, ruff format, ESLint, Prettier, shfmt); Sudsy has one `fix` and one `format`-in-`fix` command.",
    ]
    return "\n".join(lines) + "\n"


def versions(sudsy):
    cfg = repos()["repo"]
    pins = sorted(
        {
            p.split("==")[0] + " " + p.split("==")[1]
            for r in ("scn-py", "scn-multi")
            for p in cfg[r]["python"]
            if "==" in p
            and p.split("==")[0]
            in ("ruff", "yamllint", "hadolint-py", "shellcheck-py", "shfmt-py")
        }
    )
    ts = json.loads(
        (REPO_ROOT / "tools/agent-bench/scenarios/ts/tree/package.json").read_text()
    )["devDependencies"]
    ts_pins = [
        f"{k} {v}"
        for k, v in ts.items()
        if k in ("eslint", "prettier", "typescript-eslint")
    ]
    sv = subprocess.run(
        [sudsy, "--version"], capture_output=True, text=True
    ).stdout.strip()
    sha = subprocess.run(
        ["git", "rev-parse", "--short=10", "HEAD:crates"],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
    ).stdout.strip()
    st = lock()["static"]
    return [
        f"- Sudsy: {sv}, `crates/` tree {sha} (release build).",
        f"- Native tools: {', '.join(pins + ts_pins)}.",
        f"- Tokenizer: `{st['encoding']}` of {st['package']}, a stand-in (Claude's own is not public); only ratios and trends are meant.",
        f"- Machine: {platform.machine()} {platform.system()}, Python {platform.python_version()}; the counts do not depend on it.",
    ]


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--sudsy", required=True)
    ap.add_argument(
        "--write",
        action="store_true",
        help="write docs/ai/performance/agent-numbers.md",
    )
    ap.add_argument("tasks", nargs="*")
    a = ap.parse_args()
    tok = tokenizer()
    import fetch

    fetch.main(sorted({load_task(VERSION, t)["repo"] for t in task_ids(VERSION)}))
    root = work_root() / "static"
    rows = []
    for t in a.tasks or task_ids(VERSION):
        task = load_task(VERSION, t)
        res = {
            stack: measure(task, arm, str(pathlib.Path(a.sudsy).resolve()), root, tok)
            for stack, arm in STACKS.items()
        }
        rows.append((t, task["kind"], res))
        print(t, json.dumps(res), flush=True)
    text = render(rows, versions(a.sudsy))
    if a.write:
        with open(DOC, "w", newline="\n") as f:
            f.write(text)
        # the repo's own check (gate.sh, with this release) wants the file formatted
        subprocess.run(
            ["npx", "--yes", lock()["static"]["formatter"], "format", str(DOC)],
            check=True,
            capture_output=True,
        )
        print(f"wrote {DOC}")


if __name__ == "__main__":
    main()
