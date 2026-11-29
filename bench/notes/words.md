# words: where honk-x64's instructions go

State after the be/ra loop registers, the block-parameter store tie and
the port's `i64` mask: 288.7 instructions per word inside the executable
(bench/icount.c, N = 50000, `setarch -R`), from 340.5 at 0460c4e12
(loop registers 310.1, store tie 301.6, port mask 288.7). Counts are
executions per word from `HONKC_X64_ANNOT` and bench/x64annot.py on
`s0_main`. Each claim below can be falsified by a cheaper sequence that
keeps Honk's observable behaviour (same output, same traps at the same
points). Goose's C (`goose -O2 --standalone`) and clang-20 -O2 were read
for each item.

A word is 9.48 bytes of text on average (its letters and the space).

## Per word, by source line

| instr/word | where |
|---:|---|
| 65.9 | `each_split` (line 41): the byte loop, 6 per byte, and per word the part's slice check |
| 43.0 + 9.9 | `hash(key)` (std `hash`, `hash_le64`) |
| 38.1 | register allocator: moves, reloads, spill stores |
| 21.0 | `words.push(it)` |
| 19.8 | `slots[idx].key == key` |
| 19.0 | `text.append(dict[k])` |
| 8.9 + 11.7 | xorshift steps and `xs_mod` (text building) |
| 8.4 | the probe's `slots[idx].count == 0` |
| about 43 | the rest: counting, `distinct++`, the final walk, setup |

## The byte loop (56.9 of each_split's 65.9)

honk: `movzbl (base,i),r; cmp $0x20,r; jne; add $1,i; cmp len,i; jl`, 6 per
byte. clang-20 on Goose's C: `cmpb $0x20,(base,i); jne; inc; cmp; je`, 5.

- Required: the byte's load and test, the counter's step and its test.
- honkc gap: the load is not folded into the compare (`cmp $c, mem`):
  -9.5/word. A selector fold (MOp.BrCmpMem) was written and works, but
  with it the loop-register pass no longer keeps the text base in a
  register (its one use moves to the branch), so it lost 2.3/word net;
  not landed (scratchpad x10/brcmpmem.patch).
- Gone (be/ra): the base reloaded every byte, the edge block with a move
  and a jump on the not-space edge, the output cursor stored every byte.

## Checks a proof should remove (each a honkc gap today)

- **each_split's `s[start..i]`** (3 compare/branch pairs, 6/word). With
  `invariant 0 <= start && start <= i && start <= s.len` on the `for`,
  all three remain: bce does not use the invariant here. Goose has none.
- **`hash_le64`/`hash_le32` slices** (2 to 3 pairs per call). With
  `requires 0 <= i && i + 8 <= s.len` and `invariant 0 <= i` in `hash`,
  two pairs remain and the inlined call gains five stores and five loads
  (contract machinery): 320.4/word, worse. Goose's C has no checks there.
- **The probe's `slots[idx]`**: gone with the port's `i64` mask
  (`(hash(key) as! i64) & mask`, mask = len - 1 after a `len > 0` guard),
  as in lru: -12.9/word (the `uge` test, `setae`, its two re-tests and
  the loop's extra jump).
- **`count + 1`** on a hit (`add; jo`, 0.92): an overflow check Goose's
  release build skips; needs a bound on the number of words.

## honkc gaps (no semantic reason)

- **`words.push(it)`** (21.0): honkc stores a zero header, copies the
  bytes, reloads the header, adds the length, checks it against 2^32 and
  stores it again; Goose stores the length once after one check. About 6
  of the 21.
- **Register allocator** (38.1): the hash's multiply copies (two-operand
  `imul`/`shr`), the counting loop's `distinct` and `w` cursor spilled
  around the hash, and the text-building loop's xorshift copies (as lru's).

## Required by the computation

- **Key compare** (19.8): length compare, then the size-class compare of
  the bytes (two 8-byte or two 4-byte loads each side), as clang inlines
  `memcmp` for short keys.
- **`text.append`** (19.0): the size-class copy of up to 20 bytes and the
  length update; Goose's `gs_memcpy` is the same shape.
- **hash rounds**: the multiplies, rotates and xorshifts of std's hash,
  the same algorithm as Goose's std.
