# Design: Gradle evidence

Measurements before any Gradle product code (method: [../development/no-reference-tool.md](../development/no-reference-tool.md), [../architecture/adding-a-language.md](../architecture/adding-a-language.md)). Scope: `*.gradle` (Groovy DSL: build, settings, init, script plugins); `*.gradle.kts` is Kotlin and covered. Scripts: `scripts/evidence_gradle*.py|sh`. Looked up 2026-11-26. Machine: AWS Neoverse-V2 aarch64, 8 cores, rustc 1.99.0. Tools under the slot (`gradle-eval`, `scripts/evidence_gradle_tools.sh`): Temurin JDK 21.0.13, npm-groovy-lint 19.0.1, Gradle 9.9.2, Spotless plugin 8.12.0 (greclipse).

## Corpus
43 projects pinned by commit in `tests/conformance/fetch-gradle-corpus.sh`, listed before any result (known JVM, Android, plugin, Spring, Apache, Netflix, Elastic projects); a project joined if its tree has at least 4 `.gradle` files (of 86 looked up, 43 qualified). 6,481 `.gradle` files (54 MB); `scripts/evidence_gradle.py` caps a project at 60 files (first by path): 1,538 files (3.48 MB). Split by project, seed 20261204: 22 deciding, 21 held out (lists printed by `scripts/evidence.py gradle table`). Groovy's own parser (inside npm-groovy-lint) rejects 2 files (a `$.platforms` GString, a file starting `dependencies {`): the valid set is 1,536.

## Tools (usage evidence)
| Tool | Evidence | Verdict |
|---|---|---|
| Spotless `groovyGradle` + greclipse (Eclipse Groovy formatter) | `com.diffplug.spotless` in 18,048 `build.gradle` (GitHub code search), `groovyGradle` in 1,852, `greclipse` in 1,704; plugin 5.7k stars, pushed 2026-11-25; Apache-2.0; needs JVM and Gradle | primary for format (the languages.yaml estimate named npm-groovy-lint) |
| npm-groovy-lint 19.0.1 (MIT, wraps CodeNarc) | npm 179,900 a month, VS Code extension 491,782 installs; but `.groovylintrc.json` in 241 repositories, 47 workflow and 15 pre-commit hits; 246 stars, pushed 2026-11-25 | second format reference; lint only for generic Groovy |
| CodeNarc (Apache-2.0) | `codenarc` in 878 `build.gradle`; the Gradle plugin lints Groovy source sets, not build scripts | rule engine of npm-groovy-lint |
| Nebula gradle-lint plugin | 316 `build.gradle`, 793 stars; runs inside a build (needs the evaluated project) | partial source, not runnable offline |
| Android lint (Gradle detectors) | runs in every Android build; needs the SDK and a build | partial source (GradleDeprecated, GradleDependency) |
| IntelliJ formatter, prettier-plugin-groovy (npm 21k a month) | editor only; plugin not a reference | none |

## Format
No formatter is shared: on the 1,538 files npm-groovy-lint `--format` (its `format` preset, 4 spaces) changes 1,299 files (84%, 67,155 diff lines; it forces single quotes in 100% of plain strings), greclipse with `indentWithSpaces(4)` changes 1,007 (65%, 71,927 lines; its default indents with tabs), and the two outputs are equal on 322 files (21%). 28 files raised an error in greclipse (Groovy parses all but 2). Setting aside leading blanks, trailing blanks and CRLF, greclipse output equals the source on 1,103 files (71.7%; with blank lines 73.4%): it is mostly an indent normaliser; npm-groovy-lint 417 (527). Neither is held to the corpus style, so the format leg follows the decision table with greclipse as the comparison.

Decision table (`python3 -I scripts/evidence.py gradle table`; one vote per project over the 22 deciding projects; agreement is the share of the 21 held-out projects' occurrences with the chosen form):
| Row | Votes | Rule | Chosen | Held-out agreement |
|---|---|---|---|---|
| indent character | 22 space | default | space | 76.3% (tabs in hibernate-orm and others) |
| indent of a block body | 16 four, 6 two | default + option | 4 spaces, option width | 40.9% (large 2-space projects) |
| quotes of a plain string | 13 single, 9 double | as written | as written | n/a |
| dependency declaration parens | 15 none, 4 parens | default + option; a rewrite, left as written | as written | n/a |
| blank before `{` | 22 one | default | one | 99.4% |
| blanks around `=` | 22 both | default | both | 99.5% |
| blank after `:` in a named argument | 16 after only | default | after only | 88.5% |
| blank after a comma | 21 one | default | one | 98.1% |
| blank after `if/for/while/switch` | 21 one | default | one | 97.9% |
| `else` placement | 14 after `}`, 1 own line | default | after `}` | 100% |
| blanks inside a one-line closure | 18 inside | default | inside | 96.0% |
| blank after `//` | 21 one | default | one | 96.6% |
| blank lines in a row | 22 one | default | one or two kept | 88.2% |
| blank line after `{` | 22 none | default | none | 100% |
| trailing blanks of a file | 22 none | default | none | 99.1% |
| final newline | 22 yes | default | yes | 90.5% |
| line endings | 22 LF | default | LF | 97.8% |
| trailing semicolon | 22 none | default | none | 99.8% |
| continuation indent after a trailing comma | 18 same as previous line | loose measure | as written | n/a |
| line width | 94% of lines at most 80, 1% over 100 | no width evidence | as written | n/a |

Pooled held-out agreement over the decided rows: 87.1% (mean of the rows' project means 92.5%). Indent width is the only row under 80% pooled and it carries the 4-space default with an option. Each row is a measured count on masked code; a row's regex is approximate (the `:` and continuation rows are loose). Not done: the 30-file harm sample (no formatter), meaning oracle (Groovy's parser via npm-groovy-lint gives an AST check: usable, not run), stability (no formatter).

Recommendation: format leg per the no-reference path with greclipse as the comparison tool (its 4-space output is the reference for indent, wrapping and one-line closures), default 4 spaces, option indent width, quotes and parens as written; npm-groovy-lint is not the primary.

## Lint
No tool reads Gradle semantics offline, so the leg follows no-reference-tool.md section 4. npm-groovy-lint default config (CodeNarc `recommended`, 80 s over the corpus): 353 findings of 27 rules in 131 files; the rest of its findings are taste or noise (JavaIoPackageAccess 210, an EJB-spec rule). 21 rules are built: 13 from the Gradle upgrade guides and the Android Gradle plugin API, 8 from CodeNarc. Android lint and Nebula gradle-lint stay named partial sources (they run inside a build). Rule links below are from the upgrade guides, the Android DSL reference and the JCenter sunset notice, not re-fetched in this step; each rule's `why` names its replacement.

Zero-config (on by default) are the rules for APIs removed at least three years ago or a sunset service, and the CodeNarc bug rules. Deprecated-with-replacement APIs and rules that depend on the version in use are off by default and on in `preset:gradle/modern` (Gradle 8.3 or later, Android Gradle plugin 7.0 or later).

| Entry | Rule | Default | Fixture (`tests/rules/gradle/<rule>/cases.gradle`) | Source |
|---|---|---|---|---|
| `compile` / `testCompile` configurations | no-removed-configuration | on | good: `implementation`, `projects.runtime` | Gradle 7.0 upgrade guide, removed configurations |
| `jcenter()` | no-jcenter | on | good: `mavenCentral()` | JCenter sunset notice, removed in Gradle 8 |
| archive `baseName` / `classifier` | no-removed-archive-property | on | good: `archiveBaseName` | Gradle 7.0 upgrade guide, archive task properties |
| `mainClassName` | no-main-class-name | on | good: `application { mainClass }`, `ext` | Gradle 8.0 upgrade guide |
| `uploadArchives` | no-upload-archives | on | good: other task blocks | Gradle 7.0 upgrade guide, `maven` plugin removed |
| `apply plugin:` | no-legacy-apply-plugin | preset | good: `plugins {}`, `apply from:` | Gradle plugins DSL guide |
| `compileSdkVersion` family | no-deprecated-sdk-version | preset | good: `compileSdk`, `ext` | Android DSL reference, `compileSdk` |
| `buildToolsVersion` | no-build-tools-version | preset | good: `compileSdk` | AGP 8.0 release notes |
| `lintOptions` | no-lint-options | preset | good: `lint {}` | AGP 7.0 release notes |
| `sourceCompatibility` outside `java {}` | no-convention-java-compatibility | preset | good: inside `java {}` | Gradle 8.2 upgrade guide, Java convention |
| `buildDir` | no-build-dir | preset | good: `layout.buildDirectory` | Gradle 8.3 upgrade guide |
| `tasks.create` | no-task-create | preset | good: `tasks.register` | Gradle task configuration avoidance |
| dynamic versions | no-dynamic-version | preset | good: fixed version | Gradle dependency management, dynamic versions |
| UnusedVariable, UnusedImport | unused-variable, unused-import | on | good: used names | CodeNarc |
| EmptyIfStatement, BitwiseOperatorInConditional, ConstantAssertExpression, DeadCode | no-empty-if, no-bitwise-in-condition, no-constant-assert, no-dead-code | on | good: real bodies, `&&`, `assert x` | CodeNarc |
| GStringExpressionWithinString, GStringAsMapKey | no-interpolation-in-single-quotes, no-gstring-map-key | preset | good: double quotes, plain key | CodeNarc |

Yield on the capped corpus (1,538 files, 1,300 findings): no-legacy-apply-plugin 678, no-deprecated-sdk-version 165, no-build-dir 123, no-lint-options 56, no-dynamic-version 42, no-build-tools-version 33, no-jcenter 23, unused-import 21, unused-variable 20, no-convention-java-compatibility 18, no-removed-configuration 13, no-task-create 11, no-interpolation-in-single-quotes 8, no-main-class-name 8, no-gstring-map-key 2, no-constant-assert 1, no-removed-archive-property 1, no-upload-archives 1; no-dead-code, no-empty-if and no-bitwise-in-condition 0 (kept on the CodeNarc source). CodeNarc findings of the 8 rules on the same line in Sudsy: 51 of 69 (UnusedVariable 19 of 23, UnusedImport 21 of 24, GStringExpressionWithinString 8 of 12, GStringAsMapKey 2 of 2, ConstantAssert 1 of 1, DeadCode 0 of 1, EmptyIf 0 of 1, Bitwise 0 of 2); the misses are files with a syntax error (not linted), `bare` member-name reads, and CodeNarc quirks (a unary-plus statement as dead code, an `if` with only a comment).

Ready bar: checklist 100% (21 of 21 entries have a rule and a fixture that reports the bad example and not the good one); precision 99% (388 of 392 sampled findings of the 16 rules on by default or on in the preset with a sample above 90%, judged by a reader that did not write the rules, `tests/parity/gradle/precision.md`); the two off-by-default CodeNarc string rules measured 0% (8 and 2 findings) and stay off by default.

Named gaps: a file with a syntax error is not linted (76 `syntax-error` in 15 files); reads through member names (`org.gradle.internal.os.X`) do not count as uses of an import; `var Type name` was fixed in the grammar fork, other Groovy forms of declarators may still misparse; a flat `runtime project(...)` outside `dependencies {}` is not reported; `tasks.create` is reported at statement level only.

## Parser
Decided and measured in [../formatting/gradle.md](../formatting/gradle.md#parser).

## Not verified
Whether the corpus is typical of Kotlin-era repositories that moved to `.kts` (only Groovy files count); greclipse with a project `.eclipse-groovy` properties file (default only); npm-groovy-lint `format` with a custom `.groovylintrc`; slashy-string tokens of the lexer on code with `/` after an identifier in a command expression (135 found, all brackets balanced, not read); first-error causes beyond the top ones; harm sample, stability, meaning oracle, checklist review and precision.
