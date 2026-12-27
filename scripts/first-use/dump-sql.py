"""Prints the sqlglot tree of each SQL file in argv, one JSON line per file: {"tree", "comments"} or {"error"}.
The dialect is read from the path: a folder named mysql, tsql (T-SQL), postgres, sqlite, bigquery, snowflake...
(first match; none is sqlglot's own dialect). Left out on purpose: keyword, function and unquoted identifier case (the formatter's case options), white space, the spelling of a
number or string quote beyond its value (sqlglot's tree holds values, not tokens), the position of comments and empty statements holding only a comment (only
their texts are compared), (Var, kinds, units, an unparsed statement outside its quotes, the white
space of an unparsed statement).  Everything else of the tree is compared as sqlglot read it."""

import json, re, sys
import sqlglot
from sqlglot import exp
from sqlglot.dialects.dialect import Dialect

DIALECTS = {"mysql": "mysql", "tsql": "tsql", "postgres": "postgres", "sqlite": "sqlite", "bigquery": "bigquery",
            "snowflake": "snowflake", "oracle": "oracle", "redshift": "redshift", "duckdb": "duckdb"}


def dialect_of(path):
    for part in path.lower().replace("\\", "/").split("/"):
        if part in DIALECTS:
            return DIALECTS[part]
    return None


KEEP = ("Literal",)  # the text of a string or a number is compared as written; a quoted name too (see plain)
SPACE = re.compile(r"\s+")
PUNCT = re.compile(r" ?([(),=:*#<>|&+\-/%\[\]@;.]) ?")


def command_text(t):
    """An unparsed statement keeps its source text: white space collapsed, case kept inside quotes only."""
    parts = re.split(r"('(?:[^']|'')*'|\"(?:[^\"]|\"\")*\"|\[[^\]]*\]|`[^`]*`)", SPACE.sub(" ", t.strip()))
    # spaces around punctuation are the formatter's: `f (a)` and `f(a)`, `a=b` and `a = b`
    return "".join(p if i % 2 else PUNCT.sub(r"\1", p.lower()) for i, p in enumerate(parts)).strip()


def plain(x, keep=False):
    """sqlglot's tree without positions, comments and the case of keywords (Var, kind, unit ... are keywords)."""
    if isinstance(x, exp.Expression):
        if isinstance(x, exp.Command):
            e = x.args.get("expression")
            return {"Command": command_text(str(x.this)), "e": command_text(e if isinstance(e, str) else str(e.this) if e is not None else "")}
        k = type(x).__name__ in KEEP or (isinstance(x, exp.Identifier) and bool(x.args.get("quoted")))
        return {"c": type(x).__name__, **{a: plain(v, k) for a, v in x.args.items() if v not in (None, False, [])}}
    if isinstance(x, list):
        return [plain(v, keep) for v in x]
    if isinstance(x, str) and not keep:
        return x.lower()
    return x


for path in sys.argv[1:]:
    try:
        sql = open(path, encoding="utf-8").read()
        d = dialect_of(path)
        trees = [plain(e) for e in sqlglot.parse(sql, read=d, error_level=sqlglot.ErrorLevel.RAISE) if e is not None and not isinstance(e, exp.Semicolon)]
        comments = []
        for t in Dialect.get_or_raise(d).tokenize(sql):
            comments.extend(c for c in (t.comments or []))
        print(json.dumps({"tree": plain(trees), "comments": comments}))
    except Exception as e:  # parse and token errors: the original cannot be compared
        print(json.dumps({"error": str(e).replace("\n", " ")[:200]}))
