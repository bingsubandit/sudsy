# C/C++ lint plan

Reference tool: Cppcheck (user decision 2026-12-01). clang-tidy was measured and dropped: its no-config default is `clang-diagnostic-*`, 5,613 of 6,594 corpus files fail on missing headers ([../development/parity.md](../development/parity.md)). Catalog: [../parity/cppcheck.yaml](../parity/cppcheck.yaml). Leg: `scripts/parity.sh coverage cppcheck`, preset `cpp/cppcheck`. C and C++ are on by default for format only (user decision 2026-12-27): `lint-defaults` of `lang.yaml` turns every default-on rule off, the preset turns them on; the Cppcheck leg is not in `support.yaml`.

## Evidence

Cppcheck 2.22.0 (the PyPI wheel `cppcheck` 1.5.3 carries the binary; `parity_tools.json` installs it into the slot, x86-64 and aarch64), default checks (no `--enable`: error and warning severities), `--inline-suppr`, no compile database, no include paths, on the 6,594 `.c .h .cpp .hpp .cc` files of the clang-format corpus (`tests/conformance/fetch-cpp-corpus.sh`).

| Project      | Findings           | Time (one process per project) |
| ------------ | ------------------ | ------------------------------ |
| fmt          | 17                 | 51 s                           |
| range-v3     | 7                  | 22 s                           |
| folly        | 286                | 139 s                          |
| llvm-project | 45                 | 272 s                          |
| Linux        | 882                | 744 s                          |
| SQLite       | 93                 | 1451 s                         |
| all          | 1,330 in 907 files | about 45 min of one core       |

Files analysed: 5,896 of 6,594 (89.4%). 698 files stop on `syntaxError` (439 findings), `unknownMacro` (284) or `internalAstError` (2): Cppcheck's parser gives up on a macro it cannot expand without the headers; they are `wontfix` in the catalog, which the target leaves out.

Findings by check id (error and warning together): `nullPointer` 158 (137 in `kernel/kcsan/kcsan_test.c`), `uninitvar` 115, `nullPointerOutOfMemory` 67, `subtractPointers` 51, `shiftTooManyBitsSigned` 34, `missingReturn` 18, `legacyUninitvar` 16, `comparePointers` 16, `va_list_usedBeforeStarted` 15, `ctuOneDefinitionRuleViolation` 15, `eraseDereference` 13, `ctunullpointer` 7, `autoVariables` 6, 29 more ids with 4 findings or fewer. The full list with the status of each id is the catalog.

## What the checks need

After the parse failures, 600 findings remain. Their checks are analyses: null dereference and uninitialized read on a path through a function (shared `core_flow` over the statement roles of the grammar), unchecked allocation results, shifts of literals, missing `return`, `va_list` pairing. `subtractPointers`, `comparePointers`, the `ctu*` ids and lifetime checks need object provenance or whole-program summaries and are `deferred` with their counts.

Every analysis is a shared mechanism over grammar tags (`#function`, `#call`, `#assignment`, `#return`, ...), never code in `lang-cpp`; `lang-cpp` supplies kind sets and data tables (allocation functions, `va_*` names).
