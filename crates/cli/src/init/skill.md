---
name: sudsy
description: Sudsy tasks in this repo: fix or silence a Sudsy finding, change sudsy.yaml (rule levels and options, per-path overrides, presets, format options), or write a Sudsy rule (YAML pattern rule or WASM plugin). Not for running the formatter or linter, which the hooks do.
---

# Sudsy

The hooks (`.claude/settings.json`) lint each edit and fix and format when you stop: while they are installed, do not run Sudsy yourself. Without them, the one command after changes is `sudsy fix --unsafe`: it fixes what it can, formats and lists what is left.

## A finding to fix or silence

- Fix it in the code first. `sudsy rules <id>` explains a rule: what it reports, why, its options, the presets that turn it on. `sudsy rules <text>` searches ids, descriptions and the ids of other tools (`sudsy rules truthy`); `--language <lang>` narrows it. Use that to find the rule behind a behaviour.
- `sudsy fix` applies the safe fixes (and the unsafe ones when `fix: { unsafe: true }` is in `sudsy.yaml`; `--safe` skips them). A finding with `fix ab12cd (unsafe)` or `(suggestion)` has an id: `sudsy fix --apply ab12cd,ef34gh` applies exactly those (suggestions only this way). Ids change when the line's text changes; read them again after an edit. An unknown id exits 2 and lists the current ones.
- `sudsy fix --unsafe` applies every safe and unsafe fix at once. Fine when the project has tests you run afterwards and you read the diff; otherwise apply the ids you checked.
- Silence only when the finding is wrong here, with the rule id (no id silences every rule). Comments in the file's own syntax:

```python
# sudsy-disable-next-line team/no-print
print("a")
print("b")  # sudsy-disable-line team/no-print
# sudsy-disable team/no-print
# sudsy-enable team/no-print
# sudsy-disable-file team/no-print
```

- JSON has no comments: turn the rule off for that path with `overrides` (below). Change a rule for the whole project in `sudsy.yaml`, not with many comments.
- Only the findings your change added: `sudsy check --new` (against `HEAD`), `--new=origin/main` (against a branch). The exit code counts only those.
- Exit codes: 0 clean; 1 an error-level finding or an unformatted file; 2 a file or the config could not be processed, an unknown fix id, or `sudsy rules` found nothing.

## sudsy.yaml

Nearest `sudsy.yaml` above the working directory. Unknown keys and bad values are errors with line and column. `sudsy config print` shows every resolved value, format options of each language included, with where it came from.

```yaml sudsy.yaml
extends:
  [preset:python/ruff] # presets built into the binary: preset:<language>/<name>
lint:
  rules:
    no-debugger: error # off | warn | error
    max-line-length:
      { level: warn, options: { max: 100 } } # `sudsy rules <id>` lists options
    team/no-print: warn # rules from plugins.patterns, same syntax
python: # a language section: format and lint, also json:, yaml:, ...
  format: { line_width: 100, quote_style: single }
overrides: # globs relative to this file
  - files: ["tests/**"]
    python: { lint: { rules: { no-debugger: "off" } } }
plugins:
  patterns: ["rules/*.yaml"]
```

- Order of precedence: CLI flags, `overrides`, the language section, top-level `format:` (shared keys such as `line_width`, `indent_size`, `indent_style`), `extends`, `.editorconfig`, defaults.
- Quote `"off"` in flow syntax; `extends` also takes files relative to this one (`./base.yaml`).
- `include` and `exclude` are globs of the files Sudsy handles; explicit paths on the command line bypass them.

## A pattern rule

A YAML file per rule, matched against the syntax tree, so spacing and comments do not matter. `$X` is one node, `$$$ARGS` any run of siblings. Ids must not equal a built-in's; use a `team/` prefix.

```yaml rules/no-print.yaml
id: team/no-print
language: python
message: use logging, not print($$$ARGS)
severity: warn
rule:
  pattern: print($$$ARGS)
fix: logging.info($$$ARGS)
fix-kind: unsafe # safe | unsafe (default) | suggestion
```

- Conditions: `pattern`, `kind` (the grammar's node kind: `sudsy debug tree <file>` prints a file's syntax tree, any language, one node per line with its kind, byte range and token text), `regex`, `inside`, `not-inside`, `has`, `not-has`, `all`, `any`, `not`; `constraints:` test what a metavariable captured. Unknown keys are errors. Reference: [docs/rules.md](https://github.com/bingsubandit/sudsy/blob/v@VERSION@/docs/rules.md).
- Test it without cargo or xtask: list the file under `plugins: patterns:`, write a small file with a hit and a near miss, run `sudsy check --rule team/no-print path/to/sample.py`. The report shows each finding with its fix; then `sudsy fix --apply <id>` on a copy shows the rewrite. With the MCP server, `test_rule` runs rule text on a `code` snippet before you save it.

## A WASM plugin rule

Only when a pattern cannot say it: flow analysis (reachability, what a value can be at a point), counting or thresholds, logic across several nodes, rules over the whole project (collect in each file, report at the end), C# semantic facts. Otherwise write a pattern rule.

- Interface: [wit/rules.wit](https://github.com/bingsubandit/sudsy/blob/v@VERSION@/wit/rules.wit) (`sudsy:rules`, unstable until 1.0; a plugin built for another version is refused with a rebuild hint). A plugin in another language needs only that file. The Rust SDK [crates/plugin-sdk](https://github.com/bingsubandit/sudsy/tree/v@VERSION@/crates/plugin-sdk) is not on crates.io: use it as a git dependency pinned to this Sudsy version, `plugin-sdk = { git = "https://github.com/bingsubandit/sudsy", tag = "v@VERSION@" }`.
- [tests/plugins/sample](https://github.com/bingsubandit/sudsy/tree/v@VERSION@/tests/plugins/sample) is a complete plugin: a node rule with options and a fix, a flow-graph rule, a project rule, a layout rule. Copy it (its `Cargo.toml` has a path dependency; use the git one).
- Build: `rustup target add wasm32-wasip2`, then `cargo build --release --target wasm32-wasip2` (`crate-type = ["cdylib"]`; the rule implements `Rule` and is exported with `plugin_sdk::export_plugin!(name: "team", rules: [("json", &NoDebugFlag)])`). The rule id is `<name>/<rule id>`.
- Register it like any rule: levels and options under `lint.rules`, in the section of the rule's language:

```yaml wasm
plugins: { wasm: ["plugins/team.wasm"] }
json:
  lint:
    rules:
      team/no-debug-flag: { level: error, options: { key: debug } }
```

- Test natively with the dev-dependency `plugin-sdk = { git = "https://github.com/bingsubandit/sudsy", tag = "v@VERSION@", features = ["testing"] }`: `expect` (source with `//^^^ rule-id` markers under the lines that must be reported), `fix_with`, `lint_with` run the rule without building Wasm. Then once end to end: `sudsy check --rule team/no-debug-flag sample.json`.
- A sandboxed rule has no files, network or environment, about 10 s per call and 64 MiB. A trap or an error disables the whole plugin for the run with one diagnostic at the file start.
