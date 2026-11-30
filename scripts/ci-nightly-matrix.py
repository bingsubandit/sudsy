#!/usr/bin/env python3
"""The job matrix of .github/workflows/nightly.yml as JSON: one entry per parity tool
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
only = os.environ.get("ONLY", "").split()  # workflow_dispatch input: parity tools by name
if only:
    include = [
        e
        for e in include
        if e["name"] in [f"parity-coverage-{t}" for t in only]
    ]
json.dump({"include": include}, sys.stdout)
print()
