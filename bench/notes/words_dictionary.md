# words_dictionary: where honk-x64's instructions go

words.md's text, split and counted in std's `dictionary` instead of a
hand-written table. 334.8 instructions per word at 4f7aa6c01 inside the
executable (bench/icount.c, N = 50000, `setarch -R`); clang-20 on Goose's
C 254.7, gcc 250.4. Counts are executions per word from
`HONKC_X64_ANNOT` and bench/x64annot.py (all functions). This file is an
accounting with the gaps found; no change here targeted this row yet
(cfwd leaves it as it was).

## Per word, by path

| instr/word | where |
|---:|---|
| 65.9 | `each_split` (line 38): the byte loop and the part's slice check, as words.md |
| 62.0 + 18.5 RA | `counts.update(w[..], 0)` (line 47) without the hash: `dict_room`'s growth test, the probe loop (1.46 iterations), the tag and key compares, the in-place `+= 1` |
| 41.2 | `s7_hash`, called: std's `hash(u8[:])` for a 3..14-byte key |
| 57.6 | register allocator in `s0_main` (moves, reloads, spill stores) |
| 24.0 | `words.push(it)` (line 41) |
| 21.0 | `text.append(dict[k])` (line 33) |
| about 63 | text building, xorshift steps, `each` and the final sums, setup |

## Gaps (each falsifiable by a cheaper sequence with the same output and traps)

- **`hash` is not inlined** (honkc gap): the call, its argument moves and
  the callee's frame and length tests, about 8 per word; clang inlines
  `hash_g` into the update. honkc's inliner keeps it a call (it has
  `hash_lanes`'s early return and two loops).
- **`hash_le64`/`hash_le32` slice checks** (3 compare/branch pairs per
  slice, 6 to 9 per word): the same checks as words.md; removing them
  needs `requires` on the helpers and bce using it (the contract
  machinery: the other agent's area).
- **The probe loop** keeps `slots.len` (`cmp 0x28(%rsp)`) and the key's
  tag (`cmp 0x20(%rsp)`) in stack slots and its back edge is a separate
  `jmp` (3 per iteration, 1.46 iterations): register allocator and layout.
  The bounds check `i < slots.len` (`jae`) stays until `dict_slot` can
  prove `i <= mask < len` (`mask = len - 1` with `len > 0`, a proof the
  stdlib could carry once bce takes `requires`).
- **`words.push`** writes the header twice, as words.md.

## Required by Honk's semantics

- The key compare (length, then the bytes by size class), the tag test,
  the hash rounds (std's algorithm, the same as Goose's), the overflow
  check of `it += 1` (`add; jo`, Goose's release build wraps).
