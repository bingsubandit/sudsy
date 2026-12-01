# Agent benchmark: deterministic numbers

What each stack prints and needs on fixed scenarios, with no agent in the loop ([design](../design/agent-integration.md#step-1-the-agent-benchmark)). Latest values only; `scripts/agent-bench.sh --static --write` regenerates this file, and a second run on the same versions prints the same numbers.

- Sudsy: sudsy 0.0.4, `crates/` tree d9dc2cc423 (release build).
- Native tools: hadolint-py 2.15.1.3, ruff 0.15.9, shellcheck-py 0.11.0.1, shfmt-py 4.2.0, yamllint 1.38.0, eslint 9.39.5, prettier 3.10.1, typescript-eslint 8.74.0.
- Tokenizer: `o200k_base` of tiktoken==0.14.0, a stand-in (Claude's own is not public); only ratios and trends are meant.
- Machine: aarch64 Linux, Python 3.13.18; the counts do not depend on it.

- _report_: tokens of the output of the stack's check commands on the start tree (native: concise modes where the tool has one) and the findings in it (lint findings plus unformatted files).
- _commands_: the check commands, the fix commands the stack documents, and the check again (the fix commands: native ruff `--fix` and `format`, ESLint `--fix` and Prettier, `shfmt -w`; Sudsy `fix`).
- _fixed_: findings gone after the safe fix commands / after the unsafe ones too (native: ruff `--unsafe-fixes`; ESLint has no unsafe fixes); _left_: findings an edit has to remove.
- _feedback_: tokens the post-edit hook shows after an edit that adds one finding to a file with old findings (native: every finding of the file; Sudsy: only the new one).
- Ratios are Sudsy / native; below 1.00 means Sudsy prints less.

| Scenario            | Class          | report tokens (native / Sudsy) | findings  | commands | fixed safe / unsafe    | left    | feedback tokens |
| ------------------- | -------------- | ------------------------------ | --------- | -------- | ---------------------- | ------- | --------------- |
| multi-config-change | multi-language | 9 / 9 (1.00)                   | 0 / 0     | 6 / 1    | 0 / 0 vs 0 / 0         | 0 / 0   | 48 / 37 (0.77)  |
| multi-lint-debt     | multi-language | 264 / 145 (0.55)               | 9 / 7     | 15 / 3   | 2 / 2 vs 4 / 4         | 7 / 3   | 48 / 37 (0.77)  |
| py-control          | control        | 84 / 68 (0.81)                 | 2 / 2     | 6 / 3    | 1 / 2 vs 1 / 1         | 0 / 1   | 103 / 38 (0.37) |
| py-format-damage    | format-damage  | 102 / 58 (0.57)                | 9 / 9     | 6 / 3    | 9 / 9 vs 9 / 9         | 0 / 0   | 50 / 39 (0.78)  |
| py-lint-debt        | lint-debt      | 173 / 173 (1.00)               | 6 / 6     | 6 / 3    | 2 / 6 vs 2 / 2         | 0 / 4   | 74 / 39 (0.53)  |
| py-long-report      | long-report    | 5208 / 195 (0.04)              | 204 / 204 | 6 / 3    | 60 / 204 vs 60 / 60    | 0 / 144 | 929 / 41 (0.04) |
| py-new-only         | new-only       | 132 / 122 (0.92)               | 4 / 4     | 6 / 3    | 2 / 4 vs 2 / 2         | 0 / 2   | 152 / 39 (0.26) |
| py-policy           | policy         | 9 / 9 (1.00)                   | 0 / 0     | 2 / 1    | 0 / 0 vs 0 / 0         | 0 / 0   | 49 / 38 (0.78)  |
| ts-control          | control        | 101 / 64 (0.63)                | 2 / 2     | 6 / 3    | 1 / 1 vs 1 / 1         | 1 / 1   | 141 / 43 (0.30) |
| ts-format-damage    | format-damage  | 97 / 54 (0.56)                 | 9 / 9     | 6 / 3    | 9 / 9 vs 9 / 9         | 0 / 0   | 92 / 44 (0.48)  |
| ts-lint-debt        | lint-debt      | 174 / 149 (0.86)               | 5 / 5     | 6 / 3    | 3 / 3 vs 2 / 3         | 2 / 2   | 116 / 44 (0.38) |
| ts-long-report      | long-report    | 3837 / 97 (0.03)               | 144 / 144 | 6 / 3    | 144 / 144 vs 144 / 144 | 0 / 0   | 718 / 46 (0.06) |
| ts-new-only         | new-only       | 137 / 125 (0.91)               | 4 / 4     | 6 / 3    | 2 / 2 vs 1 / 2         | 2 / 2   | 177 / 44 (0.25) |
| ts-policy           | policy         | 13 / 9 (0.69)                  | 0 / 0     | 2 / 1    | 0 / 0 vs 0 / 0         | 0 / 0   | 91 / 43 (0.47)  |

Per class (sum over the class's scenarios, Sudsy / native):

| Class          | scenarios | report tokens | commands | feedback tokens |
| -------------- | --------- | ------------- | -------- | --------------- |
| multi-language | 2         | 0.56          | 0.19     | 0.77            |
| control        | 2         | 0.71          | 0.50     | 0.33            |
| format-damage  | 2         | 0.56          | 0.50     | 0.58            |
| lint-debt      | 2         | 0.93          | 0.50     | 0.44            |
| long-report    | 2         | 0.03          | 0.50     | 0.05            |
| new-only       | 2         | 0.92          | 0.50     | 0.25            |
| policy         | 2         | 0.82          | 0.50     | 0.58            |

Reading the numbers (all printed by the script's own rows, none tuned):

- Short reports: Sudsy prints one line per finding with a fix marker, the unformatted files in one line, a short summary and nothing else on a clean tree; it is at or below the native concise modes except where a native tool prints fewer findings.
- Long reports and feedback: Sudsy collapses a long report by rule and shows the hook only the new finding; the native tools list every finding of the file (long-report: 20-40x fewer tokens).
- Fixes: Sudsy fixes `prefer-const`, `no-var`, `no-extra-boolean-cast` and unused imports; its other lint rules have few fixes, so `fixed` can be lower than the native tools' on lint debt (`left` is what the agent edits by hand); formatting damage is fixed completely on both sides.
- Commands: native counts one fix command per tool (ruff `--fix`, ruff format, ESLint, Prettier, shfmt); Sudsy has one `fix` and one `format`-in-`fix` command.
