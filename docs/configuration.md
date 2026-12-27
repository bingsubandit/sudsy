# Configuration

Sudsy reads one `sudsy.yaml` (or `sudsy.yml`) for all languages. The nearest file above the working directory applies. An empty file means the defaults.

```sh
sudsy init                       # in a terminal: questions with defaults, then the files
sudsy init --preset python/ruff   # write a starter sudsy.yaml
sudsy config print src/app.py     # show every resolved value and its source
```

## Example

```yaml
# sudsy.yaml
extends: [preset:js/eslint-recommended, preset:python/ruff, ./base.yaml]
include:
  ["src/**"] # globs relative to this file; empty means everything
exclude:
  ["**/generated/**"] # in addition to .gitignore
analysis: standard # fast | standard (default) | deep
skip_minified: true # default; false also handles minified files
fix:
  { unsafe: false } # true: `sudsy fix` also applies unsafe fixes (`--safe` skips them once)
output: human # human | concise | json | sarif | github: default of `--format`
format:
  { line_width: 100 } # shared by every language
languages: { php: on, markdown: off }
plugins: { patterns: ["rules/*.yaml"], wasm: ["rules/team.wasm"] }
python:
  format: { quote_style: single }
  lint:
    rules:
      no-print: warn
      max-line-length: { level: warn, options: { max: 100 } }
overrides:
  - files: ["tests/**"]
    python: { lint: { rules: { no-print: "off" } } }
```

- Unknown keys, unknown rule ids and invalid values are errors. The message gives file, line and column.
- Booleans are only `true` and `false`. `off` is a plain string.
- `languages:` turns a language `on` or `off`. A language that is not released yet is off until you turn it on: its files are skipped with one `note:` line naming it and the line to add (`languages: { php: on }`). The support table in the README marks these languages "off by default". `sudsy init --enable php` writes the line.
- Explicit file arguments bypass `include` and `exclude`.
- A walk leaves minified files out (a `.min.` name, or lines of more than 500 bytes on average in files over 4 KB that do not start with `{` or `[`) and says how many on one `note:` line. `skip_minified: false` handles them; files named on the command line always are.
- Config files over 1 MiB and plugin `.wasm` files over 32 MiB are refused.

## Presets

A preset is an ordinary config file built into the binary. Write its values by hand to get the same result. Presets are unversioned: `preset:csharp/google@1` is an error.

`extends: [preset:<language>/<name>]`. Presets are built into the binary.

| Language               | Presets                                                                                                                                                                                         |
| ---------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| C#                     | `csharp/csharpier-compat`, `csharp/dotnet-runtime`, `csharp/google`, `csharp/stylecop`, `csharp/unity`                                                                                          |
| CSS, SCSS, Less        | `css/stylelint-recommended`, `css/stylelint-standard`                                                                                                                                           |
| Dockerfile             | `dockerfile/hadolint` (add `shell/shellcheck`: hadolint runs ShellCheck on every `RUN`)                                                                                                         |
| GitHub Actions         | `github-actions/actionlint`                                                                                                                                                                     |
| GraphQL                | `graphql/graphql-eslint-recommended`                                                                                                                                                            |
| HCL (Terraform)        | `hcl/tflint-recommended`                                                                                                                                                                        |
| HTML, Vue, Svelte      | `html/html-validate-recommended`, `html/html-validate-standard`, `html/htmlhint`, `html/html-eslint-recommended`, `html/eslint-plugin-vue-recommended`, `html/eslint-plugin-svelte-recommended` |
| Java                   | `java/google`                                                                                                                                                                                   |
| JavaScript, TypeScript | `js/eslint-recommended`, `js/typescript-eslint-recommended`, `js/biome`, `js/biome-recommended`, `js/oxlint`                                                                                    |
| JSON                   | `json/prettier-compat`, `json/biome`, `json/dprint`, `json/eslint-plugin-jsonc-recommended`                                                                                                     |
| Kotlin                 | `kotlin/ktlint`                                                                                                                                                                                 |
| Makefile               | `makefile/checkmake`                                                                                                                                                                            |
| Markdown               | `markdown/prettier-compat`, `markdown/markdownlint`                                                                                                                                             |
| PHP                    | `php/phpstan`                                                                                                                                                                                   |
| PowerShell             | `powershell/psscriptanalyzer`                                                                                                                                                                   |
| Protobuf               | `protobuf/buf-standard`                                                                                                                                                                         |
| Python                 | `python/ruff`                                                                                                                                                                                   |
| Ruby                   | `ruby/rubocop`                                                                                                                                                                                  |
| Shell                  | `shell/shellcheck`                                                                                                                                                                              |
| SQL                    | `sql/sqlfluff`                                                                                                                                                                                  |
| TOML                   | `toml/taplo-compat`                                                                                                                                                                             |
| XML                    | `xml/csharpier-compat`                                                                                                                                                                          |
| YAML                   | `yaml/prettier-compat`, `yaml/yamllint`                                                                                                                                                         |

Without `extends`, each language uses Sudsy's defaults. For C# the default is Microsoft's layout.

What each preset matches, and how closely: [languages](languages.md).

## Keep your current style

Every parity number in [languages](languages.md) compares against the reference tool with its **default** config. If your project sets other options, copy them into `sudsy.yaml`. Then check the result on your code: the percentages do not apply to custom configs.

| You use                                         | Do this                    | Carries over                                                                                                                                                              | Does not carry over                                                                                                                                                                                                  |
| ----------------------------------------------- | -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Prettier, Biome, ESLint, stylelint, ruff, Black | `sudsy init --from <tool>` | The preset (for example `json/prettier-compat`), width, tabs, quotes and other mapped options, rule levels and options that have a Sudsy rule, ignore files as `exclude`. | Plugins, shared configs and rules Sudsy lacks. The command prints each one as `not migrated`. A JavaScript config file (`eslint.config.*`) is read only by running the installed tool (`--run-tools`), else refused. |

For ruff, `init --from ruff` reads `ruff.toml`, `.ruff.toml` or `pyproject.toml` `[tool.ruff]`: line length, indent width, target version, the `format` settings, and `select`, `extend-select`, `ignore` and `per-file-ignores` as rule levels of the `python/ruff` preset. `init --from black` reads `pyproject.toml` `[tool.black]`: line length, `skip-string-normalization`, `skip-magic-trailing-comma` and `target-version`. Black's style is `python/ruff`'s, and the Black parity numbers compare against `ruff format`.

`sudsy init` in a terminal sets up every language it finds (one line lists them) and asks only what it needs: when another tool's config was found, the style (keep your tools' settings, or Sudsy's defaults; two tools that set one value differently are asked about) and the lint set (Sudsy's default set, or add the rule sets of your tools); `Set up AI agents?` (the agent skill, the MCP server and the Claude Code hooks); and, when `.vscode/` or a GitHub remote exists, the VS Code extension with format on save and a GitHub Actions job. Where nothing is found the config holds Sudsy's defaults; `--preset <name>` picks a preset. One question asks which fixes `sudsy fix` applies: "Safe fixes only" or "Safe and unsafe fixes" (unsafe fixes can change behaviour, so review the diff). The recommended one is marked with its reason and is the default (also for `--yes`): unsafe is "recommended for new repos" (no git repository, or fewer than 20 commits), safe is "recommended for existing repos" (a shallow clone counts as existing). The unsafe answer is written as `fix: { unsafe: true }`; `--fix safe|unsafe` answers the question, and without a terminal the starter keeps safe. A JavaScript config (`eslint.config.js`, `stylelint.config.js`, `prettier.config.js`) is read by running the tool installed in `node_modules`, after asking (`--run-tools` answers yes; `--yes` and a missing terminal never run it). Every answer has a default, so Enter through all of them is sensible. Esc or Ctrl-C writes nothing. Nothing is asked without a terminal, with a CI variable set or with `--yes`. No file is overwritten: an existing `sudsy.yaml` stops the run, a JSON file is merged, anything else is left alone.

An AI agent sets a repository up by following the setup guide of the site (`setup.md`, the "AI agent" install tab), which maps each question to a flag.

`init --from` accepts: `yamllint`, `prettier`, `biome`, `eslint`, `stylelint`, `stylecop`, `csharpier`, `ruff`, `black`, `html-validate`, `htmlhint`, `html-eslint`. It writes only the differences from the extended presets. It replaces an existing `sudsy.yaml` only with `--force`. Details: [ai/config/cli.md](ai/config/cli.md#init---from).

## Where values come from

Highest priority first:

1. CLI flags (`--analysis`).
2. A matching `overrides` entry.
3. The language section (`python:`).
4. Top-level `format:` and `lint:`.
5. The `extends` chain. Presets rank below all files.
6. `.editorconfig`.
7. Built-in defaults.

Run `sudsy config print [file]` to see the result. Each value shows its source: `file:line`, `preset <name>`, `.editorconfig` or `default`.

## Format options

Set them under `format:` at the top level (all languages) or in a language section.

- Shared keys: `line_width`, `indent_size`, `indent_style`, `final_newline`, `end_of_line`, `bracket_spacing`, `array_bracket_spacing`. A language ignores a shared key it does not declare. Any other key at this level is an error.
- Each language adds its own keys. They are listed in [languages](languages.md) and in the editor schema.
- Section names are language names, the ones the editor schema lists: `js`, `python`, `csharp`, `hcl`, `shell`, and so on.

## Lint rules

```yaml
python:
  lint:
    rules:
      no-print: warn # off | warn | error
      max-line-length: { level: warn, options: { max: 100 } }
```

- Levels are `off`, `warn` and `error`.
- With no config, only rules that catch likely bugs are on. Style and naming rules are off.
- A preset turns on the rules that match a tool. Run `sudsy rules <id>` to see a rule's options and the presets that enable it.
- A rule named in another language's section is ignored there.

### Analysis levels

`analysis` sets how deep lint looks. The CLI flag `--analysis` overrides it.

| Level                | What runs                                                      |
| -------------------- | -------------------------------------------------------------- |
| `fast`               | Syntax-only rules.                                             |
| `standard` (default) | Adds rules that need semantic analysis of one file or project. |
| `deep`               | Adds project-wide rules.                                       |

A rule that cannot run at the chosen level is skipped, not failed.

## Overrides

`overrides` change settings for matching files. Each entry takes `files` and any `format`, `lint` or language section.

```yaml
overrides:
  - files: ["tests/**", "**/*_test.py"]
    python: { lint: { rules: { no-print: "off" } } }
```

## Suppression comments

Use the language's own comment syntax. Rule names are optional: with none, every rule is silenced.

| Comment                                            | Effect                                             |
| -------------------------------------------------- | -------------------------------------------------- |
| `sudsy-disable-next-line [rules]`                  | The next line.                                     |
| `sudsy-disable-line [rules]`                       | The line the comment ends on.                      |
| `sudsy-disable [rules]` ... `sudsy-enable [rules]` | A block. Without `enable`, to the end of the file. |
| `sudsy-disable-file [rules]`                       | The whole file.                                    |

```python
# sudsy-disable-next-line unused-import
import sys
```

Plain JSON has no comments. Use `overrides` with `"off"` there.

### Other tools' comments

The comments of the tools Sudsy replaces work too, so a migrated project keeps its suppressions. The names after the marker are the tool's rule names; Sudsy silences the rules that replace them (`sudsy rules` and the catalogs name the pairs). No names (or `all`) silences every rule; a name Sudsy has no rule for silences nothing.

| Language | Comments                                                                                                                                                        |
| -------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| JS, TS   | ESLint: `eslint-disable-next-line`, `eslint-disable-line`, `eslint-disable` / `eslint-enable` (typescript-eslint names with `@typescript-eslint/`)              |
| CSS      | Stylelint: `stylelint-disable-next-line`, `-disable-line`, `-disable` / `-enable`                                                                               |
| Python   | ruff and flake8: `# noqa`, `# noqa: F401`, `# ruff: noqa` (file), `# ruff: disable[..]` / `# ruff: enable[..]`                                                  |
| Ruby     | RuboCop: `# rubocop:disable Lint/X` (a block on its own line, one line after code), `rubocop:enable`, `rubocop:todo`, `rubocop:disable-next`                    |
| Go       | revive: `//revive:disable-next-line`, `//revive:disable-line`, `//revive:disable:rule` / `//revive:enable`                                                      |
| Markdown | markdownlint: `<!-- markdownlint-disable-next-line MD013 -->`, `-disable-line`, `-disable-file`, `-disable` / `-enable`                                         |
| YAML     | yamllint: `# yamllint disable-line rule:line-length`, `disable` / `enable`, `disable-file`; ansible-lint: `# noqa: rule`                                        |
| Java     | Checkstyle: `// CHECKSTYLE:OFF` / `// CHECKSTYLE:ON` (every rule), `// SUPPRESS CHECKSTYLE Check`                                                               |
| PHP      | PHPStan: `// @phpstan-ignore identifier` (the line, or the line below a comment of its own)                                                                     |
| SQL      | sqlfluff: `-- noqa: LT05`, `-- noqa: disable=..` / `-- noqa: enable=..`                                                                                         |
| HCL      | tflint: `# tflint-ignore: rule`, `# tflint-ignore-file: rule`                                                                                                   |
| HTML     | htmlhint: `<!-- htmlhint-disable-next-line rule -->`, `-disable` / `-enable`; html-validate: `<!-- html-validate-disable-next rule -->`, `-disable` / `-enable` |

The marker has to start the comment (Python, YAML, Ruby and the other `#` languages also take it after another tool's comment: `# pylint: disable=x  # noqa: E501`). Attribute and annotation forms (`@SuppressWarnings`, `[SuppressMessage]`, `#pragma warning`, PSScriptAnalyzer) and the shellcheck and hadolint comments (they apply to the next command or instruction) are not read.

## .editorconfig

`.editorconfig` is a fallback below your `extends` chain. Sudsy walks up from the file until a file says `root = true`.

| `.editorconfig` key                                                                                                                    | Sudsy option                                          |
| -------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------- |
| `indent_style`                                                                                                                         | `indent_style`                                        |
| `indent_size`, `tab_width`                                                                                                             | `indent_size`                                         |
| `max_line_length`                                                                                                                      | `line_width`                                          |
| `insert_final_newline`                                                                                                                 | `final_newline`                                       |
| `end_of_line` (`lf`, `crlf`)                                                                                                           | `end_of_line`                                         |
| `csharp_new_line_before_*`, `csharp_indent_labels`, `csharp_preserve_single_line_*`, `dotnet_sort_system_directives_first` and related | C# options (see [details](ai/config/editorconfig.md)) |

- Invalid values are ignored, not errors.
- A `csharp_space_*` key that Sudsy does not follow prints one warning per line on stderr.
- Other keys belong to other tools and are ignored.

## Commands

| Command                                                       | What it does                                                                                                                                                                                                                                                                                                                                                                                                                                             | Exit code                          |
| ------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------- |
| `sudsy format [--check] [paths]`                              | Format files. `--check` writes nothing.                                                                                                                                                                                                                                                                                                                                                                                                                  | 1 if `--check` finds changes       |
| `sudsy lint [paths]`                                          | Report diagnostics.                                                                                                                                                                                                                                                                                                                                                                                                                                      | 1 on any error                     |
| `sudsy fix [--unsafe \| --safe] [paths]`                      | Apply fixes, then format.                                                                                                                                                                                                                                                                                                                                                                                                                                | 1 if errors remain                 |
| `sudsy check [paths]`                                         | `format --check` plus `lint`. For CI.                                                                                                                                                                                                                                                                                                                                                                                                                    | 1 on any error or unformatted file |
| `sudsy rules [term] [--language <lang>]`                      | List rules, explain one by id, or search.                                                                                                                                                                                                                                                                                                                                                                                                                | 2 if nothing matches               |
| `sudsy config print [file]`                                   | Show resolved config and sources.                                                                                                                                                                                                                                                                                                                                                                                                                        | 0                                  |
| `sudsy init [--preset <name>] [--from <tool>] [--force]`      | In a terminal: ask (below), then write `sudsy.yaml`. Otherwise write a starter, or the migration of the `--from` tools.                                                                                                                                                                                                                                                                                                                                  | 0                                  |
| `sudsy init --yes [--run-tools] [--vscode] [--ci] [--agents]` | The same questions with their defaults, also without a terminal; each flag answers its question.                                                                                                                                                                                                                                                                                                                                                         | 0                                  |
| `sudsy init --agents`                                         | Merge the Claude Code hooks into `.claude/settings.json`, add the MCP server (`.mcp.json`) and an agent skill (`sudsy/SKILL.md` in `.claude/skills` and `.agents/skills`, which Codex, Cursor, Gemini CLI, OpenCode, Windsurf and others read, and in `.cline/skills` or `.kiro/skills` when used: `sudsy.yaml`, suppressions, writing rules). Nothing goes to `AGENTS.md` or `CLAUDE.md`. Never written without the flag; a second run changes nothing. | 0                                  |
| `sudsy lsp`                                                   | Language server on stdio.                                                                                                                                                                                                                                                                                                                                                                                                                                |                                    |

Paths default to the current directory. `.gitignore` is honored, also outside a git checkout.

Exit codes for `format`, `lint`, `fix` and `check`:

- `0`: success.
- `1`: lint errors or unformatted files.
- `2`: a file could not be processed, or the config is invalid. Other files are still processed.

Files of another dialect or a template language that Sudsy does not parse (Flow in JavaScript, zsh in `.sh`, Jinja templates in HTML and SQL, Python 2, a `.cfg` that is not INI) are left untouched and count as success. One line per kind says how many (`841 Flow files skipped (Flow is not supported)`); `--format json` lists them under `skipped`.

`lint`, `fix` and `check` take `--format human|json|sarif|github` and `--analysis fast|standard|deep`.

| Format            | Use                                                                                       |
| ----------------- | ----------------------------------------------------------------------------------------- |
| `human` (default) | Terminal. `path:line:col: severity[rule]: message`.                                       |
| `json`            | Scripts. Object with `version`, `summary`, `diagnostics`. Has byte offsets and fix edits. |
| `sarif`           | GitHub code scanning. SARIF 2.1.0, without fixes.                                         |
| `github`          | Annotations in GitHub Actions.                                                            |

`format` and `fix` write atomically, keep file permissions and keep a UTF-8 BOM.

## Reference

JSON Schema for editors: `schemas/sudsy.schema.json`, also shipped with the VS Code extension. Full design notes: [ai/config/sudsy-yaml.md](ai/config/sudsy-yaml.md).
