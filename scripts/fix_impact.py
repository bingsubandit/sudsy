#!/usr/bin/env python3
"""Findings per rule on real repositories, for the fix ranking (docs/ai/rules/fixes.md). Called by scripts/fix-impact.sh.

  fix_impact.py conf MODE DIR   write DIR/sudsy.yaml: every rule of the registry at warn (MODE `all`), or on top of
                                the presets of every reference tool (MODE `preset`)
  fix_impact.py sum LINT.json OUT.json CLONE   findings per rule of one repository, and up to SAMPLES findings per rule
                                with their source lines (read from CLONE)
  fix_impact.py merge ROOT      docs/ai/rules/fix-impact.tsv from ROOT/*.all.json and ROOT/*.preset.json

A repository counts for at most CAP findings of a rule in the impact number, so that one project does not decide the
ranking. A rule with no finding in mode `all` takes the figures of mode `preset` (column `mode`).
"""

import collections
import json
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
RULES = ROOT / "docs/ai/rules/rules.json"
OUT = ROOT / "docs/ai/rules/fix-impact.tsv"
CAP = 200
SAMPLES = 12


def registry():
    return json.loads(RULES.read_text())["rules"]


def conf(mode, folder):
    rules = registry()
    lines = []
    if mode == "preset":
        presets = sorted({p for r in rules for p in r["presets"]})
        lines += ["extends:"] + [f"  - preset:{p}" for p in presets]
    lines += ["lint:", "  rules:"] + [f"    {r['id']}: warn" for r in rules]
    pathlib.Path(folder, "sudsy.yaml").write_text("\n".join(lines) + "\n", newline="\n")


def summarize(lint, out, clone):
    try:
        data = json.loads(pathlib.Path(lint).read_text() or "{}")
    except json.JSONDecodeError:
        data = {}
    by_rule = collections.defaultdict(list)
    for d in data.get("diagnostics", []):
        by_rule[d.get("rule")].append(d)
    samples = {}
    for rule, ds in by_rule.items():
        k = min(SAMPLES, len(ds))
        picks = [ds[0]] if k == 1 else [ds[round(i * (len(ds) - 1) / (k - 1))] for i in range(k)]
        for d in picks:
            line = d.get("range", {}).get("start", {}).get("line", 1)
            try:
                src = (pathlib.Path(clone) / d["path"]).read_text(errors="replace").splitlines()
            except OSError:
                src = []
            samples.setdefault(rule, []).append(
                {"path": d["path"], "line": line, "message": d.get("message"), "context": [x[:200] for x in src[max(0, line - 2) : line + 1]]}
            )
    counts = {r: len(ds) for r, ds in by_rule.items()}
    pathlib.Path(out).write_text(json.dumps({"rules": counts, "samples": samples}))


def merge(root):
    root = pathlib.Path(root)
    totals = {}
    for mode in ("all", "preset"):
        t = collections.defaultdict(lambda: [0, 0, 0])
        for f in sorted(root.glob(f"*.{mode}.json")):
            for rule, n in json.loads(f.read_text())["rules"].items():
                if rule is None:
                    continue
                t[rule][0] += n
                t[rule][1] += 1
                t[rule][2] += min(n, CAP)
        totals[mode] = t
    rows = []
    for r in registry():
        rid = r["id"]
        mode, (n, repos, impact) = "all", totals["all"].get(rid, [0, 0, 0])
        if n == 0 and totals["preset"].get(rid, [0, 0, 0])[0]:
            mode, (n, repos, impact) = "preset", totals["preset"][rid]
        rows.append((rid, n, repos, impact, mode if n else "-"))
    rows.sort(key=lambda x: (-x[3], x[0]))
    OUT.write_text("rule\tfindings\trepos\timpact\tmode\n" + "".join("\t".join(map(str, x)) + "\n" for x in rows), newline="\n")
    print(f"{len(rows)} rules, {sum(1 for x in rows if x[1])} with findings")


if __name__ == "__main__":
    cmd, args = sys.argv[1], sys.argv[2:]
    {"conf": conf, "sum": summarize, "merge": merge}[cmd](*args)
