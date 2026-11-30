"""Format leg of the XSLT evidence (docs/ai/design/xslt.md): Sudsy `xml/csharpier-compat` and CSharpier XML on the corpus.

Usage: <venv python> -I evidence_xslt_format.py <sudsy> <csharpier> <work-dir> <prettier>
Needs lxml (the venv of evidence_xslt_pins.sh). Prints: files Sudsy refuses, second-format count, equal files with CSharpier
(all, deciding, held out), the files that differ by cause, meaning check (the stylesheet tree before and after) for both formatters.
"""

import shutil
import subprocess
import sys
from collections import Counter
from pathlib import Path

from lxml import etree

sys.path.insert(0, str(Path(__file__).resolve().parent))
from evidence_xslt import CORPUS, corpus, split  # noqa: E402

XSL = "{http://www.w3.org/1999/XSL/Transform}"
CONFIG = "extends:\n  - preset:xml/csharpier-compat\n"


def populate(root, files, suffix=None):
    shutil.rmtree(root, ignore_errors=True)
    for _, rel, _ in files:
        dst = root / (rel.with_suffix(suffix) if suffix else rel)
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(CORPUS / rel, dst)


def canon(path):
    """The stylesheet as a tree that ignores what a formatter may change: whitespace-only text outside xsl:text is dropped,
    attribute order and prolog are kept as the parser gives them; None when the file does not parse."""
    try:
        t = etree.parse(str(path), etree.XMLParser(resolve_entities=False, remove_blank_text=False, load_dtd=False, no_network=True))
    except Exception:
        return None
    out = []

    def walk(e, keep):
        if not isinstance(e.tag, str):
            out.append(("c", e.text or ""))
            return
        keep_here = keep or e.tag == XSL + "text" or e.get("{http://www.w3.org/XML/1998/namespace}space") == "preserve"
        out.append(("e", e.tag, tuple(sorted(e.attrib.items()))))
        for i, piece in enumerate([e.text] + [c.tail for c in e]):
            if i:
                walk(e[i - 1], keep_here)
            if piece and (keep_here or piece.strip()):
                out.append(("t", piece if keep_here else " ".join(piece.split())))

    walk(t.getroot(), False)
    return out


def main(sudsy, csharpier, work, prettier=None):
    work = Path(work)
    files = corpus()
    deciding, _ = split(files)
    a, a2, b = work / "fmt-sudsy", work / "fmt-sudsy2", work / "fmt-csharpier"
    populate(a, files)
    (a / "sudsy.yaml").write_text(CONFIG)
    populate(b, files, ".xml")
    r = subprocess.run([sudsy, "format"], cwd=a, capture_output=True, text=True)
    print("sudsy format:", r.stdout.strip().splitlines()[-1] if r.stdout.strip() else "", r.stderr.strip()[:300])
    shutil.rmtree(a2, ignore_errors=True)
    shutil.copytree(a, a2)
    r2 = subprocess.run([sudsy, "format"], cwd=a2, capture_output=True, text=True)
    print("sudsy second format:", r2.stdout.strip().splitlines()[-1] if r2.stdout.strip() else "", r2.stderr.strip()[:300])
    r = subprocess.run([csharpier, "format", "--include-generated", "."], cwd=b, capture_output=True, text=True)
    print("csharpier:", r.stdout.strip().splitlines()[-1] if r.stdout.strip() else "", f"({len(r.stderr.splitlines())} stderr lines)")
    (work / "csharpier.err").write_text(r.stderr)
    pdir = work / "fmt-prettier"
    populate(pdir, files, ".xml")
    r = subprocess.run(
        [prettier, "--plugin", str(Path(prettier).resolve().parents[2] / "@prettier/plugin-xml/src/plugin.js"), "--print-width", "100", "--write", "."],
        cwd=pdir, capture_output=True, text=True,
    )
    (work / "prettier.err").write_text(r.stderr)
    print("prettier:", f"exit {r.returncode}", f"({len(r.stderr.splitlines())} stderr lines)")
    stat = Counter()
    changed2, equal, comparable, refused, same_in = [], Counter(), Counter(), [], Counter()
    meaning = {"sudsy": [], "csharpier": [], "prettier": []}
    equal_p, comparable_p = Counter(), Counter()
    for p, rel, text in files:
        half = "deciding" if p in deciding else "held"
        src, s1, s2 = CORPUS / rel, a / rel, a2 / rel
        cs = b / rel.with_suffix(".xml")
        if s1.read_bytes() == src.read_bytes():
            stat["sudsy leaves unchanged"] += 1
        if s1.read_bytes() != s2.read_bytes():
            changed2.append(str(rel))
        before = canon(src)
        if before is None:
            stat["input does not parse (lxml)"] += 1
            refused.append(str(rel))
            continue
        if canon(s1) != before:
            meaning["sudsy"].append(str(rel))
        if cs.read_bytes() == src.read_bytes():
            same_in["csharpier unchanged"] += 1
        if canon(cs) != before:
            meaning["csharpier"].append(str(rel))
        pr = pdir / rel.with_suffix(".xml")
        if canon(pr) != before:
            meaning["prettier"].append(str(rel))
        comparable_p[half] += 1
        if s1.read_bytes() == pr.read_bytes():
            equal_p[half] += 1
        comparable[half] += 1
        if s1.read_bytes() == cs.read_bytes():
            equal[half] += 1
    print("stats:", dict(stat))
    print(f"second format changes: {len(changed2)}", changed2[:10])
    n, e = sum(comparable.values()), sum(equal.values())
    print(f"comparable {n}; Sudsy equals CSharpier {e} ({100 * e / n:.1f}%); deciding {equal['deciding']}/{comparable['deciding']}; held {equal['held']}/{comparable['held']}")
    n, e = sum(comparable_p.values()), sum(equal_p.values())
    print(f"Sudsy equals Prettier xml plugin {e}/{n} ({100 * e / n:.1f}%); deciding {equal_p['deciding']}/{comparable_p['deciding']}; held {equal_p['held']}/{comparable_p['held']}")
    print(f"files already equal to CSharpier output: {same_in['csharpier unchanged']}")
    for k, v in meaning.items():
        print(f"meaning changed by {k}: {len(v)} files", v[:8])
    (work / "format-differences.txt").write_text(
        "\n".join(str(rel) for _, rel, _ in files if (a / rel).read_bytes() != (b / rel.with_suffix(".xml")).read_bytes())
    )


if __name__ == "__main__":
    main(*sys.argv[1:5])
