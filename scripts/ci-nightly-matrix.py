#!/usr/bin/env python3
"""The job matrix of .github/workflows/nightly.yml as JSON (`--list`: one line per job): one entry per parity tool
(scripts/parity_tools.json) and per crate with ignored conformance tests (not measurements)."""

import json
import os
import re
import sys
from pathlib import Path

root = Path(__file__).resolve().parent.parent
skip = re.compile(r"measurement|prints timings|flaky")
include = []
modes = json.load(open(root / "scripts/parity_tools.json"))
for mode in ("format", "lint", "stability"):  # the other sections (speed-only tools, corpora) have no parity run
    for tool in modes[mode]:
        cmd = f"scripts/parity.sh {mode + ' ' if mode != 'lint' else ''}{tool}"
        include.append({"name": f"parity-{mode}-{tool}", "cmd": cmd})
        if mode == "lint":  # the coverage run is the ratchet of the target and of the missed findings
            include.append(
                {
                    "name": f"parity-coverage-{tool}",
                    "cmd": f"scripts/parity.sh coverage {tool}",
                }
            )
# the first-use sweep (124 repositories, scripts/first-use.sh) in four jobs; each runs about a quarter of the hour
for i in range(4):
    include.append(
        {"name": f"first-use-{i}", "cmd": f"scripts/first-use.sh --ratchet --shard {i}/4"}
    )
for crate in sorted((root / "crates").glob("lang-*")):
    files = [*crate.glob("tests/*.rs"), *crate.glob("src/**/*.rs")]
    if any(
        "#[ignore" in l and not skip.search(l)
        for f in files
        for l in f.read_text().splitlines()
    ):
        include.append(
            {
                "name": f"conformance-{crate.name}",
                "cmd": f"scripts/conformance.sh {crate.name}",
            }
        )
# workflow_dispatch input: parity tools by name
only = os.environ.get("ONLY", "").split()
if only:
    include = [
        e
        for e in include
        if any(e["name"].endswith(f"-{t}") or e["name"].startswith(t) for t in only)
    ]
if "--list" in sys.argv:  # a dry run: one `name<TAB>command` line per job
    for e in include:
        print(f"{e['name']}\t{e['cmd']}")
else:
    json.dump({"include": include}, sys.stdout)
    print()
