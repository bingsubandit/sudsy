"""Renders Markdown with cmark-gfm (the GFM reference implementation, cmarkgfm 2025.10.22): reads a JSON list of
sources on stdin and prints the JSON list of their HTML (tables, strikethrough, task lists, footnotes; no extended autolinks;
raw HTML kept)."""

import json, sys
import cmarkgfm.cmark as c

OPTS = c.Options.CMARK_OPT_FOOTNOTES | c.Options.CMARK_OPT_UNSAFE | c.Options.CMARK_OPT_VALIDATE_UTF8
EXT = ["table", "strikethrough", "tasklist"]
print(json.dumps([c.markdown_to_html_with_extensions(s, OPTS, extensions=EXT) for s in json.load(sys.stdin)]))
