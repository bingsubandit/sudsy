"""The three sample repositories of the hands-on questions, written by a script (no files kept in git)."""

import pathlib

POLYGLOT = {
    "README.md": "# Inventory\n\nSmall service: a TypeScript API, a Python worker, Terraform and a Dockerfile.\n",
    "package.json": '{\n  "name": "inventory-api",\n  "version": "1.0.0",\n  "private": true,\n  "scripts": {"start": "node dist/index.js"}\n}\n',
    "src/index.ts": 'import http from "http";\n\nexport function handler(req: http.IncomingMessage, res: http.ServerResponse) {\n  res.end("ok")\n}\n',
    "worker/app.py": "import os, sys\n\ndef run(items):\n    for i in items: print(i)\n\nif __name__ == '__main__':\n    run(sys.argv[1:])\n",
    "infra/main.tf": 'resource "aws_s3_bucket" "data" {\n bucket = "inventory-data"\n}\n',
    "Dockerfile": "FROM node:20\nRUN apt-get update && apt-get install -y curl\nCOPY . /app\nCMD [\"node\", \"/app/dist/index.js\"]\n",
    ".github/workflows/ci.yml": "name: ci\non: [push]\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n      - run: npm ci\n",
    "config/settings.yaml": "service:\n    name: inventory\n    port: 8080\n",
}

PYTHON_ONLY = {
    "README.md": "# tinylib\n\nA small Python library.\n",
    "pyproject.toml": '[project]\nname = "tinylib"\nversion = "0.1.0"\nrequires-python = ">=3.10"\n',
    "src/tinylib/__init__.py": "from .core import add\n",
    "src/tinylib/core.py": "def add(a,b):\n    return a+b\n",
    "tests/test_core.py": "from tinylib import add\n\ndef test_add():\n    assert add(1,2)==3\n",
}

# Prettier style: single quotes, no semicolons, four spaces. Files already follow it, so a
# formatter that keeps the style leaves them unchanged.
PRETTIER = {
    **POLYGLOT,
    ".prettierrc": '{\n  "singleQuote": true,\n  "semi": false,\n  "tabWidth": 4,\n  "printWidth": 100\n}\n',
    "eslint.config.js": "export default [\n  { files: ['**/*.ts'], rules: { 'no-unused-vars': 'warn' } },\n]\n",
    "package.json": '{\n  "name": "inventory-api",\n  "version": "1.0.0",\n  "private": true,\n  "scripts": {\n    "lint": "eslint .",\n    "format": "prettier --write ."\n  },\n  "devDependencies": {\n    "eslint": "^9.0.0",\n    "prettier": "^3.0.0"\n  }\n}\n',
    "src/index.ts": "import http from 'http'\n\nexport function handler(req: http.IncomingMessage, res: http.ServerResponse) {\n    res.end('ok')\n}\n",
    "config/settings.yaml": "service:\n    name: inventory\n    port: 8080\n",
}

REPOS = {"polyglot": POLYGLOT, "python-only": PYTHON_ONLY, "polyglot-prettier": PRETTIER}
STYLE_FILES = ("src/index.ts", ".prettierrc", "config/settings.yaml")


def build(name, dest):
    """Write the sample repository `name` into the (new) directory `dest` and return it."""
    dest = pathlib.Path(dest)
    for rel, text in REPOS[name].items():
        p = dest / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text, newline="\n")
    return dest


def pristine(name, rel):
    return REPOS[name][rel]
