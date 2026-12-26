#!/usr/bin/env python3
"""Evidence for which lint rules are on by default (docs/ai/rules/defaults/README.md).

Usage: evidence_lint_defaults.py <step> <language> [args]   (work dir: .cargo/tmp/lintdef/<language>, or $LINTDEF_WORK)
  rules    <lang>                       rules.json: every rule of the language with default level, category, upstream ids
  conf     <lang>                       sudsy.yaml with every rule of the language at `warn` (the density and sample runs)
  census-fetch <lang> [top-n]           config files of the corpus repos and of the top-n starred repos -> census/<repo>/<file>
  census   <lang>                       census.json: per upstream rule, configs that mention it and configs that turn it off
  density  <lang> <repo-dir>...         density.json + findings.jsonl: sudsy with every rule on, findings per 1,000 lines per rule
  sample   <lang> [n] [seed]            samples/<rule>.json: n random findings per rule (all when fewer) with source context
  table    <lang>                       docs/ai/rules/defaults/<lang>.md from the files above and decisions.json

judged.json: {rule: [{"i": index of the sample, "ok": true|false, "why": one line}]}; decisions.json: {rule: {"on": bool, "why": line}}.
Every language reads the LANGS table below (file extensions, tools, config file names, where a config turns a rule off).
"""

import json
import os
import random
import re
import subprocess
import sys
import urllib.request
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SUDSY = os.environ.get("SUDSY_BIN") or str(
    Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "debug" / "sudsy"
)
BAR = {
    "precision": 95.0,
    "off_rate": 10.0,
    "density": 1.0,
}  # percent, percent, findings per 1,000 lines
LANGCRATE = {"js": "js"}
BUGOFF = {  # off for a bug named in docs/ai/bugs.md, which says when to turn it back on
    "cpp/unreachable-code",
    "java/no-fallthrough",
    "dockerfile/apt-get-yes",
    "dockerfile/copy-many-needs-directory",
    "dockerfile/json-cmd-entrypoint",
    "php/unreachable-code",
    "kotlin/unreachable-code",
    "kotlin/no-duplicate-case",
    "sql/null-comparison",
    "protobuf/enum-first-value-zero",
    "makefile/timestamp-expanded",
    "html/no-duplicate-id",
    "html/no-missing-references",
    "html/no-dupe-keys",
    "html/valid-v-on",
    "html/attribute-allowed-values",
    "ruby/no-broad-catch",
    "ruby/useless-access-modifier",
    "csharp/no-duplicate-case",
    "powershell/no-empty-catch",
    "js/unreachable-code",
    "dockerfile/no-secret-in-env",
    "html/no-object-in-text-mustaches",
    "html/no-void-end-tag",
    "procfile/no-duplicate-process-name",
    "powershell/no-automatic-variable-assignment",
    "python/unreachable-code",
    "js/no-empty-block",
}
COSTOFF = {  # precision and density meet the bar, the rule does not fit the +40% lint budget (instructions and allocations) of its language bench
    "batch/no-duplicate-label": "+2.9M instructions, +47% of the batch lint bench",
    "batch/no-execution-policy-bypass": "+1.5M instructions and 984 allocations, +25% and +247% of the batch lint bench",
    "batch/no-shift-in-block": "+1.9M instructions and 238 allocations, +32% and +60% of the batch lint bench",
    "batch/quote-cd-variable": "+2.6M instructions and 266 allocations, +42% and +67% of the batch lint bench",
    "go/redefines-builtin-id": "builds the scope model: +22.7M instructions and 4,731 allocations, +167% and +486% of the go lint bench",
}
BAD = {
    "style",
    "formatting",
    "naming",
    "convention",
}  # categories that never pass the bar

# tools: catalogs (docs/ai/parity/<tool>.yaml) whose ids are mapped; configs: file names searched in a repo root
LANGS = {
    "js": dict(
        ext=(".js", ".mjs", ".cjs", ".jsx", ".ts", ".mts", ".cts", ".tsx"),
        tools=["eslint", "typescript-eslint", "biome"],
        configs=[
            "eslint.config.js",
            "eslint.config.mjs",
            "eslint.config.cjs",
            "eslint.config.ts",
            ".eslintrc",
            ".eslintrc.json",
            ".eslintrc.js",
            ".eslintrc.cjs",
            ".eslintrc.yml",
            ".eslintrc.yaml",
            "biome.json",
            "biome.jsonc",
        ],
    ),
    "python": dict(
        ext=(".py",),
        tools=["ruff"],
        configs=["ruff.toml", ".ruff.toml", "pyproject.toml"],
    ),
    "csharp": dict(
        ext=(".cs",),
        tools=["roslynator", "stylecop", "dotnet-format-editorconfig"],
        configs=[".editorconfig", ".globalconfig", "Directory.Build.props"],
    ),
    "markdown": dict(
        ext=(".md", ".markdown"),
        tools=["markdownlint"],
        configs=[
            ".markdownlint.json",
            ".markdownlint.jsonc",
            ".markdownlint.yaml",
            ".markdownlint.yml",
            ".markdownlint-cli2.jsonc",
            ".markdownlint-cli2.yaml",
        ],
    ),
    "powershell": dict(
        ext=(".ps1", ".psm1", ".psd1"),
        tools=["psscriptanalyzer"],
        configs=[
            "PSScriptAnalyzerSettings.psd1",
            ".PSScriptAnalyzerSettings.psd1",
            "ScriptAnalyzerSettings.psd1",
        ],
    ),
    "yaml": dict(
        ext=(".yaml", ".yml"),
        tools=["yamllint"],
        configs=[".yamllint", ".yamllint.yml", ".yamllint.yaml"],
    ),
    "json": dict(ext=(".json", ".jsonc"), tools=["eslint-plugin-jsonc"], configs=[]),
    "helm": dict(
        ext=(".yaml", ".yml", ".tpl"),
        tools=["kube-linter"],
        configs=[".kube-linter.yaml", "ct.yaml"],
    ),
    "css": dict(
        ext=(".css", ".scss", ".less"),
        tools=["stylelint", "stylelint-scss", "stylelint-less"],
        configs=[
            ".stylelintrc",
            ".stylelintrc.json",
            ".stylelintrc.yml",
            ".stylelintrc.yaml",
            "stylelint.config.js",
            "stylelint.config.mjs",
            "stylelint.config.cjs",
        ],
    ),
    "dockerfile": dict(
        ext=("Dockerfile", ".dockerfile"),
        tools=["hadolint"],
        configs=[".hadolint.yaml", ".hadolint.yml"],
    ),
    "github-actions": dict(
        ext=(".yml", ".yaml"),
        tools=["actionlint"],
        configs=[".github/actionlint.yaml", ".github/actionlint.yml"],
    ),
    "go": dict(ext=(".go",), tools=["revive"], configs=["revive.toml", ".revive.toml"]),
    "java": dict(
        ext=(".java",),
        tools=["checkstyle"],
        configs=["checkstyle.xml", "config/checkstyle/checkstyle.xml"],
    ),
    "kotlin": dict(ext=(".kt", ".kts"), tools=["ktlint"], configs=[".editorconfig"]),
    "php": dict(
        ext=(".php",), tools=["phpstan"], configs=["phpstan.neon", "phpstan.neon.dist"]
    ),
    "ruby": dict(ext=(".rb",), tools=["rubocop"], configs=[".rubocop.yml"]),
    "shell": dict(
        ext=(".sh", ".bash"), tools=["shellcheck"], configs=[".shellcheckrc"]
    ),
    "sql": dict(ext=(".sql",), tools=["sqlfluff"], configs=[".sqlfluff"]),
    "cpp": dict(
        ext=(".c", ".h", ".cc", ".cpp", ".hpp", ".cxx"), tools=["cppcheck"], configs=[]
    ),
    "html": dict(
        ext=(".html", ".htm", ".vue", ".svelte"),
        tools=[
            "html-validate",
            "htmlhint",
            "html-eslint",
            "eslint-plugin-vue",
            "eslint-plugin-svelte",
            "angular-eslint",
        ],
        configs=[".htmlvalidate.json", ".htmlhintrc"],
    ),
    "gradle": dict(ext=(".gradle", ".kts"), tools=[], configs=[]),
    "graphql": dict(ext=(".graphql", ".gql"), tools=["graphql-eslint"], configs=[]),
    "hcl": dict(
        ext=(".tf", ".hcl"), tools=["terraform", "tflint"], configs=[".tflint.hcl"]
    ),
    "makefile": dict(
        ext=("Makefile", ".mk"),
        tools=["checkmake", "mbake"],
        configs=["checkmake.ini", ".bake.toml"],
    ),
    "cmake": dict(
        ext=("CMakeLists.txt", ".cmake"),
        tools=["cmake-lint"],
        configs=[".cmake-format.yaml"],
    ),
    "batch": dict(ext=(".bat", ".cmd"), tools=["blinter"], configs=[]),
    "protobuf": dict(ext=(".proto",), tools=["buf"], configs=["buf.yaml"]),
    "editorconfig": dict(ext=(".editorconfig",), tools=[], configs=[]),
    "gitignore": dict(ext=(".gitignore",), tools=[], configs=[]),
    "procfile": dict(ext=("Procfile",), tools=[], configs=[]),
    "mako": dict(ext=(".mako",), tools=[], configs=[]),
    "ini": dict(ext=(".ini",), tools=[], configs=[]),
    "xml": dict(ext=(".xml",), tools=[], configs=[]),
}


def work(lang):
    p = (
        Path(os.environ.get("LINTDEF_WORK") or ROOT / ".cargo" / "tmp" / "lintdef")
        / lang
    )
    p.mkdir(parents=True, exist_ok=True)
    return p


def load(lang, name, default=None):
    f = work(lang) / name
    return json.loads(f.read_text()) if f.exists() else default


def save(lang, name, data):
    (work(lang) / name).write_text(
        json.dumps(data, indent=1, sort_keys=True) + "\n", newline="\n"
    )


def catalog(tool):
    """{upstream id: [sudsy rule ids]} of the entries whose status is `rule a, b`."""
    out, inside = {}, False
    for line in (ROOT / "docs/ai/parity" / f"{tool}.yaml").read_text().splitlines():
        if line.startswith("entries:"):
            inside = True
        elif inside and line and not line.startswith(" "):
            inside = False
        elif inside:
            m = re.match(r"\s+['\"]?([^:'\"]+)['\"]?:\s*rule ([^|#]+)", line)
            if m:
                out[m.group(1).strip()] = [x.strip() for x in m.group(2).split(",")]
    return out


def rules(lang):
    all_rules = json.loads((ROOT / "docs/ai/rules/rules.json").read_text())["rules"]
    out = []
    for r in all_rules:
        langs = r["languages"]
        up = defaultdict(list)
        for tool in LANGS[lang]["tools"]:
            for uid, sids in catalog(tool).items():
                if r["id"] in sids:
                    up[tool].append(uid)
        if lang not in langs and not (
            "all" in langs
            and (
                up or (r["default_level"] != "off" and lang in ("yaml", "json", "helm"))
            )
        ):
            continue
        out.append(
            dict(
                id=r["id"],
                level=r["default_level"],
                category=r["category"],
                fix=bool(r.get("fix")),
                upstream={t: sorted(v) for t, v in up.items()},
                presets=r["presets"],
            )
        )
    out.sort(key=lambda r: r["id"])
    save(lang, "rules.json", out)
    print(f"{len(out)} rules, {sum(r['level'] != 'off' for r in out)} on by default")


def conf(lang):
    rs = load(lang, "rules.json") or sys.exit("run `rules` first")
    # a language that is off by default must be turned on, or its files are skipped
    lines = [
        "languages:",
        f"  {LANGCRATE.get(lang, lang)}: on",
        f"{lang}:",
        "  lint:",
        "    rules:",
    ] + [f"      {r['id']}: warn" for r in rs]
    (work(lang) / "sudsy.yaml").write_text("\n".join(lines) + "\n", newline="\n")


def get(url):
    req = urllib.request.Request(url, headers={"User-Agent": "sudsy-evidence"})
    with urllib.request.urlopen(req, timeout=30) as r:
        return r.read().decode("utf-8", "replace")


def corpus_repos(lang):
    """(repo, sha) pairs of the language's fetch script."""
    out = []
    for f in sorted((ROOT / "tests/conformance").glob("fetch-*.sh")):
        if (
            lang not in f.stem
            and not (lang == "js" and f.stem == "fetch-js-corpus")
            and not (lang == "csharp" and f.stem == "fetch-corpus")
        ):
            continue
        for m in re.finditer(
            r"^([\w.-]+/[\w.-]+) ([0-9a-f]{40})\b", f.read_text(), re.M
        ):
            out.append(m.groups())
    return out


def census_fetch(lang, top=200):
    cfg = LANGS[lang]["configs"]
    if not cfg:
        return print("no tool config for this language: census n/a")
    glang = {"js": "javascript", "csharp": "c#", "powershell": "powershell"}.get(
        lang, lang
    )
    repos = [(r, s) for r, s in corpus_repos(lang)]
    page = 1
    while len(repos) < top + len(corpus_repos(lang)) and page <= 10:
        try:
            items = json.loads(
                get(
                    f"https://api.github.com/search/repositories?q=language:{glang}&sort=stars&per_page=100&page={page}"
                )
            )["items"]
        except Exception as e:  # rate limit or network: keep what we have
            print("search stopped:", e)
            break
        repos += [(i["full_name"], i["default_branch"]) for i in items]
        page += 1
    base = work(lang) / "census"
    n = 0
    for repo, ref in repos:
        for name in cfg:
            dest = base / repo.replace("/", "__") / name
            if dest.exists():
                continue
            try:
                text = get(f"https://raw.githubusercontent.com/{repo}/{ref}/{name}")
            except Exception:
                continue
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_text(text, newline="\n")
            n += 1
    print(f"{len(repos)} repos, {n} config files fetched")


def ruff_lists(text):
    """(ignored ids, selected ids) of a ruff config: the quoted strings of `ignore`/`extend-ignore` and `select`/`extend-select` arrays."""
    ign, sel = set(), set()
    for m in re.finditer(
        r"\b(ignore|extend-ignore|select|extend-select|per-file-ignores)\s*=\s*\[(.*?)\]",
        text,
        re.S,
    ):
        ids = set(re.findall(r"[\"']([A-Z]+[0-9]*)[\"']", m.group(2)))
        (ign if "ignore" in m.group(1) else sel).update(ids)
    return ign, sel


def mention(tool, rid, text):
    """(mentioned, turned off) of an upstream rule id in one config text; heuristic, per tool."""
    q = re.escape(rid)
    if tool == "ruff":
        ign, sel = ruff_lists(text)
        off = any(rid.startswith(i) for i in ign)
        return off or any(rid.startswith(s) or s.startswith(rid) for s in sel), off
    if tool in ("roslynator", "stylecop", "dotnet-format-editorconfig"):
        lines = re.findall(
            rf"(?:dotnet_diagnostic\.{q}\.severity|dotnet_style_\w+|{q})\s*=\s*(\w+)",
            text,
        )
        return bool(lines), any(v in ("none", "silent", "suggestion") for v in lines)
    pat = rf"(?<![\w/@-]){q}(?![\w-])"
    hits = list(re.finditer(pat, text))
    if not hits:
        return False, False
    off = False
    for h in hits:
        tail = text[h.end() : h.end() + 60].split("\n")[0]
        if tool == "yamllint":
            off |= bool(re.match(r"['\"]?\s*:\s*disable", tail))
        elif tool == "markdownlint":
            off |= (
                bool(re.match(r"['\"]?\s*:\s*(false|\{\s*[\"']?enabled)", tail))
                and "true" not in tail
            )
        elif tool == "psscriptanalyzer":
            before = text[max(0, h.start() - 400) : h.start()]
            off |= "ExcludeRules" in before.rsplit("IncludeRules", 1)[-1]
        else:  # eslint, biome, kube-linter: `rule: off|0|"off"|false|none|disable`
            off |= bool(
                re.match(
                    r"['\"]?\s*[:,\]\s]*\s*\[?\s*(['\"]?(off|0|false|none|disable|ignore)\b)",
                    tail,
                    re.I,
                )
            )
    return True, off


def census(lang):
    rs = load(lang, "rules.json") or sys.exit("run `rules` first")
    base = work(lang) / "census"
    cfgs = sorted(p for p in base.rglob("*") if p.is_file()) if base.exists() else []
    texts = {str(p.relative_to(base)): p.read_text(errors="replace") for p in cfgs}
    out = {"configs": len(texts), "rules": {}}
    for r in rs:
        m = o = 0
        for tool, ids in r["upstream"].items():
            for uid in ids:
                for t in texts.values():
                    a, b = mention(tool, uid, t)
                    m += a
                    o += b
        out["rules"][r["id"]] = {"mentions": m, "off": o}
    save(lang, "census.json", out)
    print(
        f"{len(texts)} configs; {sum(v['mentions'] > 0 for v in out['rules'].values())} rules mentioned"
    )


def kloc(path, exts):
    n = 0
    for f in [path] if path.is_file() else path.rglob("*"):
        if f.is_file() and (
            f.suffix in exts
            or any(f.name == e or f.name.startswith(e + ".") for e in exts)
        ):
            try:
                n += f.read_bytes().count(b"\n")
            except OSError:
                pass
    return n


def density(lang, dirs):
    conf(lang)
    exts = LANGS[lang]["ext"]
    out_rules, lines_total, find = Counter(), 0, []
    per_repo = {}
    for d in map(Path, dirs):
        r = subprocess.run(
            [SUDSY, "lint", "--format", "json", str(d.resolve())],
            capture_output=True,
            text=True,
            cwd=work(lang),
        )
        if r.returncode not in (0, 1) and not r.stdout.strip():
            sys.exit(f"run failed {d}: {r.stderr[:300]}")
        body = r.stdout[r.stdout.index("{") :]
        diags = json.loads(body)["diagnostics"]
        lines = kloc(d, exts)
        per_repo[d.name] = {"lines": lines, "n": len(diags)}
        lines_total += lines
        for g in diags:
            out_rules[g["rule"]] += 1
            find.append(
                {
                    "rule": g["rule"],
                    "repo": d.name,
                    "path": os.path.normpath(os.path.join(work(lang), g["path"])),
                    "line": g["range"]["start"]["line"],
                    "message": g["message"],
                }
            )
    save(
        lang,
        "density.json",
        {
            "lines": lines_total,
            "repos": per_repo,
            "rules": {
                k: {"n": v, "per_kloc": round(v * 1000 / max(lines_total, 1), 3)}
                for k, v in out_rules.items()
            },
        },
    )
    (work(lang) / "findings.jsonl").write_text(
        "".join(json.dumps(f) + "\n" for f in find), newline="\n"
    )
    print(f"{lines_total} lines, {len(find)} findings, {len(out_rules)} rules fire")


def sample(lang, n=50, seed=1):
    by = defaultdict(list)
    for line in (work(lang) / "findings.jsonl").read_text().splitlines():
        f = json.loads(line)
        by[f["rule"]].append(f)
    d = work(lang) / "samples"
    d.mkdir(exist_ok=True)
    for rule, fs in by.items():
        rnd = random.Random(f"{seed}{rule}")
        pick = fs if len(fs) <= n else rnd.sample(fs, n)
        out = []
        for i, f in enumerate(pick):
            ctx = ""
            p = Path(f["path"])
            if p.exists():
                src = p.read_text(errors="replace").splitlines()
                mode = os.environ.get(
                    "LINTDEF_CONTEXT", ""
                )  # N lines each side, or `doc`: the YAML document of the finding
                if mode == "doc":
                    a, b = f["line"] - 1, f["line"]
                    while a > 0 and not src[a - 1].startswith("---"):
                        a -= 1
                    while b < len(src) and not src[b].startswith("---"):
                        b += 1
                    a, b = max(a, f["line"] - 40), min(b, f["line"] + 40)
                else:
                    r = int(mode or 0) or 3
                    a, b = max(0, f["line"] - r), f["line"] + r - 1
                ctx = "\n".join(
                    f"{j + 1}: {s[:200]}" for j, s in enumerate(src[a:b], a)
                )
            out.append(
                {
                    "i": i,
                    "path": f["path"],
                    "line": f["line"],
                    "message": f["message"],
                    "context": ctx,
                }
            )
        (d / f"{rule}.json").write_text(
            json.dumps({"rule": rule, "total": len(fs), "findings": out}, indent=1)
            + "\n",
            newline="\n",
        )
    print(f"{len(by)} rules sampled")


def verdict(r, cen, den, jud):
    """The bar of the README as numbers: (precision %|None, off-rate %|None, density|None, proposed on|off, failed bars)."""
    prec = None
    if jud:
        prec = round(100 * sum(j["ok"] for j in jud) / len(jud), 1)
    c = cen.get(r["id"], {})
    offr = round(100 * c["off"] / c["mentions"], 1) if c.get("mentions") else None
    dens = den.get(r["id"], {}).get("per_kloc", 0.0)
    fails = []
    if r["category"] in BAD:
        fails.append("category")
    if prec is not None and prec < BAR["precision"]:
        fails.append("precision")
    if prec is None and den.get(r["id"]):
        fails.append("no precision")
    if offr is not None and offr >= BAR["off_rate"]:
        fails.append("census")
    if dens > BAR["density"]:
        fails.append("density")
    return prec, offr, dens, not fails, fails


def table(lang):
    rs = load(lang, "rules.json") or sys.exit("run `rules` first")
    cen = (load(lang, "census.json") or {}).get("rules", {})
    den = (load(lang, "density.json") or {}).get("rules", {})
    jud = load(lang, "judged.json", {})
    dec = load(lang, "decisions.json", {})
    rows = [
        "| Rule | Now | Category | Census (off/mentions) | Per 1,000 lines | Precision | Decision | Reason |",
        "|---|---|---|---|---|---|---|---|",
    ]
    on = off = 0
    for r in rs:
        prec, offr, dens, ok, fails = verdict(r, cen, den, jud.get(r["id"]))
        d = dec.get(r["id"])
        fired = r["id"] in den
        want = (
            d["on"]
            if d
            else (ok if fired or r["category"] in BAD else r["level"] != "off")
        )
        cost = COSTOFF.get(f"{lang}/{r['id']}")
        want = want and not cost
        c = cen.get(r["id"], {})
        census_s = f"{c['off']}/{c['mentions']}" if c.get("mentions") else "-"
        why = (
            "off: bug, see bugs.md"
            if not want and f"{lang}/{r['id']}" in BUGOFF
            else f"off: cost, {cost}"
            if cost
            else d["why"]
            if d
            else ("meets the bar" if ok else "fails: " + ", ".join(fails))
            if fired
            else (
                "style: stays in presets"
                if r["category"] in BAD
                else "no findings in the corpus: unchanged"
            )
        )
        rows.append(
            f"| `{r['id']}` | {r['level']} | {r['category']} | {census_s} | {dens:g} | {'-' if prec is None else f'{prec:g}%'} | {'on' if want else 'off'} | {why} |"
        )
        on += want
        off += not want
    head = f"# Default lint rules: {lang}\n\nMethod and bar: [README.md](README.md). {on} rules on by default, {off} off. Generated by `scripts/evidence_lint_defaults.py table {lang}`.\n\n"
    out = ROOT / "docs/ai/rules/defaults" / f"{lang}.md"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(head + "\n".join(rows) + "\n", newline="\n")
    print(f"{out}: {on} on, {off} off")


def apply(lang):
    """Writes the decisions into the rule data: `severity:` of a pattern rule, `default:` of a Rust `rule!`."""
    rs = {r["id"]: r for r in load(lang, "rules.json")}
    cen = (load(lang, "census.json") or {}).get("rules", {})
    den = (load(lang, "density.json") or {}).get("rules", {})
    jud, dec = load(lang, "judged.json", {}), load(lang, "decisions.json", {})
    files = [
        p
        for p in (ROOT / "crates" / ("lang-" + LANGCRATE.get(lang, lang))).rglob("*")
        if p.suffix in (".yaml", ".rs") and p.is_file()
    ]
    changed = 0
    for rid, r in rs.items():
        d = dec.get(rid)
        ok = verdict(r, cen, den, jud.get(rid))[3]
        want = (
            d["on"]
            if d
            else (ok if rid in den or r["category"] in BAD else r["level"] != "off")
        )
        if want == (r["level"] != "off"):
            continue
        done = False
        for f in files:
            t = f.read_text()
            if f.suffix == ".yaml":
                m = re.search(
                    rf"^id: {re.escape(rid)}\n(?:(?!---).*\n)*?severity: \w+", t, re.M
                )
                new = "warn" if want else "off"
                pat, rep = r"severity: \w+$", f"severity: {new}"
            else:
                m = re.search(
                    rf'id: "{re.escape(rid)}",\s+category: \w+,\s+default: \w+', t
                )
                pat, rep = r"default: \w+$", "default: " + ("Warn" if want else "Off")
            if not m:
                continue
            done = True
            t2 = t[: m.start()] + re.sub(pat, rep, m.group(0)) + t[m.end() :]
            if t2 != t:
                f.write_text(t2, newline="\n")
                changed += 1
                done = True
                print(
                    f"{rid}: {r['level']} -> {rep.split()[-1]} in {f.relative_to(ROOT)}"
                )
        if not done:  # a shared rule: the language's own default goes into `lint-defaults` of its lang.yaml
            f = ROOT / "crates" / ("lang-" + LANGCRATE.get(lang, lang)) / "lang.yaml"
            t = f.read_text()
            row = f"  {rid}: {'warn' if want else 'off'}\n"
            if not re.search(r"^lint-defaults:", t, re.M):
                t = t.rstrip("\n") + "\nlint-defaults:\n"
            if f"  {rid}:" not in t:
                t = (
                    re.sub(
                        r"(^lint-defaults:\n(?:  .*\n)*)",
                        lambda m: m.group(1) + row,
                        t + "\n",
                        count=1,
                        flags=re.M,
                    ).rstrip("\n")
                    + "\n"
                )
                f.write_text(t, newline="\n")
                changed += 1
            print(f"{rid}: shared, lint-defaults in {f.relative_to(ROOT)}")
    print(f"{changed} rule files changed")


def main():
    if len(sys.argv) < 3 or sys.argv[2] not in LANGS:
        sys.exit(__doc__)
    step, lang, rest = sys.argv[1], sys.argv[2], sys.argv[3:]
    if step == "rules":
        rules(lang)
    elif step == "conf":
        conf(lang)
    elif step == "census-fetch":
        census_fetch(lang, int(rest[0]) if rest else 200)
    elif step == "census":
        census(lang)
    elif step == "density":
        density(lang, rest)
    elif step == "sample":
        sample(lang, int(rest[0]) if rest else 50, int(rest[1]) if len(rest) > 1 else 1)
    elif step == "apply":
        apply(lang)
    elif step == "table":
        table(lang)
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
