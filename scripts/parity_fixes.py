"""The fix share of a coverage run (`COVERAGE_FIXES=1 scripts/parity.sh coverage <tool>`; docs/ai/development/parity.md, "Fix share").

On the findings both sides report (the covered pairs of the coverage run: the tool's finding and a report of the mapped Sudsy rule on its
line) it counts, for Sudsy and for the tool:
- what each offers: Sudsy by the `fixes[].kind` of the report on the line; the tool by the class of the upstream rule in
  docs/ai/parity/fixability/<tool>.yaml (`safe`, `unsafe`, `suggestion`, `no`; a rule that file does not list is `unknown`);
- what each really fixes: a copy of the corpus is fixed (`sudsy fix`, `sudsy fix --unsafe`; the tool's own fixer, the `fix` entry of
  scripts/parity_tools.json) and checked again by the tool, the yardstick of both sides. A pair counts as fixed when the tool reports
  fewer findings of its rule in that file afterwards: per file and upstream rule, as many pairs as the drop in findings, at most. A file the
  tool can no longer read counts as nothing fixed and is listed (`broken`). A tool with no `fix` entry has no such count.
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


def drops(before, after, broken=()):
    """(file, rule) -> findings fewer afterwards; none in a file the tool can no longer read."""
    return {
        k: 0 if k[0] in broken else max(0, n - after.get(k, 0))
        for k, n in before.items()
    }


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


def checked_after(work, name, fix, rerun):
    """`(counts, broken)` of the tool's check (`rerun(folder)`: `(findings, unreadable files)`) on a copy of `work` after `fix(copy)` ran on it:
    `(file, rule) -> count` and the files the tool cannot read there."""
    copy = work.parent / name
    shutil.rmtree(copy, ignore_errors=True)
    shutil.copytree(work, copy)
    fix(copy)
    (copy / "sudsy.yaml").unlink(
        missing_ok=True
    )  # the tool does not see Sudsy's config
    found, broken = rerun(copy)
    shutil.rmtree(copy, ignore_errors=True)
    return collections.Counter((f[0], f[1]) for f in found), set(broken)


def sudsy_fix(sudsy, config, unsafe):
    """A `fix(folder)` that runs `sudsy fix [--unsafe]` with the coverage config."""

    def run(copy):
        (copy / "sudsy.yaml").write_text(json.dumps(config), encoding="utf-8")
        subprocess.run(
            [
                sudsy,
                "fix",
                *(["--unsafe"] if unsafe else []),
                "--format",
                "concise",
                ".",
            ],
            cwd=copy,
            capture_output=True,
            text=True,
            encoding="utf-8",
            check=False,
        )

    return run


def tool_fix(fix, kind, run_fix):
    """A `fix(folder)` that runs the tool's fixer (`fix[kind]`), or None for a tool without one."""
    if not fix or kind not in fix:
        return None

    def run(copy):
        (copy / "sudsy.yaml").unlink(missing_ok=True)
        run_fix(copy, fix[kind])

    return run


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
    before = collections.Counter((f[0], f[1]) for f in ctx["found"])
    key = lambda p: (p["file"], p["rule"])
    rerun = ctx["rerun"]
    after, broken = {}, {"sudsy": set(), "reference": set()}
    for kind, unsafe in (("safe", False), ("unsafe", True)):
        after[("sudsy", kind)] = checked_after(
            work, "fixcopy-sudsy", sudsy_fix(sudsy, config, unsafe), rerun
        )
        fixer = tool_fix(ctx["fix"], kind, ctx["run_fix"])
        after[("reference", kind)] = (
            checked_after(work, "fixcopy-tool", fixer, rerun) if fixer else None
        )
    if after[("reference", "unsafe")] is None:
        after[("reference", "unsafe")] = after[("reference", "safe")]
    if none:  # no fixer: nothing is fixed
        after[("reference", "safe")] = after[("reference", "unsafe")] = (before, set())
    pair_files = {p["file"] for p in pairs}
    fixed = {}
    for side, kind in after:
        got = after[(side, kind)]
        if got is None:
            fixed[(side, kind)] = None
            continue
        counts, unreadable = got
        broken[side] |= unreadable & pair_files
        fixed[(side, kind)] = fixed_pairs(pairs, key, drops(before, counts, unreadable))
    s_safe, s_all = fixed[("sudsy", "safe")], fixed[("sudsy", "unsafe")]
    t_safe, t_all = fixed[("reference", "safe")], fixed[("reference", "unsafe")]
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
            "broken": sorted(broken["sudsy"]),
        },
        "reference": {
            "offers-safe": count("tool", "safe"),
            "offers-unsafe": count("tool", "safe", "unsafe"),
            "suggestion": count("tool", "suggestion"),
            "unknown": count("tool", "unknown"),
            "fixes-safe": sum(t_safe.values()) if t_safe is not None else None,
            "fixes-unsafe": sum(t_all.values()) if t_all is not None else None,
            "broken": sorted(broken["reference"]),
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
    for side, name in ((s, "Sudsy"), (t, result["tool"])):
        if side["broken"]:  # a bug: the fixer left a file the tool cannot read
            print(
                f"  BUG: {result['tool']} cannot read {len(side['broken'])} file(s) after {name} fixed them, counted as nothing fixed: {', '.join(side['broken'][:10])}"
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
    for side in ("sudsy", "reference"):  # `broken` only where there is one
        body[side] = {k: v for k, v in body[side].items() if k != "broken" or v}
    lines = [
        head,
        yaml.safe_dump(body, sort_keys=False, default_flow_style=None, width=1000),
        f"main: {json.dumps(main)}\n",  # quoted: a revision such as 219e8438 reads as a float otherwise
    ]
    lines.append(
        "rules:\n"
        + "".join(
            f"  {json.dumps(k)}: {json.dumps(v)}\n" for k, v in result["rules"].items()
        )
    )
    path.write_text("".join(lines), encoding="utf-8", newline="\n")
    print(f"fix share: written {path.relative_to(ROOT)}")
