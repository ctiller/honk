# sexp: where honk-x64's instructions go

Generate an s-expression text, parse it into a pool, walk it four times.
59204.5 instructions per operation (one of N = 1000 top-level
expressions) at 4f7aa6c01 inside the executable (bench/icount.c,
`setarch -R`); clang-20 on Goose's C 38224.1, gcc 35348.7. Per function
(executions per operation, HONKC_X64_ANNOT and bench/x64annot.py):

| honk | | clang-20 | |
|---:|---|---:|---|
| 20920 + 1755 + 246 | `parse_node` (s13, s10), `sym_text` (s12) | 12790 | `parse_node_g` |
| 17380 + 3224 + 1125 + 1881 | `walk_chain` (s17), `walk` (s14, s16), `nextof` (s18) | 15979 | `walk_chain_g` |
| 9810 + 871 | `gen` (s1), `format_uint` (s6) | 9342 | `gen_g` |

The source-line attribution inside these functions is unreliable (the
annotation's file/line points into stdlib code for inlined helpers), so
the accounting is per function. No change here targeted this row (cfwd
leaves it as it was; the unlanded ovfrec patch took it to 57922.8).

## Gaps found (honkc, not semantics)

- **The walk is four functions where clang has one**: `walk` for Sym
  and List (s14, s16) and `nextof` (s18) stay calls from `walk_chain`
  (`call s16_walk`, `call s14_walk` with argument moves and a reload of
  the pass index after each). clang inlines all of them into one
  recursive `walk_chain_g`. Not measured how much of the 23.6k the calls
  cost (call, prologue, argument and result moves, reloads).
- **`parse_node`**: 1.8x clang's. The symbol loop (line 100, `while pos
  < text.len && text[pos] != ' ' && text[pos] != '(' && text[pos] !=
  ')'`) runs about 28 instructions per byte: `text[pos]` is loaded three
  times, each behind its own bounds check (`cmp pos, len; jae`), though
  pos and text are the same and the first check passed (no cse of the
  repeated index and its check); the first two `&&` terms are
  materialized (`setl`/`setne` then `test; jne`) instead of branching on
  the compare; `pos++` is a checked add with two moves around it. clang
  loads the byte once and branches three times. The digit and
  space loops (lines 94, 130) have the same shape.
- **`gen`**: within 5% of clang's.

## Required by Honk's semantics

- The checked adds of the walk sums (`+` traps on overflow; Goose's
  release build wraps), the varint length decode of each symbol, the
  null tests of the relative links, one bounds check on `text[pos]` per
  byte unless bce carries `pos < text.len` from the loop test, and
  `pos++`'s overflow check unless a proof bounds pos by text.len (bce: the
  other agent's area).
