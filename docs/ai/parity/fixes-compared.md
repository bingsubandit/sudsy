# Fixes compared with the reference linters

How much of what a reference linter reports does Sudsy fix, and how much does the linter fix itself, on the same findings. Internal: not advertised in the human pages. Run: `COVERAGE_FIXES=write scripts/parity.sh coverage <tool>` per tool, then `cargo xtask codegen` renders the table below ([how it is measured](../development/parity.md#fix-share)).

Method. The table counts findings that both report: the tool's finding and a report of the mapped Sudsy rule on the same line, on the [parity corpora](../development/parity.md). Rules are not filtered by kind: a formatting rule counts like any other, so rules the formatter owns are in (ktlint `argument-list-wrapping` and `function-signature`, stylelint `*-empty-line-before`). `sudsy fix` formats afterwards, so a finding the formatter removes counts as fixed for Sudsy, as the tool's own fix counts for the tool. A file that a fix leaves unreadable is only detected for ktlint, the ESLint family, ruff, RuboCop and tools with an `unreadable` rule.

A finding counts as fixed when a fix run on a copy leaves fewer findings of that rule in that file (at most as many as the file had). Sudsy: `sudsy fix`, `sudsy fix --unsafe`. Tool: its own fix command, one run (`--fix`; ruff also `--unsafe-fixes`, RuboCop `-A`). "Safe" is what applies by default, "with unsafe" adds what applies only on request. Suggestions are never in the fixed columns; the last two columns give the share whose rule offers only a suggestion. A tool with no fixer shows zero; "not run" means its fixer was not run. Which upstream rules can fix is in `docs/ai/parity/fixability/` (read from the pinned tool). Not in the table: sqlfluff (its fix run takes over 25 minutes), StyleCop, Roslynator, PHPStan, clippy. ShellCheck, ktlint, PSScriptAnalyzer, ansible-lint and tflint have measured fixes but no fixability metadata.

The share is of findings, not of rules: a few rules decide a row and the total.

<!-- generated:fix-share -->

| Language       | Reference tool       | Findings both report | Sudsy fixes (safe) | Sudsy fixes (with unsafe) | Tool fixes (safe) | Tool fixes (with unsafe) | Sudsy suggests | Tool suggests |
| -------------- | -------------------- | -------------------- | ------------------ | ------------------------- | ----------------- | ------------------------ | -------------- | ------------- |
| github-actions | actionlint           | 627                  | 1.3%               | 2.6%                      | 0.0%              | 0.0%                     | 0.0%           | 0.0%          |
| angular        | angular-eslint       | 487                  | 0.0%               | 1.6%                      | 1.0%              | 1.0%                     | 0.0%           | 0.6%          |
| yaml           | ansible-lint         | 11681                | 5.6%               | 58.1%                     | 61.3%             | 61.3%                    | 1.0%           | 0.0%          |
| batch          | blinter              | 15595                | 3.0%               | 5.5%                      | 0.0%              | 0.0%                     | 0.0%           | 0.0%          |
| protobuf       | buf                  | 2119                 | 0.0%               | 0.0%                      | 0.0%              | 0.0%                     | 0.0%           | 0.0%          |
| makefile       | checkmake            | 349                  | 0.0%               | 0.0%                      | 0.0%              | 0.0%                     | 0.0%           | 0.0%          |
| java           | checkstyle           | 53092                | 16.1%              | 16.2%                     | 0.0%              | 0.0%                     | 0.3%           | 0.0%          |
| cmake          | cmake-lint           | 124892               | 13.0%              | 13.0%                     | 0.0%              | 0.0%                     | 0.0%           | 0.0%          |
| cpp            | cppcheck             | 21                   | 0.0%               | 0.0%                      | 0.0%              | 0.0%                     | 0.0%           | 0.0%          |
| js             | eslint               | 4409                 | 0.1%               | 0.2%                      | 0.0%              | 0.0%                     | 0.6%           | 7.0%          |
| json           | eslint-plugin-jsonc  | 14                   | 0.0%               | 0.0%                      | 0.0%              | 0.0%                     | 0.0%           | 100.0%        |
| svelte         | eslint-plugin-svelte | 67                   | 0.0%               | 1.5%                      | 6.0%              | 6.0%                     | 58.2%          | 0.0%          |
| vue            | eslint-plugin-vue    | 1392                 | 1.0%               | 1.1%                      | 10.2%             | 10.2%                    | 0.0%           | 0.0%          |
| graphql        | graphql-eslint       | 192                  | 0.0%               | 0.5%                      | 0.0%              | 0.0%                     | 0.0%           | 100.0%        |
| dockerfile     | hadolint             | 685                  | 0.6%               | 33.9%                     | 0.0%              | 0.0%                     | 0.0%           | 0.0%          |
| html           | html-eslint          | 281                  | 7.8%               | 15.7%                     | 11.0%             | 11.0%                    | 0.4%           | 12.8%         |
| html           | html-validate        | 2246                 | 11.4%              | 11.9%                     | 19.9%             | 19.9%                    | 0.2%           | 0.0%          |
| html           | htmlhint             | 1244                 | 2.3%               | 2.3%                      | 0.0%              | 0.0%                     | 0.4%           | 0.0%          |
| kotlin         | ktlint               | 109699               | 50.0%              | 50.0%                     | 67.3%             | 67.3%                    | 0.0%           | 0.0%          |
| yaml           | kube-linter          | 3345                 | 0.0%               | 0.0%                      | 0.0%              | 0.0%                     | 0.0%           | 0.0%          |
| yaml           | kubeconform          | 2712                 | 0.0%               | 0.0%                      | 0.0%              | 0.0%                     | 0.0%           | 0.0%          |
| markdown       | markdownlint         | 1965                 | 2.8%               | 17.6%                     | 15.5%             | 15.5%                    | 0.0%           | 0.0%          |
| powershell     | psscriptanalyzer     | 942                  | 0.0%               | 0.0%                      | 8.6%              | 8.6%                     | 0.8%           | 0.0%          |
| go             | revive               | 46327                | 0.0%               | 0.0%                      | 0.0%              | 0.0%                     | 0.3%           | 0.0%          |
| ruby           | rubocop              | 7714                 | 24.1%              | 73.5%                     | 60.9%             | 79.3%                    | 0.0%           | 0.0%          |
| python         | ruff                 | 4025                 | 0.8%               | 48.9%                     | 17.5%             | 78.1%                    | 0.0%           | 0.0%          |
| shell          | shellcheck           | 201                  | 1.5%               | 37.3%                     | 34.8%             | 34.8%                    | 0.0%           | 0.0%          |
| css            | stylelint            | 12023                | 36.5%              | 49.8%                     | 20.0%             | 20.0%                    | 0.0%           | 0.0%          |
| less           | stylelint-less       | 8650                 | 44.7%              | 71.6%                     | 75.8%             | 75.8%                    | 0.0%           | 0.0%          |
| scss           | stylelint-scss       | 1818                 | 47.5%              | 54.7%                     | 62.3%             | 62.3%                    | 0.0%           | 0.0%          |
| hcl            | tflint               | 133                  | 0.0%               | 0.0%                      | 51.9%             | 51.9%                    | 0.0%           | 0.0%          |
| js             | typescript-eslint    | 3050                 | 0.6%               | 1.1%                      | 1.2%              | 1.2%                     | 0.0%           | 9.9%          |
| yaml           | yamllint             | 2241                 | 30.5%              | 48.1%                     | 0.0%              | 0.0%                     | 0.0%           | 0.0%          |

Over the 17 tools whose fixer fixed at least one finding (angular-eslint, ansible-lint, eslint-plugin-svelte, eslint-plugin-vue, html-eslint, html-validate, ktlint, markdownlint, psscriptanalyzer, rubocop, ruff, shellcheck, stylelint, stylelint-less, stylelint-scss, tflint, typescript-eslint): 166374 findings both report; Sudsy fixes 66823 (83185 with unsafe fixes), the tools fix 97686 (101550 with unsafe fixes). A few rules decide this total, by findings the tool fixed: ktlint: argument-list-wrapping (22825), ktlint: function-signature (22580), ktlint: multiline-expression-wrapping (8850), ansible-lint: fqcn[action-core] (3282), ktlint: class-signature (3186), ktlint: function-expression-body (2350).
<!-- /generated -->
