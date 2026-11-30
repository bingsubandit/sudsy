"""Evidence of XSLT (docs/ai/design/xslt.md): corpus selection, split, facts of the files, tool runs.

Usage: evidence_xslt.py list                       (project and path of every corpus file)
       evidence_xslt.py facts                      (versions, size, XPath in attributes, per project)
       evidence_xslt.py saxon <work-dir>           (Saxon-HE compile: static errors and warnings per file, JSON lines)
       evidence_xslt.py xslint <work-dir> [preset] (xslint findings per file, JSON lines)
       evidence_xslt.py format <sudsy> <csharpier> <work-dir>   (Sudsy against CSharpier XML, second format)
Needs the tools of evidence_xslt_pins.sh under <work-dir>/../ (xslt/venv, xslt/xslint, xslt/csharpier of the slot).
The corpus is only read; tools get copies in <work-dir>.
"""

import json
import random
import re
import subprocess
import sys
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CORPUS = ROOT / "tests/conformance/corpus/xslt"
SEED = 20261202
CAP = 40
XSL_NS = re.compile(r"http://www\.w3\.org/1999/XSL/Transform")
VERSION = re.compile(r"<(?:\w+:)?(?:stylesheet|transform)\b[^>]*?\bversion\s*=\s*[\"']([^\"']+)")
# fixtures of a processor's own test suite that are not meant to be stylesheets (invalid on purpose) stay: they are real code
SKIP = re.compile(r"/(node_modules|\.git)/")


def project(rel):
    return rel.parts[0].replace("__", "/")


def corpus():
    """[(project, relative path, text)] of the files that carry the XSLT namespace, at most CAP per project (first by path)."""
    out, taken = [], Counter()
    for f in sorted(CORPUS.rglob("*")):
        if not f.is_file() or f.suffix.lower() not in (".xsl", ".xslt") or SKIP.search(str(f)):
            continue
        try:
            text = f.read_text(encoding="utf-8")
        except UnicodeDecodeError:
            continue
        rel = f.relative_to(CORPUS)
        if not XSL_NS.search(text):
            continue
        p = project(rel)
        taken[p] += 1
        if taken[p] <= CAP:
            out.append((p, rel, text))
    return out


def split(files):
    names = sorted({p for p, _, _ in files})
    random.Random(SEED).shuffle(names)
    half = len(names) // 2 + len(names) % 2
    return set(names[:half]), set(names[half:])


def facts(files):
    deciding, held = split(files)
    print(f"files {len(files)} projects {len({p for p, _, _ in files})} bytes {sum(len(t) for _, _, t in files)}")
    print(f"seed {SEED}; deciding ({len(deciding)}): {', '.join(sorted(deciding))}")
    print(f"held out ({len(held)}): {', '.join(sorted(held))}")
    ver = Counter()
    for _, _, t in files:
        m = VERSION.search(t)
        ver[m.group(1) if m else "none"] += 1
    print("version:", dict(ver.most_common()))
    attrs = Counter()
    for _, _, t in files:
        for a in ("select", "test", "match", "use", "group-by", "as", "value-of", "xpath-default-namespace"):
            attrs[a] += len(re.findall(rf"\b{a}\s*=\s*\"", t))
        attrs["{avt}"] += len(re.findall(r"=\s*\"[^\"{]*\{[^{][^\"]*\}", t))
        attrs["xsl:function"] += t.count("<xsl:function")
        attrs["xsl:text"] += t.count("<xsl:text")
        attrs["CDATA"] += t.count("<![CDATA[")
        attrs["DOCTYPE/entities"] += t.count("<!DOCTYPE") + t.count("<!ENTITY")
        attrs["xml:space"] += t.count("xml:space")
    print("constructs:", dict(attrs))
    per = Counter(p for p, _, _ in files)
    print("per project:", dict(per.most_common()))
    sizes = sorted(len(t) for _, _, t in files)
    print("size median", sizes[len(sizes) // 2], "p90", sizes[int(len(sizes) * 0.9)], "max", sizes[-1])


def main():
    files = corpus()
    cmd = sys.argv[1]
    if cmd == "list":
        for p, rel, _ in files:
            half = "deciding" if p in split(files)[0] else "held"
            print(f"{p}\t{half}\t{rel}")
    elif cmd == "facts":
        facts(files)
    else:
        import evidence_xslt_tools

        getattr(evidence_xslt_tools, cmd)(files, *sys.argv[2:])


if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    main()
