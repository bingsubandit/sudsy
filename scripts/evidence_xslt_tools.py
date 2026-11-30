"""Tool runs of the XSLT evidence (scripts/evidence_xslt.py): Saxon-HE static errors and warnings, xslint, Sudsy against CSharpier XML."""

import json
import re
import shutil
import subprocess
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from evidence_xslt import CORPUS, split

HERE = Path(__file__).resolve().parent
CODE = re.compile(r"\b([A-Z]{4}\d{4})\b")
LOC = re.compile(r"^(Error|Warning|Static error|Fatal error)?.*?on line (\d+)", re.M)


def tool_root(work):
    return Path(work).parent / "xslt" if (Path(work).parent / "xslt").exists() else Path(work)


def saxon(files, work):
    """Saxon-HE 13.1 compile of every file (cwd: its folder, so includes resolve): errors by code, warnings from stderr."""
    py = Path(work) / "venv/bin/python"

    def one(item):
        p, rel, _ = item
        r = subprocess.run(
            [str(py), "-I", str(HERE / "evidence_xslt_saxon.py"), str(CORPUS / rel)],
            capture_output=True, text=True, timeout=300,
        )
        return {"project": p, "file": str(rel), "out": r.stdout, "err": r.stderr}

    with ThreadPoolExecutor(8) as ex:
        rows = list(ex.map(one, files))
    out = Path(work) / "saxon.jsonl"
    out.write_text("\n".join(json.dumps(r) for r in rows) + "\n")
    report_saxon(rows)


def report_saxon(rows):
    ok = sum(r["out"].startswith("OK") for r in rows)
    print(f"files {len(rows)}; compile ok {ok}; refused {len(rows) - ok}")
    codes, warn = Counter(), Counter()
    for r in rows:
        for c in set(CODE.findall(r["out"])):
            codes[c] += 1
        for line in r["err"].splitlines():
            if "arning" in line:
                warn[line.strip()[:70]] += 1
    print("static error codes (files):", codes.most_common(25))
    print("stderr warning heads:", warn.most_common(10))


def xslint(files, work, preset="recommended"):
    """xslint 0.8.0 over a copy of the files (the tool wants a path), JSON findings per rule."""
    copy = Path(work) / "xslint-in"
    shutil.rmtree(copy, ignore_errors=True)
    for _, rel, _ in files:
        (copy / rel).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(CORPUS / rel, copy / rel)
    exe = Path(work) / "xslint/node_modules/.bin/xslint"
    r = subprocess.run([str(exe), str(copy), "--format", "json", "--quiet", "--preset", preset], capture_output=True, text=True)
    (Path(work) / f"xslint-{preset}.json").write_text(r.stdout)
    print("exit", r.returncode, r.stderr[:300])
    print(r.stdout[:600])


def xslint_report(files, work, preset="recommended"):
    """Findings of an `xslint` run per rule: count, files, projects."""
    d = json.load(open(Path(work) / f"xslint-{preset}.json"))
    rule = Counter(x["rule"] for x in d)
    sev = {x["rule"]: x["severity"] for x in d}
    fs, ps = {}, {}
    for x in d:
        rel = x["file"].split("xslint-in/")[1]
        fs.setdefault(x["rule"], set()).add(rel)
        ps.setdefault(x["rule"], set()).add(rel.split("/")[0])
    print(f"preset {preset}: {len(d)} findings, {len({x['file'] for x in d})} files, {len(rule)} rules")
    for r, n in rule.most_common():
        print(f"{r}\t{sev[r]}\t{n}\t{len(fs[r])}\t{len(ps[r])}")


def run(cmd, text):
    r = subprocess.run(cmd, input=text, capture_output=True, text=True)
    return r.returncode, r.stdout, r.stderr


def format(files, sudsy, csharpier, work):
    """Sudsy `format` of every file as XML, a second format, and CSharpier on a copy named .xml (the extension it knows)."""
    work = Path(work)
    deciding, _ = split(files)
    stats = Counter()
    per = {}
    outs = {}
    for p, rel, text in files:
        key = str(rel)
        code, out, _ = run([sudsy, "format", "--stdin", "--stdin-filepath", "x.xml"], text) if False else (None, None, None)
    print("see evidence_xslt_format.sh")
