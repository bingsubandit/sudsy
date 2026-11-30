#!/usr/bin/env bash
# Tools of the XSLT evidence (docs/ai/design/xslt.md), installed under a work dir: Saxon-HE (saxonche, PyPI) for the
# static errors and warnings of the processor, lxml (libxslt) as the second processor, xslint (npm) as the one linter,
# Prettier with @prettier/plugin-xml (npm) as the XML formatter that knows whitespace sensitivity.
# Usage: bash scripts/evidence_xslt_pins.sh <work-dir>
set -euo pipefail
W="${1:?usage: evidence_xslt_pins.sh <work-dir>}"
mkdir -p "$W"
python3 -m venv "$W/venv"
"$W/venv/bin/pip" install -q saxonche==13.1.1 lxml==6.2.1
mkdir -p "$W/xslint"
npm install --prefix "$W/xslint" --silent @maxonfjvipon/xslint@0.8.0 prettier@3.10.1 @prettier/plugin-xml@3.4.2
"$W/xslint/node_modules/.bin/xslint" --version
