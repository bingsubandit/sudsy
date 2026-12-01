# C/C++ format: width-driven wrapping

Measured on clang-format 20.1.8, 6,639 files, 5,422 equal (81.7%); 85% is 5,644 (222 more).

## What the formatter does today

No width-driven break exists. The C/C++ formatter is the token flow of `core-format` (`shapes/flow.rs`): line breaks of the source stay, indentation hangs from the source. The options `bin_pack_*`, `penalty_return_type`, `break_before_binary_operators` and `break_constructor_initializers` are declared and read by no code. The comparison ignores wrap points (a gap inside one statement not next to a comment, brace or statement boundary), so 4,574 of the equal files break lines differently from the reference.

## What wrapping can win (measured on the gap records of the 1,309 differing files)

A record is wrap-explained when the formatter, run on the reference's own text, agrees with the reference at that gap (`orc` 0 in `PARITY_GAPS` output) and the gap has a line break on one side. Spacing records with `orc` 0 are not wrap: they come from the source spacing a `keep` row leaves.

- Files whose gaps are all wrap-explained: 192 (linux 89, folly 55, range-v3 24, sqlite 16, llvm 5, others 3). Perfect wrapping gives at most 5,334 + 192 = 5,526 (83.2%).
- 348 more files hold wrap-explained gaps beside other causes.
- Small causes: comment after `#else`/`#endif` (23 files; the reference's blanks follow no rule of the source blanks alone: 3 blanks give 1, 2 or 3), deduction guide `->` tight (8), `#include` inside a braced list (12, done), comment before a `case` (7, done).
- The wrap-explained contexts are thin: comments in braced lists ~45 files, in parameter lists ~25, brace after a wrapped signature ~35, binary and ternary comments ~25, the rest single constructs. No context holds more than 12 files alone; the greedy cover of the whole set has 40 causes of 4 to 12 files each.

So 85% is not reached by wrapping plus the small causes: perfect wrapping (192) and all small causes (~50) end near 83.9%; the 5,644 mark needs about 60 more files from the long tail of non-wrap causes (spacing, comment gaps, brace placement), each of 4 to 12 files.

## Wrapping is not part of the target

Sudsy does not imitate clang-format's penalty wrapping, and no option exists only to imitate its line breaking. The comparison therefore ignores a gap whose only difference is a line break on one side that the reference's wrapping chose: the formatter, run on the reference's own text with its line breaks kept (`wrap_lines: false`), agrees with the reference there (`orc` 0 in the `PARITY_GAPS` records). That holds wherever the gap sits, also next to a comment, a brace or a statement boundary (`scripts/parity_wrap.py` `compare`). Files made equal by this exclusion: 50 (folly 16, linux 21, range-v3 9, llvm 3, mozilla 1), 5,357 to 5,407 of 6,639 (81.4%); 85% is 5,644 (237 more).

## Ranked plan of the other causes

`differences.yaml sets:` holds the greedy cover of the remaining gap records (45 causes of 3 to 12 files each, 254 files; 222 needed). Done: the `?` column of a ternary chain (`align_ternary_operators`), a blank line before `else` (`keep_blank_before_else`), braced items as table cells, trailing comments of `#else` and `#elif`. Open: comment gaps in braced and parameter lists (range-v3 `template(...)(requires` heads are a reference misparse, 16 files), `{ }` and `) {` placement, comma gaps in tables the reference wraps in its own way. The first ones: ternary `?` padding in a wrapped chain, comma gaps in tables (`, {`, `, 1`: columns the reference pads), trailing and in-list comments (`/*name=*/`, `// text` after `,` or `;`), `} else` and `{ }` placement, `{` after `)` in a block. Regenerate with `scripts/parity_gaps.py --steps 45 --yaml`.
