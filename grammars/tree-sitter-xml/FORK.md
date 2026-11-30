# Fork of tree-sitter-xml

Upstream: crates.io `tree-sitter-xml` 0.7.0 (tree-sitter-grammars/tree-sitter-xml, MIT, by ObserverOfTime and Amaan Qureshi). Regenerate `src/parser.c` after editing `grammar.js` with `scripts/grammar-regen.sh xml`; `src/scanner.c` and `common/` are upstream's. Only the XML grammar is kept (no DTD grammar, queries or highlights); `bindings/rust` is trimmed to the language constant.

Changes (input the upstream grammar rejects):
- `grammar.js` `document`: a document may be a prolog without a root element (an XML declaration and comments: `copyright.xml` license headers, template markup in `.xml` files).
