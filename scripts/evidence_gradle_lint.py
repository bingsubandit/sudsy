"""Lint leg of the Gradle evidence (docs/ai/design/gradle.md, no-reference-tool.md section 4): every rule on the capped corpus.

Usage: python3 -I scripts/evidence_gradle_lint.py <sudsy-binary> <work-dir> [<npm-groovy-lint json>]
Copies the capped corpus (evidence_gradle.py) to <work-dir>/corpus, runs `sudsy lint --format json` with `preset:gradle/modern`
(every rule on), prints findings, files and projects per rule, and for the CodeNarc rules the share of npm-groovy-lint's
findings (the json of evidence_gradle_nlg.sh, default config) that the mapped rule reports on the same line. Writes
<work-dir>/precision-sample.md: up to 50 findings per rule (random.Random(SEED), seed fixed), each with its line, for a reader
that did not write the rule to judge.
"""
import json
import random
import shutil
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence
import evidence_gradle as mod

CODENARC = {
    "UnusedVariable": "unused-variable",
    "UnusedImport": "unused-import",
    "GStringExpressionWithinString": "no-interpolation-in-single-quotes",
    "GStringAsMapKey": "no-gstring-map-key",
    "DeadCode": "no-dead-code",
    "EmptyIfStatement": "no-empty-if",
    "BitwiseOperatorInConditional": "no-bitwise-in-condition",
    "ConstantAssertExpression": "no-constant-assert",
}
SAMPLE = 50
SEED = 20261204

binary, work = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
nlg = Path(sys.argv[3]) if len(sys.argv) > 3 else None
corpus = evidence.files(mod)
shutil.rmtree(work / "corpus", ignore_errors=True)
for proj, name, f in corpus:
    dest = work / "corpus" / name.split("/", 1)[1]
    dest.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(f, dest)
(work / "corpus" / ".gitignore").write_text("!*\n")
(work / "sudsy.yaml").write_text("extends: [preset:gradle/modern]\n")
run = subprocess.run([str(binary), "lint", "--format", "json", "corpus"], cwd=work, capture_output=True, text=True)
found = json.loads(run.stdout[run.stdout.index("{"):])["diagnostics"]
project = {name.split("/", 1)[1]: proj for proj, name, _ in corpus}
rules = defaultdict(list)
for d in found:
    rules[d["rule"]].append((d["path"].removeprefix("corpus/"), d["range"]["start"]["line"], d["message"]))
print(f"{len(corpus)} files, {len(found)} findings\n\n| rule | findings | files | projects |\n|---|---|---|---|")
for r, items in sorted(rules.items()):
    print(f"| {r} | {len(items)} | {len({p for p, _, _ in items})} | {len({project.get(p) for p, _, _ in items})} |")
if nlg:
    ref = defaultdict(set)
    for path, v in json.loads(nlg.read_text())["files"].items():
        rel = path.split("/gradle-eval/corpus/", 1)[1]
        for e in v["errors"]:
            if e["rule"] in CODENARC:
                ref[e["rule"]].add((rel, e["line"]))
    print("\n| CodeNarc rule | its findings | same line in Sudsy | Sudsy rule findings |\n|---|---|---|---|")
    for cn, ours in CODENARC.items():
        mine = {(p, l) for p, l, _ in rules.get(ours, [])}
        hit = len(ref[cn] & mine)
        print(f"| {cn} | {len(ref[cn])} | {hit} | {len(rules.get(ours, []))} |")
        for p, l in sorted(ref[cn] - mine):
            print(f"  missed: {p}:{l}")
rnd = random.Random(SEED)
lines = ["# Precision sample of the Gradle rules (up to 50 findings per rule, seeded)\n"]
for r, items in sorted(rules.items()):
    pick = rnd.sample(items, min(SAMPLE, len(items)))
    lines.append(f"\n## {r} ({len(items)} findings, {len(pick)} sampled)\n")
    for p, l, m in sorted(pick):
        text = (work / "corpus" / p).read_text(encoding="utf-8", errors="replace").split("\n")
        ctx = "\n".join(f"    {i + 1}: {text[i]}" for i in range(max(0, l - 3), min(len(text), l + 2)))
        lines.append(f"- `{p}:{l}`: {m}\n{ctx}\n")
(work / "precision-sample.md").write_text("\n".join(lines), encoding="utf-8")
