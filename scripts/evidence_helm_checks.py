"""Lint checklist and precision sample of the Helm evidence (docs/ai/design/helm.md, docs/ai/development/no-reference-tool.md section 4).

Usage: python3 -I scripts/evidence_helm_checks.py <sudsy binary> [<sample file>]

Part 1: every checklist entry runs its smallest bad and good example through `sudsy lint`; the entry counts when the named rule reports
the bad one and not the good one. Part 2: the corpus (tests/conformance/fetch-helm-corpus.sh) with the rules on: findings, files and
projects per rule, and (with a sample file) up to 50 random findings per rule (seed 20261204) with their source lines, for a reader that
did not write the rules.
"""

import json
import random
import subprocess
import sys
import tempfile
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CORPUS = ROOT / "tests/conformance/corpus/helm"
SEED = 20261204
RULES = [
    "undefined-function",
    "prefer-include",
    "no-removed-helm2-object",
    "namespace-define-name",
    "unmatched-end",
]
CONFIG = "lint:\n  rules:\n    prefer-include: warn\n"

# (entry, source, rule, bad, good). rule None: planned, no rule yet (left in the denominator).
ENTRIES = [
    (
        "action not closed",
        "text/template parse.go `unclosed action`",
        "syntax-error",
        "a: {{ .x\n",
        "a: {{ .x }}\n",
    ),
    (
        "block not closed",
        "text/template parse.go `unexpected EOF` in `if`, `range`, `with`, `define`",
        "syntax-error",
        "{{ if .x }}\na: 1\n",
        "{{ if .x }}\na: 1\n{{ end }}\n",
    ),
    (
        "`end` or `else` with no open block",
        "text/template parse.go `unexpected {{end}}`",
        "unmatched-end",
        "a: 1\n{{ end }}\n",
        "{{ if .x }}\na: 1\n{{ end }}\n",
    ),
    (
        "hyphen in a field name",
        "text/template parse.go `bad character U+002D`; Helm values guide: use `index .Values \"a-b\"`",
        "syntax-error",
        "a: {{ .Values.a-b }}\n",
        'a: {{ index .Values "a-b" }}\n',
    ),
    (
        "quoted character constant of several characters",
        "text/template lex.go `unterminated character constant`; `helm template` on the corpus",
        "syntax-error",
        "a: {{ 'ab' }}\n",
        'a: {{ "ab" }}\n',
    ),
    (
        "function that does not exist",
        "text/template parse.go `function \"x\" not defined`; Sprig and Helm function lists",
        "undefined-function",
        "a: {{ mail .Values.a }}\n",
        "a: {{ quote .Values.a }}\n",
    ),
    (
        "`.Release.Time` and `.Capabilities.TillerVersion` (Helm 2 only)",
        "Helm 3 built-in objects (docs.helm.sh chart_template_guide/builtin_objects)",
        "no-removed-helm2-object",
        "a: {{ .Release.Time }}\n",
        "a: {{ now }}\n",
    ),
    (
        "`template` instead of `include`",
        "Helm chart template guide, named templates: `include` can be piped",
        "prefer-include",
        'a: {{ template "x.l" . }}\n',
        'a: {{ include "x.l" . | nindent 2 }}\n',
    ),
    (
        "named template with no chart prefix",
        "Helm chart best practices, templates: names are global, namespace them",
        "namespace-define-name",
        '{{- define "fullname" -}}\nx\n{{- end }}\n',
        '{{- define "app.fullname" -}}\nx\n{{- end }}\n',
    ),
    (
        "bare `.Values` inside `with` or `range` (the dot is rebound)",
        "Helm chart template guide, variables: `$.Values`",
        None,
        "{{ with .Values.a }}\nb: {{ .Values.b }}\n{{ end }}\n",
        "{{ with .Values.a }}\nb: {{ $.Values.b }}\n{{ end }}\n",
    ),
]


def lint(sudsy, root, paths):
    run = subprocess.run(
        [sudsy, "lint", "--format", "json", *paths],
        cwd=root,
        capture_output=True,
        text=True,
        encoding="utf-8",
        env={"SUDSY_ENABLE_ALL_LANGUAGES": "1", "PATH": "/usr/bin:/bin"},
        check=False,
    )
    return json.loads(run.stdout[run.stdout.index("{") :])["diagnostics"]


def checklist(sudsy):
    ok = 0
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "templates").mkdir()
        (root / "sudsy.yaml").write_text(CONFIG, encoding="utf-8", newline="\n")
        print("| entry | source | rule | bad | good |\n|---|---|---|---|---|")
        for entry, source, rule, bad, good in ENTRIES:
            (root / "templates/bad.yaml").write_text(bad, encoding="utf-8", newline="\n")
            (root / "templates/good.yaml").write_text(good, encoding="utf-8", newline="\n")
            found = lint(sudsy, root, ["templates"])
            hit = lambda f: any(d["rule"] == rule for d in found if d["path"].endswith(f))
            got = rule is not None and hit("bad.yaml") and not hit("good.yaml")
            ok += got
            print(f"| {entry} | {source} | {rule or 'planned'} | {'reported' if rule and hit('bad.yaml') else 'no'} | {'silent' if not (rule and hit('good.yaml')) else 'reported'} |")
    print(f"\nchecklist: {ok} of {len(ENTRIES)} = {100 * ok / len(ENTRIES):.1f}%\n")


def corpus(sudsy, sample):
    (CORPUS / "sudsy.yaml").write_text(CONFIG, encoding="utf-8", newline="\n")
    found = lint(sudsy, CORPUS, ["."])
    by = defaultdict(list)
    for d in found:
        by[d["rule"]].append(d)
    print("| rule | findings | files | projects |\n|---|---|---|---|")
    for rule in RULES + ["syntax-error"]:
        ds = by.get(rule, [])
        files = {d["path"] for d in ds}
        projects = {p.lstrip("./").split("/")[0] for p in files}
        print(f"| {rule} | {len(ds)} | {len(files)} | {len(projects)} |")
    other = sorted(set(by) - set(RULES) - {"syntax-error"})
    print(f"\nother rules with findings under the same config: {', '.join(other) or 'none'}")
    if sample:
        rng = random.Random(SEED + 3)
        lines = []
        for rule in RULES:
            ds = sorted(by.get(rule, []), key=lambda d: (d["path"], d["range"]["start"]["line"]))
            for d in rng.sample(ds, min(50, len(ds))):
                path = CORPUS / d["path"]
                src = path.read_text(encoding="utf-8", errors="replace").splitlines()
                n = d["range"]["start"]["line"]
                lo = max(0, n - 3)
                ctx = " / ".join(s.strip() for s in src[lo : n + 1])
                lines.append(f"{rule}\t{d['path'].lstrip('./')}:{n}\t{ctx[:300]}")
        Path(sample).write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
        print(f"sample: {len(lines)} findings in {sample}")


def main():
    sudsy = sys.argv[1]
    checklist(sudsy)
    corpus(sudsy, sys.argv[2] if len(sys.argv) > 2 else None)


if __name__ == "__main__":
    main()
