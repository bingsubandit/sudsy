# Changelog

## [Unreleased]

### Languages

- A language is on by default only when it is Ready and has no open P0 or P1 bug (`enabled_by_default` in its `lang.yaml`); the others are skipped with one `note:` line that names them and the line to add, `languages: { php: on }` in `sudsy.yaml`. `languages:` also takes `off`, to turn off a language that is on. `sudsy init` lists the languages it found that are off by default and takes `--enable <language>`.
- 38 languages now (36 in 0.0.4): 32 ready, 6 with early support. New with early support: Helm chart templates (`templates/**/*.yaml`, `.yml`, `.tpl`; Go template actions are laid out, the text between them stays as written, so the format cannot change meaning) and Rust (a hand-written parser for every edition, `*.rs`; the formatter leaves files as written for now).
- C/C++ format matches clang-format on 80% of the files of the parity corpus; comment lists, directive lines in braced lists and `case` comments are laid out like clang-format.
- Gradle and Mako are on by default (format and lint). C and C++ are on by default for format only: their lint rules are off until you turn them on (`preset:cpp/cppcheck`). PHP (88% of PHP-CS-Fixer on format, 36% of PHPStan on lint) stays "in progress" and off.

### Format

- Output that was not stable or no longer parsed on real-world code is fixed: a second `format` changed JavaScript/TypeScript, Python, Kotlin, CSS, C#, Java, C and Protobuf files, and `format` produced code that did not parse for some JavaScript/TypeScript and Kotlin inputs, CSS numbers glued to words (`py0.5`) and preprocessor directives in front of a list separator.
- Inputs that were refused are read: shell here-strings and here-document operators, SQL identity options, YAML quoted scalars continued in column 0, XML files the old grammar rejected, JSONC config files, Python 3.15 `lazy import`, C# `#:` directives and an unclosed `///` doc comment, notebooks whose output holds many `[`.
- Files of another dialect or a template language (JavaScript Flow, zsh, Jinja in HTML and SQL, Python 2, a non-INI `.cfg`) are skipped with exit status 0 and one summary line per kind (`841 Flow files skipped (Flow is not supported)`); the JSON report lists them as `skipped`.
- A walk leaves out minified files (a `.min.` name, or very long lines) and says how many in one `note:` line; `skip_minified: false` turns it off. Files named on the command line are always handled.

### Lint

- The suppression comments of other tools work: `noqa`, `eslint-disable`, `stylelint-disable`, `rubocop:disable`, `markdownlint-disable` and the markers of yamllint, revive, Checkstyle, PHPStan, sqlfluff, tflint, htmlhint and html-validate silence the Sudsy rule that replaces the rule they name.
- Fewer false positives on the first real-world repositories tried: Dockerfile, Markdown, CSS (CSS Modules, Sass `@import`, embedded code), Python (match guards, joined annotations, `TYPE_CHECKING` names), C# (member initializers) and `.editorconfig` (`:hint` severity).
- Kubernetes: six more kube-linter checks in `yaml/kubernetes` (host namespaces, privileged containers, privilege escalation, `NET_RAW`, job TTL, `extensions/v1beta1`); the preset now reports 89.9% of kube-linter's findings.
- Less takes `@import` anywhere, as SCSS does.
- CSS rules now run on `<style>` blocks in Svelte, Vue and HTML files (and Angular templates), with the `css:` config section, pattern rules (`path` is the host file's) and suppression comments (`lang="scss"` and `lang="less"` use those languages' rules, other `lang` values are skipped). The CSS rules that are on by default now report in existing component files; `:global()`, `:deep()`, `:slotted()` and `v-bind()` are not reported.

### Performance

- Very large repositories fit in memory: `check` and `format --check` of the Linux kernel, DefinitelyTyped, TypeScript and Kubernetes repositories stay under 4 GB (the Linux tree was killed at that cap before). Parse trees live for one file's pass.

### GitHub Action

- `uses: bingsubandit/sudsy@v0` follows the latest release, and a pinned tag installs its own release. A .NET runtime is installed only with `dotnet: true`.

### Project

- `SECURITY.md`, `CODE_OF_CONDUCT.md` and issue forms. `THIRD-PARTY-NOTICES.md` lists every vendored grammar and crate and ships in the archives, the npm and PyPI packages and the VS Code extension.

### Init

- `sudsy init` sets up every language it finds: the languages question and `--languages` are gone, one line says what was found. Style and lint are asked only when another tool's config was found (keep your tools' settings or Sudsy's defaults; Sudsy's default rule set or the rule sets of your tools); with nothing found the config holds Sudsy's defaults, and `--preset` picks a preset. "Choose per language" is gone.
- The agent step is one question, `Set up AI agents?`, that lists what it writes: the Claude Code skill, the MCP server and the Claude Code hooks. `init` and `init --agents` no longer write a block to `AGENTS.md` or `CLAUDE.md`. The skill says that the hooks run Sudsy, and that without them `sudsy fix --unsafe` is the one command after changes.
- JavaScript configs (`eslint.config.js`, `.eslintrc.js`, `stylelint.config.js`, `prettier.config.js`, `.prettierrc.js`) are read by running the tool installed in `node_modules`, after asking (`--run-tools` answers yes, also without a terminal; `--yes` alone runs nothing).
- An option's description is dimmed after a ` · ` separator.

## [0.0.4] - 2026-11-27

### Packaging

- Every archive and package has all languages built in. The `sudsy-full-<version>-<platform>` archives and
  the downloadable language packs are gone, and so are `sudsy languages`, the exit status 3 for a missing
  language and the editor's install prompt and "Install Missing Languages" command. `languages:` entries in
  `sudsy.yaml` are still accepted and change nothing.
- The VS Code Marketplace and Open VSX publish steps try every platform package, count one already published as done and fail at the end naming each package that failed.
- Package and extension descriptions follow the README; the .NET runtime note is gone from the store descriptions and install notes (C# still reports a missing runtime when used).

## [0.0.3] - 2026-11-20

### Packaging

- The VS Code publisher is `sudsy` (extension id `sudsy.sudsy`) and the winget id is `Sudsy.Sudsy`.
  The package descriptions and READMEs are generated from the language support data and no longer
  claim languages that are still in progress; npm and PyPI packages carry keywords.

### Lint

- Ruby `unknown-cop-name` is renamed `unknown-rule-in-directive` (no alias): a shared rule that
  reads the grammar's `suppress directive` rows. The Python `not a == b`, `not not a` rules
  (`negate-equal-op`, `negate-not-equal-op`, `double-negation`) now offer an unsafe fix.
- PowerShell uses the shared rules, renamed (config keys and the `powershell/psscriptanalyzer` preset
  follow, no aliases): `no-invoke-expression` is `no-eval`, `no-write-host` is `no-print`,
  `empty-catch-block` is `no-empty-catch`. They report the whole command or clause, not its first
  token. Command names in `calls` lists match without regard to case in PowerShell.
- `no-control-regex`, `no-regex-spaces` and `no-misleading-character-class` also exist for Java
  (`Pattern.compile`, `Pattern.matches`), C# (`new Regex`, the static `Regex` methods) and PHP
  (`preg_*`); they are off by default.
- `no-unreachable` is renamed `unreachable-code` (JavaScript/TypeScript config keys and the
  `eslint-recommended` preset follow). It now runs in C#, Java, JavaScript/TypeScript, Kotlin, PHP,
  Python and Ruby, and is on by default (`warn`) in all of them; in C# it was off.
- `no-fallthrough` also runs in Java and PHP.
- JavaScript/TypeScript scope rules are the shared ones and are renamed (config keys and the
  `eslint-recommended` and `typescript-eslint-recommended` presets follow, no aliases):
  `no-undef` is `undefined-variable`, `no-redeclare` is `redeclared-variable`,
  `no-use-before-define` is `use-before-define`, `no-shadow` is `shadowed-variable`, and
  `no-unused-vars` is split into `unused-variable` and the new `unused-parameter`. ESLint's
  options become rule options: `unused-variable` has `caught_errors`, `ignore_pattern` and
  `ignore_rest_siblings`, `unused-parameter` has `args` and `ignore_pattern`, `use-before-define`
  has `functions`, `classes` and `variables`, `shadowed-variable` has `allow` and `kinds`.
- Python scope rules are the shared ones and are renamed (config keys and the `python/ruff` preset
  follow, no aliases): `undefined-name` is `undefined-variable`, `redefined-while-unused` is
  `redeclared-variable`, `undefined-local` (F823) is `use-before-define`, and
  `import-shadowed-by-loop-var` and `redefined-argument-from-local` are merged into
  `shadowed-variable` (so a plain `warn` now reports both; it was `off` for the second).
  Names inside quoted annotations are read as identifiers, not parsed.
- The regex rules are one shared family (`core_rules::regex_source`): JavaScript/TypeScript keeps
  `no-control-regex`, `no-regex-spaces`, `no-empty-character-class`,
  `no-misleading-character-class` and `no-useless-escape` (regex part), and Python has the new
  `no-control-regex`, `no-regex-spaces` and `no-misleading-character-class` (off by default) for
  the constant string given to `re.compile`, `re.match`, `re.search` and the other `re` functions.
  `no-regex-spaces` now also reads the pattern of a string argument with its escapes decoded.

- Rules that check the same thing share one id (config keys and the presets follow, no aliases):
  `no-self-assign` (Ruby `self-assignment`), `boolean-literal-comparison` (Python
  `true-false-comparison`; Java has it as before), `no-wildcard-imports` (Java `avoid-star-import`,
  Python `undefined-local-with-import-star`), `no-useless-expression` (JavaScript
  `no-unused-expressions`, Python `useless-expression`), `no-debugger` (Python `leftover-debugger`),
  `no-print` (Python `print` and `pprint`; a `print(file=...)` to a file and the alias `pp` are no longer told apart), `no-eval` (Python `exec-call`), `no-empty-catch` (Python `try-except-pass`, Ruby
  `suppressed-exception`), `no-broad-catch` (Python `bare-except` and `blind-except`, Ruby
  `rescue-exception`; options `bare` and `types`) and `no-throw-generic` (Python
  `raise-vanilla-class`; option `types`). An empty `catch` is `no-empty-catch`, no longer
  `no-empty-block`. Python `bare-except` and `blind-except` are one rule: `blind-except` is
  `no-broad-catch` with the option `types: [Exception, BaseException]`, and it no longer sees a
  tuple of types. `no-debugger` also reports the Python import of a debugger module.
  CSS `comment-no-empty` is `no-empty-comment` and `comment-whitespace-inside` is `comment-space`
  with the options `block: true` and `line: false` (the stylelint preset sets them).

### Changed

- GraphQL `selection-set-depth`: the option `max_depth` is now `max`, as in every `max` rule.

## [0.0.2] - 2026-11-17

### Fixed

- VS Code and the release archives: JavaScript/TypeScript, CSS, Python, SQL, Java, HTML, Vue,
  Svelte, Angular, Kotlin, PHP and Ruby were reported as not installed and were not formatted or
  linted, and installing them failed with "this build has no `js` language pack". Only
  tree-sitter languages are packs; the others are in the binary.
- Python: the formatter is stable on its own output (comments in lambdas, implicit string
  concatenations, after the head of an attribute chain, in `class C(  # c`).

### Install

- Packages for npm (`npm i -D @sudsylint/sudsy`), PyPI (`pip install sudsy`, `uvx sudsy`), Homebrew
  (`brew install bingsubandit/sudsy/sudsy`), Scoop, winget and `cargo binstall`, built from the
  release archives.
- VS Code: the install prompt for a missing language shows on every open of such a file, with
  "Don't ask again"; the command "Sudsy: Install Missing Languages" installs the languages of the
  open files. `sudsy.importStrategy`: `fromEnvironment` (default) uses `sudsy.serverPath`, then a
  `sudsy` on PATH, then the bundled binary; `useBundled` always uses the bundled one.

### Lint

- On every language with statement roles (C#, Java, JavaScript/TypeScript, Kotlin, PHP, Python,
  Ruby, SQL): `no-self-compare`, `no-constant-condition`, `no-constant-comparison`,
  `no-assignment-in-condition`, `no-empty-block` and `no-duplicate-case`.
- Java, Kotlin and PHP: unused imports, unused local variables, undefined variables (PHP) and
  parameter assignment.
- JavaScript: `no-fallthrough`, `no-unexpected-multiline`, `no-control-regex` and
  `no-misleading-character-class`.
- Vue and Svelte: rules checked against eslint-plugin-vue and eslint-plugin-svelte
  (`no-target-blank` and `no-dupe-on-directives` corrected, fewer false positives), new
  `v-on-event-hyphenation`, `no-v-text-v-html-on-component`, `no-use-v-else-with-v-for`,
  `no-dupe-v-else-if` and `no-unknown-style-directive-property`; on Vue `<script>` and
  `<script setup>`, `require-default-prop`, `require-prop-types` and `no-dupe-keys`, and Svelte
  `no-object-in-text-mustaches`.

### Faster

- SQL: a hand-written parser replaces sqruff (about 40x faster, a twentieth of the memory, no
  512 KB file limit; the binary is 4 MB smaller).
- Startup about 30 percent fewer instructions; HTML, Vue and Svelte formatting cheaper.

## [0.0.1] - 2026-11-17

First release: one formatter and linter, as a CLI and a VS Code extension, configured by
one `sudsy.yaml`. Every layout decision is an option; presets are plain config.

### C# (needs the .NET 10 runtime)

- Formatter with options for brace style, wrapping, blank lines, usings and more; presets
  `csharp/google`, `csharp/csharpier-compat`, `csharp/stylecop`, `csharp/dotnet-runtime` and
  `csharp/unity`. Without a preset the layout is Microsoft's.
- Lint rules on Roslyn binding, types and control flow (unreachable code, unused variables and
  assignments, usings, private members, null dereferences) plus the StyleCop-style layout,
  naming and documentation rules. `analysis: fast|standard|deep` sets how much runs.
- Unity: `csharp/unity` counts `Awake`, `Update`, `OnTriggerEnter` and the other message methods
  as used; `.asmdef`, `.asmref`, `.inputactions` (JSON), `.uss` (CSS) and `.uxml` (XML) are
  formatted. Unity's serialized YAML (`.unity`, `.prefab`, `.asset`, `.meta`) is left alone.

### Data and config files

- JSON and JSONC, YAML, TOML, XML (`.csproj`, `.props`, `.resx`, `.xaml`, ...), INI, `.editorconfig`,
  `.gitignore`: formatting and lint rules; presets `json/prettier-compat`, `json/biome`,
  `yaml/prettier-compat`, `yaml/yamllint`, `toml/taplo-compat`, `xml/csharpier-compat`.
- GitHub Actions workflows and Dockerfiles, Protobuf, HCL, Makefile.

### Web, scripts and docs

- CSS, SCSS and Less, JavaScript and TypeScript (JSX/TSX), HTML with embedded script and style,
  GraphQL, Markdown (embedded code blocks are formatted by their languages).
- Python (ruff's layout and rule families), SQL (sqlfluff's layout and rules; dialects ansi,
  postgres, mysql, tsql), Vue and Svelte single-file components, Angular templates.
- Shell and PowerShell lint.

### Early (formatter or rules incomplete; keep format on save off for these)

- Java: google-java-format layout (84% of a large corpus identical) and Checkstyle-style rules.
- Kotlin: ktlint's whitespace layout without wrapping, and the first ktlint rules.
- C and C++, PHP, Ruby: parsed and linted; files are kept as written by the formatter.

### Tools

- CLI: `format`, `lint`, `fix`, `check`, `rules`, `config print`, `init` (including migration from
  yamllint, Prettier, Biome, ESLint, StyleCop and CSharpier configs); human, JSON, SARIF and GitHub
  Actions output.
- VS Code extension (language server): diagnostics, quick fixes, fix all, format on save, a
  long-lived C# worker with an incrementally updated workspace. The `.vsix` contains the server
  and the worker.
- Rules beyond the built-in ones: ast-grep-style pattern rules (`plugins: patterns:`) and Wasm
  plugins (API v0, **unstable**).
- Packages for linux, macOS and Windows (x64 and arm64).

### Known limits

- The C# workspace is the `.cs` files under the opened roots, not an MSBuild project: package types
  do not resolve, so `remove-unused-usings` stays silent for files with errors.
- `unused-private-member` does not see calls by name (`Invoke("Name")`, `StartCoroutine("Name")`).
- Range formatting is not available.
- The Wasm plugin API changes without notice until v1.
