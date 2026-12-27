"""The fix share of a coverage run (`COVERAGE_FIXES=1 scripts/parity.sh coverage <tool>`; docs/ai/development/parity.md, "Fix share").

On the findings both sides report (the covered pairs of the coverage run: the tool's finding and a report of the mapped Sudsy rule on its
line) it counts, for Sudsy and for the tool:
- what each offers: Sudsy by the `fixes[].kind` of the report on the line; the tool by the class of the upstream rule in
  docs/ai/parity/fixability/<tool>.yaml (`safe`, `unsafe`, `suggestion`, `no`; a rule that file does not list is `unknown`);
- what each really fixes: a copy of the corpus is fixed (`sudsy fix`, `sudsy fix --unsafe`; the tool's own fixer, the `fix` entry of
  scripts/parity_tools.json) and checked again. A pair counts as fixed when the file has fewer findings of that rule afterwards: per file
  and rule, as many pairs as the drop in findings, at most. A tool with no `fix` entry has no such count.
`--unsafe` columns include the safe ones; a suggestion counts only where the rule has no safe or unsafe fix."""

import collections
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

import yaml

import parity_coverage

ROOT = Path(__file__).resolve().parent.parent
RANK = {"safe": 3, "unsafe": 2, "suggestion": 1}
NEVER = {"format": "regex", "pattern": r"(?!)"}  # a fixer's own report is not read


def tool_classes(catalog):
    """`(classes, none)`: upstream rule id -> set of `safe`, `unsafe`, `suggestion` (empty: no fixer for it) from fixability/<tool>.yaml;
    `none` is the evidence of a tool with no fixer at all. A rule that is not listed is not in `classes` (unknown)."""
    path = ROOT / "docs/ai/parity/fixability" / f"{catalog}.yaml"
    if not path.exists():  # the tool offers no data: every rule is unknown
        return {}, None
    data = yaml.safe_load(path.read_text(encoding="utf-8"))
    return {
        str(k): set() if v == "no" else set(v.split("+"))
        for k, v in (data.get("rules") or {}).items()
    }, data.get("none")


def sudsy_class(kinds):
    """The best fix kind of a report: `safe`, `unsafe`, `suggestion` or None."""
    return max(kinds, key=RANK.get, default=None)


def best(classes):
    """The class a pair counts under: its best fix (safe, unsafe, suggestion) or `no`."""
    return max(classes, key=RANK.get, default="no")


def lookup(classes, rule, prefix):
    """The class set of an upstream rule as the findings name it (a plugin prefix is not in the catalog's ids), or None."""
    for name in (rule, rule.removeprefix(prefix), rule.rsplit("/", 1)[-1]):
        if name in classes:
            return classes[name]
    return None


def drops(before, after):
    """(file, rule) -> findings fewer afterwards."""
    return {k: max(0, n - after.get(k, 0)) for k, n in before.items()}


def fixed_pairs(pairs, key, drop):
    """The number of pairs fixed per upstream rule: of each (file, key) group as many as its drop, at most."""
    out = collections.Counter()
    groups = collections.defaultdict(list)
    for p in pairs:
        groups[key(p)].append(p)
    for k, group in groups.items():
        for p in group[: drop.get(k, 0)]:
            out[p["rule"]] += 1
    return out


def sudsy_counts(sudsy, work, config, file_of, aliases):
    """`(file, rule) -> count` and `(file, rule, line) -> kinds` of `sudsy lint` in `work` with the coverage config."""
    (work / "sudsy.yaml").write_text(json.dumps(config), encoding="utf-8")
    out = subprocess.run(
        [sudsy, "lint", "--format", "json", "."],
        cwd=work,
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=False,
    ).stdout
    counts, kinds = collections.Counter(), collections.defaultdict(set)
    for d in json.loads(out)["diagnostics"]:
        rule, file = aliases.get(d["rule"], d["rule"]), file_of(d["path"])
        counts[(file, rule)] += 1
        for line in {d["range"]["start"]["line"]} | (
            {0} if d["range"]["start"]["offset"] == 0 else set()
        ):
            kinds[(file, rule, line)] |= {f["kind"] for f in d.get("fixes", [])}
    return counts, kinds


def sudsy_fixed(sudsy, work, config, file_of, aliases, unsafe):
    """`(file, rule) -> count` after `sudsy fix [--unsafe]` on a copy of `work`."""
    copy = work.parent / "fixcopy-sudsy"
    shutil.rmtree(copy, ignore_errors=True)
    shutil.copytree(work, copy)
    (copy / "sudsy.yaml").write_text(json.dumps(config), encoding="utf-8")
    subprocess.run(
        [sudsy, "fix", *(["--unsafe"] if unsafe else []), "--format", "concise", "."],
        cwd=copy,
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=False,
    )
    counts, _ = sudsy_counts(sudsy, copy, config, file_of, aliases)
    shutil.rmtree(copy, ignore_errors=True)
    return counts


def tool_fixed(fix, kind, work, run_fix, rerun):
    """`(file, rule) -> count` of the tool's findings after its fixer (`fix[kind]`) ran on a copy of `work`; None without a fixer."""
    if not fix or kind not in fix:
        return None
    copy = work.parent / "fixcopy-tool"
    shutil.rmtree(copy, ignore_errors=True)
    shutil.copytree(work, copy)
    (copy / "sudsy.yaml").unlink(missing_ok=True)
    run_fix(copy, fix[kind])
    counts = collections.Counter((f[0], f[1]) for f in rerun(copy))
    shutil.rmtree(copy, ignore_errors=True)
    return counts


def run_spec_fix(tool, spec, prefix, exe, rules):
    """A `run_fix(folder, tokens)` for a tool of the coverage entries: its check command with `{check}` replaced by the entry's command."""

    def run(folder, tokens):
        command = []
        for t in tokens:
            command += spec["command"] if t == "{check}" else [t]
        fixer = {
            **spec,
            "command": command,
            "parse": NEVER,
            "ok_codes": list(range(256)),
            "chunk": spec.get("chunk", 200),
        }
        with open(os.devnull, "w") as quiet:
            real, sys.stderr = sys.stderr, quiet
            try:
                parity_coverage.findings(
                    tool, fixer, prefix, folder, exe, rules, copy=False
                )
            finally:
                sys.stderr = real

    return run


def measure(tool, catalog, version, ctx):
    """The fix share of one tool. `ctx`: `pairs` (dicts `file`, `rule`, `target`, `line`, `last`), `found` (the tool's findings,
    `(file, rule, message, line)`), `work`, `sudsy`, `config` (the coverage config of Sudsy), `file_of`, `aliases`, `prefix` (plugin prefix
    of the rule ids), `also` (catalogs of other tools whose rules it runs), `fix` (the tool's `fix` entry or None), `run_fix`, `rerun`."""
    classes, none = tool_classes(catalog)
    for other in ctx.get("also", []):  # the tool runs another tool's rules too (typescript-eslint: ESLint's)
        classes = {**tool_classes(other)[0], **classes}
    work, sudsy, config = ctx["work"], ctx["sudsy"], ctx["config"]
    file_of, aliases = ctx["file_of"], ctx["aliases"]
    _, kinds = sudsy_counts(sudsy, work, config, file_of, aliases)
    pairs = ctx["pairs"]
    for p in pairs:
        offered = set()
        for line in range(p["line"], p["last"] + 1):
            offered |= kinds.get((p["file"], p["target"], line), set())
        p["sudsy"] = sudsy_class(offered) or "no"
        known = lookup(classes, p["rule"], ctx["prefix"])
        p["tool"] = "no" if none else "unknown" if known is None else best(known)
    before_s, _ = sudsy_counts(sudsy, work, config, file_of, aliases)
    after_safe = sudsy_fixed(sudsy, work, config, file_of, aliases, False)
    after_all = sudsy_fixed(sudsy, work, config, file_of, aliases, True)
    s_key = lambda p: (p["file"], p["target"])
    s_safe = fixed_pairs(pairs, s_key, drops(before_s, after_safe))
    s_all = fixed_pairs(pairs, s_key, drops(before_s, after_all))
    before_t = collections.Counter((f[0], f[1]) for f in ctx["found"])
    t_key = lambda p: (p["file"], p["rule"])
    t_after = {
        k: tool_fixed(ctx["fix"], k, work, ctx["run_fix"], ctx["rerun"])
        for k in ("safe", "unsafe")
    }
    if t_after["unsafe"] is None:
        t_after["unsafe"] = t_after["safe"]
    if none:  # no fixer: nothing is fixed
        t_after = {"safe": before_t, "unsafe": before_t}
    t_safe = (
        fixed_pairs(pairs, t_key, drops(before_t, t_after["safe"]))
        if t_after["safe"] is not None
        else None
    )
    t_all = (
        fixed_pairs(pairs, t_key, drops(before_t, t_after["unsafe"]))
        if t_after["unsafe"] is not None
        else None
    )
    rules = collections.defaultdict(lambda: {"pairs": 0, "sudsy": "no", "tool": "no"})
    for p in pairs:
        r = rules[p["rule"]]
        r["pairs"] += 1
        r["sudsy"], r["tool"] = p["sudsy"], p["tool"]
    count = lambda side, *classes: sum(p[side] in classes for p in pairs)
    return {
        "tool": catalog,
        "version": version,
        "pairs": len(pairs),
        "sudsy": {
            "offers-safe": count("sudsy", "safe"),
            "offers-unsafe": count("sudsy", "safe", "unsafe"),
            "suggestion": count("sudsy", "suggestion"),
            "fixes-safe": sum(s_safe.values()),
            "fixes-unsafe": sum(s_all.values()),
        },
        "reference": {
            "offers-safe": count("tool", "safe"),
            "offers-unsafe": count("tool", "safe", "unsafe"),
            "suggestion": count("tool", "suggestion"),
            "unknown": count("tool", "unknown"),
            "fixes-safe": sum(t_safe.values()) if t_safe is not None else None,
            "fixes-unsafe": sum(t_all.values()) if t_all is not None else None,
        },
        "rules": {
            k: [
                v["pairs"],
                v["sudsy"],
                v["tool"],
                s_all.get(k, 0),
                t_all.get(k, 0) if t_all is not None else None,
            ]
            for k, v in sorted(rules.items(), key=lambda kv: (-kv[1]["pairs"], kv[0]))
        },
    }


def report(result):
    s, t = result["sudsy"], result["reference"]
    pct = lambda n: "n/a" if n is None else f"{100 * n / result['pairs']:.1f}%" if result[
        "pairs"
    ] else "-"
    print(f"fix share, {result['pairs']} findings both report:")
    print(
        f"  Sudsy: offers safe {pct(s['offers-safe'])}, with unsafe {pct(s['offers-unsafe'])}, suggestion {pct(s['suggestion'])}; fixes safe {pct(s['fixes-safe'])}, with unsafe {pct(s['fixes-unsafe'])}"
    )
    print(
        f"  {result['tool']}: offers safe {pct(t['offers-safe'])}, with unsafe {pct(t['offers-unsafe'])}, suggestion {pct(t['suggestion'])}, unknown {pct(t['unknown'])}; fixes safe {pct(t['fixes-safe'])}, with unsafe {pct(t['fixes-unsafe'])}"
    )
    gaps = [
        (k, v)
        for k, v in result["rules"].items()
        if v[2] in ("safe", "unsafe") and v[1] == "no"
    ]
    print(
        "  the tool fixes, Sudsy offers no fix: "
        + (", ".join(f"{k} {v[0]}" for k, v in gaps[:10]) or "none")
    )


def write(tool, result, main):
    path = ROOT / "tests/parity" / tool / "fix-share.yaml"
    head = (
        "# The fix share of the coverage run (COVERAGE_FIXES=1 COVERAGE_WRITE=1 scripts/parity.sh coverage <tool>; scripts/parity_fixes.py).\n"
        "# rules: upstream rule -> [findings both report, Sudsy offers, tool offers, Sudsy fixed (with unsafe), tool fixed (with unsafe)]\n"
    )
    body = {k: v for k, v in result.items() if k != "rules"}
    lines = [
        head,
        yaml.safe_dump(
            {**body, "main": main}, sort_keys=False, default_flow_style=None, width=1000
        ),
    ]
    lines.append(
        "rules:\n"
        + "".join(
            f"  {json.dumps(k)}: {json.dumps(v)}\n" for k, v in result["rules"].items()
        )
    )
    path.write_text("".join(lines), encoding="utf-8", newline="\n")
    print(f"fix share: written {path.relative_to(ROOT)}")
