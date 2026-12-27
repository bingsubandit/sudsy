"""Independent meaning check of `sudsy format`: the syntax tree and the comments of each file, read by a parser that
is not ours, before and after.  python3 -I trees.py BEFORE_DIR AFTER_DIR OUT.json [LANG...]
Both directories hold the same relative paths (BEFORE the original files, AFTER what sudsy wrote). Per language a
dump program (scripts/first-use/dump.*) prints one JSON object per file, {"tree": ..., "comments": [...]} or
{"error": ...}; this driver compares the trees (after the language's normalisation: what the formatter may change
on purpose) and the multiset of comment texts (whitespace collapsed).  Tools: $FIRSTUSE_TOOLS (default
$CARGO_TARGET_DIR/tools), see docs/ai/first-use.md for the pinned versions."""

import collections, json, os, pathlib, subprocess, sys

HERE = pathlib.Path(__file__).resolve().parent
TOOLS = pathlib.Path(
    os.environ.get("FIRSTUSE_TOOLS")
    or pathlib.Path(os.environ.get("CARGO_TARGET_DIR", ".")) / "tools"
)
JS = [".js", ".jsx", ".mjs", ".cjs", ".ts", ".tsx", ".mts", ".cts"]


def env_of(lang):
    e = dict(os.environ)
    if lang == "ruby":
        r = TOOLS / "ruby"
        e.update(LD_LIBRARY_PATH=f"{r}/lib", GEM_HOME=str(r / "gems"))
    e["FIRSTUSE_TOOLS"] = str(TOOLS)
    e["FIRSTUSE_TMP"] = str(TOOLS)
    e.update(LANGS[lang].get("env", {}))
    if lang in ("js", "css", "html", "vue", "svelte", "markdown", "angular"):
        e["NODE_PATH"] = str(TOOLS / "node/node_modules")
    if lang == "go":
        e.update(
            GOROOT=str(TOOLS / "go"),
            GOCACHE=str(TOOLS / "gocache"),
            GOPATH=str(TOOLS / "gopath"),
            GOFLAGS="-mod=mod",
        )
    return e


def node_dump(name):
    return ["node", str(HERE / name)]


# lang: extensions, command (files are appended), one process per file or one for all
LANGS = {
    "ruby": dict(
        exts=[".rb", ".rake"],
        cmd=lambda: [str(TOOLS / "ruby/bin/ruby"), str(HERE / "dump.rb")],
        batch=True,
    ),
    "js": dict(exts=JS, cmd=lambda: node_dump("dump-js.js"), batch=True),
    "css": dict(
        exts=[".css", ".scss", ".less"],
        cmd=lambda: node_dump("dump-css.js"),
        batch=True,
    ),
    "html": dict(exts=[".html", ".htm"], cmd=lambda: node_dump("dump-web.js"), batch=True),
    "angular": dict(exts=[".component.html"], cmd=lambda: node_dump("dump-web.js"), batch=True, env=dict(FIRSTUSE_ANGULAR="1")),
    "vue": dict(exts=[".vue"], cmd=lambda: node_dump("dump-web.js"), batch=True),
    "svelte": dict(exts=[".svelte"], cmd=lambda: node_dump("dump-web.js"), batch=True),
    "markdown": dict(exts=[".md", ".markdown"], cmd=lambda: node_dump("dump-web.js"), batch=True),
    "sql": dict(exts=[".sql"], cmd=lambda: [str(TOOLS / "py/bin/python"), str(HERE / "dump-sql.py")], batch=True),
    "shell": dict(
        exts=[".sh", ".bash"],
        cmd=lambda: [str(TOOLS / "shfmt"), "--to-json", "-ln", "bash"],
        batch=False,
    ),
    "go": dict(exts=[".go"], cmd=lambda: [str(TOOLS / "go-dump")], batch=True),
    "java": dict(
        exts=[".java"],
        cmd=lambda: [str(TOOLS / "jdk/bin/java"), str(HERE / "Dump.java")],
        batch=True,
    ),
    "php": dict(
        exts=[".php"],
        cmd=lambda: [str(TOOLS / "php/php"), str(HERE / "dump.php")],
        batch=True,
    ),
    "rust": dict(
        exts=[".rs"],
        cmd=lambda: [str(TOOLS / "rustdump/target/release/rustdump")],
        batch=True,
    ),
}


def dump_shell(raw):
    """shfmt --to-json: positions out, comments collected."""
    comments = []

    def strip(x):
        if isinstance(x, dict):
            return {
                k: strip(v)
                for k, v in x.items()
                if not (isinstance(v, dict) and "Offset" in v) and k != "Comments"
            }
        return [strip(v) for v in x] if isinstance(x, list) else x

    def grab(x):
        if isinstance(x, dict):
            for c in x.get("Comments", []) or []:
                comments.append(c.get("Text", ""))
            for v in x.values():
                grab(v)
        elif isinstance(x, list):
            for v in x:
                grab(v)

    grab(raw)
    return {"tree": strip(raw), "comments": comments}


def run(lang, files):
    spec = LANGS[lang]
    cmd = spec["cmd"]()
    out = []
    if spec["batch"]:
        for i in range(0, len(files), 400):
            r = subprocess.run(
                cmd + [str(f) for f in files[i : i + 400]],
                capture_output=True,
                env=env_of(lang),
                timeout=3000,
            )
            lines = r.stdout.decode(errors="replace").split("\n")[:-1]
            if len(lines) != len(files[i : i + 400]):
                raise SystemExit(
                    f"{lang}: dump gave {len(lines)} lines for {len(files[i:i + 400])} files: {r.stderr.decode()[-500:]}"
                )
            out += [json.loads(l) for l in lines]
        return out
    for f in files:
        r = subprocess.run(
            cmd, stdin=open(f, "rb"), capture_output=True, env=env_of(lang), timeout=120
        )
        if r.returncode:
            out.append({"error": r.stderr.decode(errors="replace")[-200:]})
        else:
            out.append(dump_shell(json.loads(r.stdout)))
    return out


def first_diff(a, b, path="$"):
    if a == b:
        return None
    if isinstance(a, list) and isinstance(b, list):
        for i, (x, y) in enumerate(zip(a, b)):
            d = first_diff(x, y, f"{path}[{i}]")
            if d and i == 0 and isinstance(x, str) and isinstance(y, str):  # another kind of node: show both
                return f"{path}: {json.dumps(a)[:220]} vs {json.dumps(b)[:220]}"
            if d:
                return d
        return f"{path}: length {len(a)} vs {len(b)}"
    if isinstance(a, str) and isinstance(b, str) and len(a) > 40:
        i = next(
            (i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b))
        )
        return f"{path}: ...{a[max(0, i - 60):i + 60]!r} vs ...{b[max(0, i - 60):i + 60]!r}"
    if isinstance(a, dict) and isinstance(b, dict):
        for k in sorted(set(a) | set(b)):
            d = first_diff(a.get(k), b.get(k), f"{path}.{k}")
            if d:
                return d
    return f"{path}: {json.dumps(a)[:160]} vs {json.dumps(b)[:160]}"


# Languages whose formatter reflows line comments (Java: `//a` is `// a`, a long one wraps): their words are compared.
REFLOWS = {"java"}


def comment_words(c, lang):
    """The comparison units of a comment: the whitespace-normalised text, or the words of a reflowed line comment."""
    if lang in REFLOWS and c.startswith("//"):
        return c[2:].split()
    return [" ".join(c.split())]


def main():
    before, after, outp = (pathlib.Path(a) for a in sys.argv[1:4])
    only = sys.argv[4:] or list(LANGS)
    res = {
        "checked": collections.Counter(),
        "orig_unparsable": collections.Counter(),
        "broken": [],
        "changed": [],
        "comments": [],
    }
    for lang in only:
        exts = LANGS[lang]["exts"]
        files = sorted(
            p.relative_to(before)
            for p in before.rglob("*")
            if p.is_file()
            and any(p.name.lower().endswith(x) for x in exts)
            and not (lang == "html" and p.name.lower().endswith(".component.html") and "angular" in only)
            and (after / p.relative_to(before)).is_file()
        )
        if not files:
            continue
        da, db = run(lang, [before / f for f in files]), run(
            lang, [after / f for f in files]
        )
        for f, a, b in zip(files, da, db):
            if "error" in a:
                res["orig_unparsable"][lang] += 1
                continue
            res["checked"][lang] += 1
            if "error" in b:
                res["broken"].append(
                    {"file": str(f), "check": lang, "message": b["error"][:200]}
                )
                continue
            if a.get("compiled") is not None and b.get("compiled") is not None:  # Sass, Less: the compiler's output decides
                d = (
                    None
                    if a["compiled"] == b["compiled"]
                    else "compiled output: " + first_diff(a["compiled"], b["compiled"])
                )
                k = "ckeep"
            else:
                d = first_diff(a["tree"], b["tree"])
                k = "keep"
            # names read by their case (classes, ids, variables, custom properties)
            if (
                d is None
                and a.get(k) is not None
                and collections.Counter(a[k]) != collections.Counter(b[k])
            ):
                d = "case-sensitive names: " + json.dumps(
                    sorted(
                        (
                            collections.Counter(a[k]) - collections.Counter(b[k])
                        ).elements()
                    )[:4]
                )
            if d:
                res["changed"].append(
                    {"file": str(f), "check": lang, "detail": d[:600]}
                )
            ca, cb = (
                collections.Counter(
                    w for c in x["comments"] for w in comment_words(c, lang)
                )
                for x in (a, b)
            )
            if ca != cb:
                lost, gained = (
                    list((ca - cb).elements())[:3],
                    list((cb - ca).elements())[:3],
                )
                res["comments"].append(
                    {
                        "file": str(f),
                        "check": lang,
                        "detail": json.dumps({"lost": lost, "gained": gained})[:600],
                    }
                )
    outp.write_text(json.dumps(res, indent=1))
    print(
        f"checked {dict(res['checked'])}, unparsable {dict(res['orig_unparsable'])}, broken {len(res['broken'])}, "
        f"tree changed {len(res['changed'])}, comments changed {len(res['comments'])}"
    )


main()
