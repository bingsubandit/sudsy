# Value flow (uninitialized reads, null dereferences, unchecked allocations)

A structured abstract interpreter in `core-flow` (`crates/core-flow/src/values*`) over the syntax tree's role tags, read by three rules of `core-rules` (`value_rules.rs`): `uninitialized-read`, `null-dereference`, `unchecked-allocation`. Off by default; the `cpp/cppcheck` preset turns on only `unchecked-allocation` (precision 20 of 20); `uninitialized-read` and `null-dereference` stay off below the precision bar (catalog: `planned`). A language lists them by having a `rule value-flow` row in its grammar (cpp today).

## Engine

- Per function: the facts of each tracked local (a name declared in the body, plain value, pointer or struct, not a class with a constructor): init bits (`UNINIT`, `INIT`) and null bits (`NULL`, `NONNULL`, `ALLOC`). A join is an or of the bits; null bits 0 mean "nothing known" and absorb in a join.
- Statements follow the tree: sequences, `if`, loops (run to a fixed point in quiet mode, then one loud pass), `switch`, `break`/`continue` frames, `goto` ends a path and labels forget the facts, `noreturn` calls end a path. A macro used as a statement with a block body is a loop that runs zero or more times; a macro statement without a body may write any local.
- Expressions: reads report `UNINIT` locals once per name; `&x`, a plain name passed to a call, a struct passed by member, `>>` targets, asm operands, lambdas and the arguments of a macro-like call (`__x`, `ALL_CAPS`) count as writes; a null test (`p`, `!p`, `p == NULL`, `&&`/`||` chains, `(p = f())`) splits the state.
- Work cap `BUDGET` visited nodes per function; a function over it has no findings.
- Language words come from the `rule value-flow` row: `allocators`, `null_names`, `noreturn`, `skip_words`, `known_types`, `tag_words`, `unevaluated`.
- Tags added for it: `#declarator` (cpp, js), `#identifier` (cpp); the cpp `for` header slot is `condition`.

## Measured against cppcheck (6,594-file corpus, `scripts/parity.sh coverage cppcheck`)

| Phase  | Content               | Covered of 625 |
| ------ | --------------------- | -------------- |
| step 1 | `shift-overflow`      | 12             |
| A+B    | the three rules above | 21 (3.4%)      |
| macros | macro expander        | 21 (3.4%)      |

- `unchecked-allocation` covers 9 of 67 `nullPointerOutOfMemory`; the rest are allocations cppcheck follows through wrappers or macros.
- `uninitvar` (117) and `nullPointer` (161): 0 covered. 137 of the `nullPointer` and most `uninitvar` findings are cppcheck's reading of unexpanded macros: the cursor of `list_for_each_entry(p, ...) { p->x }` is "uninitialized", `KCSAN_EXPECT_*(...)` expands to a null access in `kcsan_test.c`. A Sudsy that treats macros as opaque (no false findings) cannot report them; matching them means reporting every macro iterator body, a precision loss the rules refuse.
- Macro reach (`.cargo/tmp/macros.py` idea: corpus-defined function-like macro in the finding's statement): of the 275 `uninitvar`, `nullPointer` and `uninitStructMember` findings 137 are in `kcsan_test.c` (macros defined in that file) and about 20 more `uninitvar` involve some corpus macro; the other ~95 `uninitvar` are not macro-shaped, so a macro expander reaches at most about 160 findings (25 points of 625), and only if the expanded null access is also found by the walker.
- Macro expander (`values/macros.rs`, concept `macro-expansion`): a call of a same-file function-like `#define`, or a name of an object-like one, is expanded textually (argument substitution, `#param` stringizing, three object-like passes, depth cap 4, 2000 expansions per function), parsed by the language's own parser (`RuleHooks::parse_fragment`) and walked in the caller's state; a finding inside it is reported at the macro-use line. `#ifdef` groups (`alternatives`, `else_words` in the row): each branch runs from the entry state, after a group with an `else` the state is the else branch's (the default configuration), else the join. `do {} while (0)` runs once. An unknown macro statement reads its arguments like a call's, then its named locals become unknown. Skipped, named gaps: `##` pasting, variadic macros, macros defined in other files or headers, an expansion the parser rejects, `#undef` and definition order, object-like macros outside an expansion.
- Macro result: the walker now reports 141 `null-dereference` findings (137 on `nullPointer` lines, almost all of `kcsan_test.c`) and 57 `unchecked-allocation` (47 on cppcheck lines). Judged precision of the first 50: `null-dereference` 0 (in `kcsan_test.c` `KCSAN_TEST_REQUIRES` ends the test through `kunit_skip`, defined outside the file, so the code after it never runs with the null pointer), `uninitialized-read` 0 of 7, so they stay off; coverage stays 21 of 625 (3.4%) because only rules at 90% enter the preset. Reaching the 137 lines needs the definition of `kunit_skip` (an `#include`d header), a cross-file step that is not planned.
- Corpus run after the loop, annotation and statement-expression fixes (the 6,628 files of the corpus, both rules on): 3 findings left, `kcsan_test.c` 2 (the cross-file `kunit_skip`) and `kunit-test.c` 1 (a null dereference the test makes on purpose). Fixed from earlier runs: a macro loop (`for_each_sg(...) { ... ps = s; }`) runs to a fixed point like a loop; the last name of a declarator is the variable (`unsigned long v, __user *p`); the group of a prototype in a body (`extern int h(int i, void *p)`) reads nothing; a branch with `#error` (`halts` in the row) has no way out; a `#define p` inside the function hides the local `p`; a `({ ... })` block runs as statements; `T *a = s.arr` reads no value.
- Precision (every finding, [precision](../../../tests/parity/cppcheck/precision.md)): `unchecked-allocation` 20 of 20 true; `null-dereference` 1 of 4; `uninitialized-read` 0 of 3 (the rule reports almost nothing after the macro rules above).

## Next phases

C: small flow checks on the same walker (`missingReturn` 26, `va_list` pairs 19, erase-then-use 13, realloc self-assign, free-then-use, leaks; about 65). D: pointer provenance for `subtractPointers` 51 and `comparePointers` 16. E: ranked residue of the measured `missed` list. Estimated bound of A-D: 55-60% of the counted set; the rest is macro-expansion lines.
