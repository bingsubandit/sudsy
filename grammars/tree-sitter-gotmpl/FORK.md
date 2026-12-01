# Copy of tree-sitter-go-template

Upstream: ngalaiko/tree-sitter-go-template at commit 06b2fd2 (grammar 0.19.5, MIT, [LICENSE](LICENSE)), the root grammar `gotmpl` (`grammar.js` is `make_grammar('gotmpl')`; `dialects/helm` is not used). `src/` is the generated parser (ABI 15).

Changes: `bindings/rust` is rewritten for the `tree-sitter-language` crate and the symbol the parser exports (`tree_sitter_gotmpl`; upstream's crate binds `tree_sitter_go_template`, which does not link and uses the tree-sitter 0.19 API). Grammar change: a pipeline may end with a `|` and nothing after it (`chained_pipeline` in `make_grammar.js`; Go's parser accepts it, `helm template` renders it). `src/` is regenerated with `tree-sitter generate` in this folder.
