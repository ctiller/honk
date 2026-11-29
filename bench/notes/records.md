# records: where honk-x64's instructions go

Both rows build an event log of N = 50000 variant records (bench/icount.c,
`setarch -R`), then scan it four times summing a per-variant checksum.
Counts are executions per event (one build step plus four scan steps)
from `HONKC_X64_ANNOT` and bench/x64annot.py on `s0_main`. Each claim can
be falsified by a cheaper sequence that keeps Honk's observable behaviour
(same output, same traps at the same points). Goose's C
(`goose -O2 --standalone`) and clang-20 -O2 on it were read for each item.

| | honk at 4f7aa6c01 | honk with cfwd | clang-20 | gcc |
|---|---:|---:|---:|---:|
| records_fixed | 289.3 | 242.3 | 163.9 | 187.2 |
| records_var | 246.6 | 246.6 | 182.0 | 153.2 |

**cfwd** (be/opt copy forwarding, landed with this file): `for e in log`
over fixed-size elements copied each 21-byte element to a stack slot (four
loads, four stores), then read the tag and fields back from the stack.
The slot's only stores are that copy and nothing writes the log between
the copy and the reads, so the reads now load from the element itself and
the copy goes. records_var's `Say & s` binds by reference and has no copy.

## The scan, per element (four elements per event)

records_fixed now, in order:

| instr | what |
|---:|---|
| 2 | `imul $21, i` and `lea`: the element's address |
| 3 | the tag: `movzbl`, `test`, `je` (Tick) |
| 2-6 | the tag compare chain (`cmp $1/$2/$3; jne`), by variant |
| 7-16 | the arm: field loads, each checked add with its `jo` |
| 4 | `total += ...`: `mov total,t; add x,t; jo`, then `mov t,total` at the latch |
| 3 | the counter: `add $1, i; cmp n, i; jl` |

clang-20 on Goose's C: about 10 per element plus the arm, with the four
passes unrolled, a cursor in place of `i * 21`, a jump table in place of
the compare chain, and no overflow checks.

- **Required by Honk's semantics**: the overflow checks of
  `m.id + m.dx + m.dy`, `s.id + s.text.len + s.text[0]`, `q.id + q.code`
  and `total += ...` (an `add; jo` pair each; Goose's release build wraps
  instead). Each goes only with a proof: the values come from the log, so
  it needs the ranges the build stored (id < 100000, |dx|, |dy| <= 100,
  len <= 15) as a loop invariant over the log, and for `total` a bound of
  4 * N * the largest checksum. That is bce using loop invariants (the
  contract machinery), not done here.
- **`s.text[0]`**: a bounds check (`xor; cmp; jae`, Say only): Honk's `[0]`
  of a possibly empty text; only a proof about the log's contents
  removes it.
- **honkc gap, the accumulator copies** (2 per element, 8 per event; in
  records_var also a spill and reloads of `total`): the overflow report
  reads `total`'s old value (`gs_ovf(a, ..., b, ...)`), so it stays live
  past the add and x64's two-operand add works on a copy. A be/opt pass
  that recomputes it in the overflow block as `r - b` (scratchpad patch
  ovfrec) removes them: records_fixed 242.3 -> 228.8, records_var 246.6
  -> 230.6, but it moves register allocation elsewhere (graph_csr's inner
  loop then reloads three invariants; interp +2.4%, words +2.2%), so it
  is not landed until the allocator side is understood.
- **honkc gap, the compare chain**: three compares for four variants
  where a jump table is one indirect jump; with this mix (Move 1/2, Say
  1/4, Quit 1/8, Tick 1/8) the chain averages 1.4 compare/branch pairs
  after the tag test. Untested whether a table is faster here.
- **honkc gap, the index**: `imul $21, i; lea` per element where clang
  steps a cursor by 21 (2 vs 1 instruction).
- **records_var only**: each element also tests the walk's start against
  the log's base (`cmp; je`, 2 per element, 8 per event): a block
  parameter every iteration passes back unchanged, a cycle of parameters
  simplify does not see through (scratchpad patch fix_simp: 230.6 ->
  224.6 on top of ovfrec; not gated).

## The build (one step per event)

- **xorshift and `xs_mod`**: the multiply-high reductions by 8, 100000,
  201, 256 and 26 and the 9 instructions of each xorshift step; clang's
  are the same sequences.
- **`word(r)`** (Say, 1 in 4 events): 4..15 letters, each an xorshift
  step, a `% 26` and a push with its capacity check.
- **register allocator**: most of the rest; the xorshift copies (a
  two-operand shift of a value still live) and moves at the arms' joins.
