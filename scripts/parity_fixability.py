"""Which upstream rules can fix their findings: `docs/ai/parity/fixability/<tool>.yaml`.

Usage: parity_fixability.py <tool> <sudsy-binary> <target-dir>   (scripts/parity.sh fixability <tool>)

One entry per tool of the parity catalogs, read from the pinned tool itself (no fetch of a corpus):
`rules:` upstream rule id (as in the catalog) -> `safe`, `unsafe`, `suggestion`, `safe+suggestion`, `unsafe+suggestion` or `no`;
an id that is not listed is unknown. `none:` is a tool with no fixer, with the evidence. `source:` says where the data comes from.
The classes: `safe` is a fix the tool applies by default (`--fix`, `-a`), `unsafe` one it applies only on request (ruff `--unsafe-fixes`,
RuboCop `-A`), `suggestion` a change the user chooses (ESLint `hasSuggestions`). docs/ai/development/parity.md ("Fix share")."""

import json
import os
import re
import subprocess
import sys
from pathlib import Path

import yaml

import parity_format

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "docs/ai/parity/fixability"

# Tools with no fixer: the command whose help is searched for a fix option (the run records the lines that mention one: none).
NO_FIXER = {
    "actionlint": ["{exe}", "-h"],
    "blinter": ["{python}", "-m", "blinter", "--help"],
    "buf": ["{exe}", "lint", "--help"],
    "checkmake": ["{exe}", "--help"],
    "checkstyle": ["{exe}", "--help"],
    "cmake-lint": ["{python}", "-m", "cmakelang.lint", "--help"],
    "cppcheck": ["{exe}", "--help"],
    "hadolint": ["{exe}", "--help"],
    "htmlhint": ["node", "{prefix}/node_modules/htmlhint/bin/htmlhint", "--help"],
    "kube-linter": ["{exe}", "lint", "--help"],
    "kubeconform": ["{exe}", "-h"],
    "revive": ["{exe}", "-h"],
    "yamllint": ["{python}", "-m", "yamllint", "--help"],
}

NODE = r"""
const [kind, pkg] = process.argv.slice(1);
const out = {};
const add = (id, meta) => { out[id] = [!!(meta && meta.fixable), !!(meta && meta.hasSuggestions)]; };
if (kind === 'eslint-core') {
  const { builtinRules } = await import('eslint/use-at-your-own-risk');
  for (const [id, rule] of builtinRules) add(id, rule.meta);
} else if (kind === 'html-validate') {
  const { builtinRules } = await import('html-validate');
  for (const [id, rule] of (builtinRules instanceof Map ? builtinRules : Object.entries(builtinRules))) out[id] = [!!rule.fixable, false];
} else if (kind === 'stylelint') {
  const stylelint = (await import('stylelint')).default;
  if (pkg === 'stylelint') for (const [id, rule] of Object.entries(stylelint.rules)) add(id, (await rule).meta);
  else {
    const plugins = (await import(pkg)).default;
    for (const p of [].concat(plugins)) if (p.ruleName && p.rule) add(p.ruleName, p.rule.meta);
  }
} else {
  const mod = await import(pkg);
  const plugin = kind === 'typescript-eslint' ? mod.default.plugin : (mod.default.rules ? mod.default : mod.default.default || mod.default);
  for (const [id, rule] of Object.entries(plugin.rules)) add(id, rule.meta);
}
console.log(JSON.stringify(out));
"""

# tool -> (node kind, package)
NODE_TOOLS = {
    "eslint": ("eslint-core", "eslint"),
    "typescript-eslint": ("typescript-eslint", "typescript-eslint"),
    "eslint-plugin-vue": ("plugin", "eslint-plugin-vue"),
    "eslint-plugin-svelte": ("plugin", "eslint-plugin-svelte"),
    "eslint-jsonc": ("plugin", "eslint-plugin-jsonc"),
    "html-eslint": ("plugin", "@html-eslint/eslint-plugin"),
    "angular-eslint": ("plugin", "@angular-eslint/eslint-plugin-template"),
    "graphql-eslint": ("plugin", "@graphql-eslint/eslint-plugin"),
    "html-validate": ("html-validate", "html-validate"),
    "stylelint": ("stylelint", "stylelint"),
    "stylelint-scss": ("stylelint", "stylelint-scss"),
    "stylelint-less": ("stylelint", "stylelint-less"),
}

# The catalog id of a rule the plugin names with its own prefix.
PLUGIN_PREFIX = {
    "eslint-jsonc": "jsonc/",
    "stylelint-scss": "scss/",
    "stylelint-less": "less/",
}


def klass(parts):
    """`safe`, `suggestion`, `safe+suggestion` or `no` of `(fixable, hasSuggestions)`."""
    fix, suggestion = parts
    return (
        "+".join(c for c, on in (("safe", fix), ("suggestion", suggestion)) if on)
        or "no"
    )


def node_rules(tool, prefix):
    kind, pkg = NODE_TOOLS[tool]
    run = subprocess.run(
        ["node", "--input-type=module", "-e", NODE, kind, pkg],
        cwd=prefix,
        capture_output=True,
        text=True,
        check=False,
    )
    if run.returncode:
        sys.exit(f"{tool}: node failed:\n{run.stderr[-800:]}")
    found = json.loads(run.stdout)
    head = PLUGIN_PREFIX.get(tool, "")
    return {
        (i if i.startswith(head) else head + i): klass(v) for i, v in found.items()
    }, (
        f"`meta.fixable` and `meta.hasSuggestions` of every rule object of {pkg} "
        "(an ESLint fix is applied by `--fix`, a suggestion by choice)"
        if tool.startswith(("eslint", "type", "html-eslint", "angular", "graphql"))
        else "the static `fixable` of every rule class of html-validate (`html-validate --fix`)"
        if tool == "html-validate"
        else f"`meta.fixable` of every rule of {pkg} (`stylelint --fix`)"
    )


def ruff_rules(tool, prefix):
    """`ruff rule --all --output-format json`: `fix` is the availability ("Fix is always available." / "Fix is sometimes available." /
    "Fix is not available."); a fix is `unsafe` when the rule's explanation has a "Fix safety" section that says so, else `safe`."""
    run = subprocess.run(
        [sys.executable, "-m", "ruff", "rule", "--all", "--output-format", "json"],
        env={"PYTHONPATH": str(prefix), "PATH": "/usr/bin:/bin"},
        capture_output=True,
        text=True,
        check=False,
    )
    if run.returncode:
        sys.exit(f"ruff: {run.stderr[-800:]}")
    rules = {}
    for r in json.loads(run.stdout):
        if not r["code"]:  # a rule with no code yet cannot be selected by the catalog's ids
            continue
        fix = r["fix"].lower()
        if "not available" in fix:
            rules[r["code"]] = "no"
            continue
        safety = re.search(
            r"## Fix safety\n(.*?)(?=\n## |\Z)", r.get("explanation") or "", re.S
        )
        rules[r["code"]] = (
            "unsafe" if safety and "unsafe" in safety.group(1) else "safe"
        )
    return rules, (
        "`ruff rule --all --output-format json`: `fix` (availability) and the `Fix safety` section of the explanation "
        "(`unsafe` when it names unsafe fixes, which `--unsafe-fixes` applies)"
    )


def sqlfluff_rules(tool, prefix):
    code = (
        "from sqlfluff.core import Linter\n"
        "import json\n"
        "print(json.dumps({r.code: bool(r.is_fix_compatible) for r in Linter().get_rulepack().rules}))\n"
    )
    run = subprocess.run(
        [sys.executable, "-c", code],
        capture_output=True,
        text=True,
        check=False,
        env={**os.environ, "PYTHONPATH": str(prefix)},
    )
    if run.returncode:
        sys.exit(f"sqlfluff: {run.stderr[-800:]}")
    return {c: "safe" if v else "no" for c, v in json.loads(run.stdout).items()}, (
        "`is_fix_compatible` of every rule of `sqlfluff.core.Linter().get_rulepack()` (`sqlfluff fix`)"
    )


def markdownlint_rules(tool, prefix):
    """The rule table of `markdownlint/doc/Rules.md`: a rule whose line has the fixable marker."""
    text = (prefix / "node_modules/markdownlint/doc/Rules.md").read_text(
        encoding="utf-8"
    )
    parts = re.split(r"^## `(MD\d+)`", text, flags=re.M)[1:]
    rules = {
        parts[i]: "safe" if "\nFixable: " in parts[i + 1] else "no"
        for i in range(0, len(parts), 2)
    }
    return (
        rules,
        "the `Fixable:` line of each rule in `markdownlint/doc/Rules.md` (`markdownlint-cli2 --fix` applies the fix of those violations that have one)",
    )


RUBY = r"""
require 'rubocop'
require 'json'
config = RuboCop::ConfigLoader.default_configuration
out = {}
RuboCop::Cop::Registry.global.each do |cop|
  c = config.for_cop(cop.cop_name)
  out[cop.cop_name] =
    if !cop.support_autocorrect? then 'no'
    elsif c['Safe'] == false || c['SafeAutoCorrect'] == false then 'unsafe'
    else 'safe' end
end
puts JSON.generate(out)
"""


def rubocop_rules(tool, prefix):
    """The installed wrapper `<prefix>/bin/rubocop` sets the Ruby environment and runs the gem's script: the same environment runs the script below."""
    wrapper = (prefix / "bin/rubocop").read_text(encoding="utf-8")
    script = prefix / "bin/ruby-with-gems"
    script.write_text(
        re.sub(r'exec ("[^"]+") "[^"]+" "\$@"', r'exec \1 "$@"', wrapper),
        encoding="utf-8",
        newline="\n",
    )
    script.chmod(0o755)
    run = subprocess.run(
        [str(script), "-e", RUBY], capture_output=True, text=True, check=False
    )
    if run.returncode:
        sys.exit(f"rubocop: {run.stderr[-800:]}")
    return json.loads(run.stdout), (
        "`support_autocorrect?` of each cop class; `unsafe` when its default config has `Safe: false` or `SafeAutoCorrect: false` (`-A`; `-a` applies the rest)"
    )


EXTRACTORS = {
    "ruff": ruff_rules,
    "sqlfluff": sqlfluff_rules,
    "markdownlint": markdownlint_rules,
    "rubocop": rubocop_rules,
    **{t: node_rules for t in NODE_TOOLS},
}


def no_fixer(tool, config, prefix, version):
    """The evidence for a tool with no fixer: its help text names no fix option (the run stops if it does)."""
    install = config.get("install")
    spec = (
        install
        if isinstance(install, dict)
        else parity_format.tools()["format"].get(install, {}).get("install", {})
    )
    exe = str(parity_format.executable(prefix, spec.get("exe", "")))
    command = [
        a.format(exe=exe, prefix=prefix, python=sys.executable) for a in NO_FIXER[tool]
    ]
    run = subprocess.run(
        command,
        capture_output=True,
        text=True,
        check=False,
        cwd=ROOT,
        env={**os.environ, "PYTHONPATH": str(prefix)},
    )
    text = run.stdout + run.stderr
    hits = [
        l.strip()
        for l in text.splitlines()
        if re.search(
            r"\bfix(es|ed|able)?\b|--autofix|--format-fix|\bauto-?correct", l, re.I
        )
    ]
    if not text.strip():
        sys.exit(f"{tool}: no help text from `{' '.join(command)}`")
    if hits:
        sys.exit(
            f"{tool}: its help mentions a fix: {hits[:3]}; read it and move the tool out of NO_FIXER"
        )
    return f"`{' '.join(a.replace(str(prefix), '<prefix>') for a in command[-3:])}` of {tool} {version} lists no fix option"


def main():
    tool = sys.argv[1]
    parity = Path(sys.argv[3]).resolve() / "parity"
    config = parity_format.tools()["lint"][tool]
    catalog = config.get("catalog", tool)
    version, prefix = parity_format.prepare({**config, "fetch": []}, parity)
    if tool in NO_FIXER:
        entry = {"version": version, "none": no_fixer(tool, config, prefix, version)}
    elif tool in EXTRACTORS:
        rules, source = EXTRACTORS[tool](tool, prefix)
        wanted = {e["id"] for e in parity_catalog(catalog)}
        rules = {
            k: v for k, v in rules.items() if k in wanted
        }  # the catalog lists the rules of its scope
        entry = {
            "version": version,
            "source": source,
            "rules": dict(sorted(rules.items())),
        }
    else:
        sys.exit(f"{tool}: no extractor (parity_fixability.py)")
    write(catalog, entry)
    known = entry.get("rules", {})
    ids = {e["id"] for e in parity_catalog(catalog)}
    print(
        f"{catalog} {version}: "
        + (
            entry.get("none")
            or f"{len(known)} rules; catalog ids {len(ids)}, with a class {len(ids & set(known))}, unknown {len(ids - set(known))}"
        )
    )
    return 0


def parity_catalog(catalog):
    data = yaml.safe_load(
        (ROOT / "docs/ai/parity" / f"{catalog}.yaml").read_text(encoding="utf-8")
    )
    return [{"id": str(i)} for i in (data.get("entries") or {})]


def write(catalog, e):
    head = (
        "# Which rules of the upstream tool can fix their findings (generated: scripts/parity.sh fixability <tool>, scripts/parity_fixability.py).\n"
        "# rules: catalog id -> safe | unsafe | suggestion | safe+suggestion | unsafe+suggestion | no; an id that is not listed is unknown.\n"
        "# none: the tool has no fixer (the evidence).\n"
    )
    lines = [head, f"version: {json.dumps(e['version'])}\n"]
    if "none" in e:
        lines.append(f"none: {json.dumps(e['none'], ensure_ascii=False)}\n")
    else:
        lines.append(f"source: {json.dumps(e['source'], ensure_ascii=False)}\nrules:\n")
        lines += [
            f"  {json.dumps(k)}: {json.dumps(v)}\n" for k, v in e["rules"].items()
        ]
    OUT.mkdir(exist_ok=True)
    (OUT / f"{catalog}.yaml").write_text("".join(lines), encoding="utf-8", newline="\n")


if __name__ == "__main__":
    sys.exit(main())
