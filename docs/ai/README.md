# Sudsy docs

Current state only; history is in git. Update the doc of the area you change in the same commit. Agents start with [development/agent-brief.md](development/agent-brief.md).

| Doc | Covers |
|---|---|
| [architecture/overview.md](architecture/overview.md) | Crates, dependency rules, data flow, versioned boundaries |
| [architecture/syntax-tree.md](architecture/syntax-tree.md) | Lossless tree, trivia rule, grammars and codegen, wire encoding |
| [architecture/csharp-worker.md](architecture/csharp-worker.md) | .NET worker, protocol, workspace, lifecycle |
| [architecture/adding-a-language.md](architecture/adding-a-language.md) | Adding a tree-sitter language: steps and per-language cost |
| [design/defaults.md](design/defaults.md) | The rule for format defaults, every changed default with its sweep numbers, the clear losers kept |
| [design/unification.md](design/unification.md) | Plan: moving the older languages onto the shared core, rule clusters, ordered steps |
| [design/cpp-format.md](design/cpp-format.md) | Plan: the mechanisms that take C/C++ format parity from 4,597 to 5,644 files, upper bounds per step |
| [design/site-refresh.md](design/site-refresh.md) | Plan: rule pages, rule list and rule descriptions of the public site |
| [design/landing-page.md](design/landing-page.md) | Plan: the landing page of the public site |
| [design/init.md](design/init.md) | Plan: interactive `sudsy init` |
| [design/discoverability.md](design/discoverability.md) | Plan: how people and agents find Sudsy (site pages, registry metadata, agents, integrations); phase 1 built |
| [design/agent-integration.md](design/agent-integration.md) | Plan: agent benchmark (built: feature pairs and a matched stack comparison, `tools/agent-bench`, `scripts/agent-bench.sh`), actionable output, fix ids, new-only findings, hooks, MCP server |
| [design/agent-workflows.md](design/agent-workflows.md) | Evidence: which tool behaviours save agents turns and tokens (hooks, one check command, actionable messages, changed-only output), 12 experiments on Haiku and Sonnet |
| [design/hard-cases.md](design/hard-cases.md) | Hard cases left open by unification steps, each with its numbers and missing capability |
| [development/no-reference-tool.md](development/no-reference-tool.md) | Planning a language or leg that has no reference tool to compare with: corpus, decision table, checklist, numbers |
| [design/symbol-index.md](design/symbol-index.md) | Plan: names across files and dependencies for lint rules (types, functions, members), phases and checkpoints |
| [design/makefile.md](design/makefile.md) | Evidence for the Makefile format: sources (mbake is a partial tool), corpus and split, decision table, agreement, stable, step 2 |
| [design/dockerfile.md](design/dockerfile.md) | Evidence for the Dockerfile format: sources (dockerfmt is primary), corpus and split, decision table, agreement, stable |
| [design/go.md](design/go.md) | Plan: Go, parser and revive lint, phases and checkpoints |
| [architecture/language-packs.md](architecture/language-packs.md) | Language packs, switched off (every release has all languages built in): the `pack-mode` feature, manifest, cache, ABI check |
| [architecture/incremental.md](architecture/incremental.md) | Salsa query graph, backdating, parallelism |
| [formatting/engine.md](formatting/engine.md) | Layout doc, printer, shapes, directives, comments, safety check |
| [formatting/csharp.md](formatting/csharp.md) | C# formatter and options |
| [formatting/json.md](formatting/json.md) | JSON/JSONC parser, formatter, options |
| [formatting/jupyter.md](formatting/jupyter.md) | Notebooks: JSON host, Python cells as embedded regions, parity |
| [formatting/css.md](formatting/css.md) | CSS / SCSS / Less hand-written parser, Prettier-style formatter, options, conformance |
| [formatting/yaml.md](formatting/yaml.md) | YAML parser, data model, formatter, options |
| [formatting/github-actions.md](formatting/github-actions.md) | GitHub Actions workflows and `action.yml`: selection by path, embedded `run:` scripts, rules after actionlint |
| [formatting/js.md](formatting/js.md) | JavaScript, TypeScript, JSX and TSX: oxc parser and its adapter, formatter (statements, declarations, literals), conformance |
| [formatting/python.md](formatting/python.md) | Python parser (ruff), adapter, formatter after `ruff format`, options, parity, conformance |
| [formatting/php.md](formatting/php.md) | PHP: mago-syntax parser and its adapter, inline HTML, formatter, options, conformance |
| [formatting/ruby.md](formatting/ruby.md) | Ruby: Prism parser through an FFI wrapper and its adapter, heredocs, `__END__`, formatter, options, conformance |
| [formatting/kotlin.md](formatting/kotlin.md) | Kotlin: ktrs-parser and its adapter (CRLF, depth guard, `.kts` scripts), limits, the ktlint-style layout, rules, conformance, parity |
| [formatting/sql.md](formatting/sql.md) | SQL: the hand-written parser, dialects, the formatter and its sqlfluff parity, conformance |
| [formatting/toml.md](formatting/toml.md) | TOML parser (tree-sitter), formatter, options, conformance |
| [formatting/xml.md](formatting/xml.md) | XML parser (tree-sitter), well-formedness checks, formatter, options, conformance |
| [formatting/html.md](formatting/html.md) | HTML parser (tree-sitter, forked grammar), tree shape, conformance corpus, options |
| [formatting/editorconfig.md](formatting/editorconfig.md) | `.editorconfig` parser (tree-sitter), formatter, options, conformance |
| [formatting/procfile.md](formatting/procfile.md) | Procfile line parser (shared), formatter, options, rules, conformance |
| [formatting/ini.md](formatting/ini.md) | `.ini` parser (tree-sitter), formatter, options, rules, conformance |
| [formatting/gitignore.md](formatting/gitignore.md) | `.gitignore`-syntax files parser (tree-sitter), formatter, rules, conformance |
| [formatting/dockerfile.md](formatting/dockerfile.md) | Dockerfile parser (tree-sitter), formatter, options, grammar gap, conformance |
| [formatting/shell.md](formatting/shell.md) | Shell (sh and Bash) parser (tree-sitter), formatter after shfmt, parser limits, conformance |
| [formatting/powershell.md](formatting/powershell.md) | PowerShell parser (tree-sitter), formatter after PSScriptAnalyzer's Invoke-Formatter, parity, conformance |
| [formatting/protobuf.md](formatting/protobuf.md) | Protobuf parser (tree-sitter), formatter after `buf format`, parity, conformance |
| [formatting/go.md](formatting/go.md) | Go parser (forked tree-sitter-go), no formatter (gofmt), revive lint parity, mapping table, conformance |
| [formatting/graphql.md](formatting/graphql.md) | GraphQL parser (tree-sitter), formatter after Prettier, grammar gaps, rules, parity |
| [formatting/markdown.md](formatting/markdown.md) | Markdown parser (two tree-sitter grammars), formatter, safety checks, rules, conformance |
| [formatting/cpp.md](formatting/cpp.md) | C and C++: lossless lexer, unwrapped-line structure, `#if` groups, formatter, conformance |
| [formatting/presets.md](formatting/presets.md) | Preset list and notes |
| [parity/README.md](parity/README.md) | Parity catalog: what yamllint, Prettier, Biome, eslint-plugin-jsonc, StyleCop, CSharpier do and where Sudsy stands |
| [parity/queue.md](parity/queue.md) | Generated parity queue: priority table with the new-language rows, per tool unclassified count, gaps by files, lint rules by missed findings, with fix notes |
| [rules/engine.md](rules/engine.md) | Rule trait, scopes, layers and depth, levels, fixes, suppressions |
| [rules/builtin.md](rules/builtin.md) | Built-in rules |
| [rules/semantics.md](rules/semantics.md) | Flow graphs, analyses, summaries, compiler agreement |
| [rules/patterns.md](rules/patterns.md) | Pattern rule files |
| [rules/plugins.md](rules/plugins.md) | Wasm plugins and `plugin-sdk` |
| [config/sudsy-yaml.md](config/sudsy-yaml.md) | Config model, resolution, extends, overrides, schema |
| [config/editorconfig.md](config/editorconfig.md) | `.editorconfig` mapping |
| [config/cli.md](config/cli.md) | Commands, exit codes, output formats |
| [editor/lsp.md](editor/lsp.md) | LSP server behaviour, analysis thread, cancellation |
| [editor/vscode.md](editor/vscode.md) | VS Code extension, packaging, dogfooding |
| [performance/numbers.md](performance/numbers.md) | Current numbers per hot path |
| [performance/tooling.md](performance/tooling.md) | How to measure: bench.sh, perf-bench, speed scripts |
| [performance/checklist.md](performance/checklist.md) | The patterns that overran the bench, and the local allocation check |
| [development/agent-brief.md](development/agent-brief.md) | The standard brief of a build agent: working files, checks, finish, landing, report |
| [development/dev-loop.md](development/dev-loop.md) | Build, gate, scripts, Windows/Git Bash/WSL notes |
| [development/parity.md](development/parity.md) | `parity.sh`: differential tests against upstream tools |
| [development/testing.md](development/testing.md) | Test layers, corpora, conformance |
| [development/grammar-forks.md](development/grammar-forks.md) | Forked tree-sitter grammars: layout, `grammar-path`, `scripts/grammar-regen.sh` |
| [development/rule-texts.md](development/rule-texts.md) | The `description` and `why` texts of a rule: where they live, how to write them, three examples |
| [development/site.md](development/site.md) | The public rule documentation site: build, data sources, deploy switch |
| [development/ci-release.md](development/ci-release.md) | CI jobs, release process, placeholders |
| [development/release-checklist.md](development/release-checklist.md) | What a release needs beyond the code: done and open items |
| [roadmap.md](roadmap.md) | Deliberately not built or deferred |
| [bugs.md](bugs.md) | Known open bugs: symptom, cause, suggested fix |
| [first-use.md](first-use.md) | First-use sweep of 29 well-known repos with default settings: crashes, unstable and refused files, lint false positives, minimal inputs |
