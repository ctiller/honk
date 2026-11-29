# lru: where honk-x64's instructions go

State at ed2de2b69: 153.9 instructions per operation inside the executable
(bench/icount.c, N = 100000, `setarch -R`); clang's whole loop is about 84.
Counts below are executions per operation from `HONKC_X64_ANNOT` and
bench/x64annot.py on `s1_run` (the inlined `run`). Each group says whether
Honk's semantics require it, or names it a honkc gap. Each claim can be
falsified the way its group says: by showing a cheaper sequence that keeps
Honk's observable behaviour (same output, same traps at the same points).

Per operation, the loop runs: the RNG step and key (1.0), `find` with
1.16 probe iterations on average, the invalidation test (1.0), then one of
the invalidation path (0.06), the hit path (0.62) or the miss path (0.32).

## Required by Honk's semantics (and by the computation itself)

- **xorshift64 step** (`xs_next`): 3 shifts and 3 xors, plus the 3 copies
  x86's two-operand forms need because `v` stays live across each shift
  (`mov v,t; shl k,t; xor t,v`). 9 instructions, the minimum with
  two-operand forms.
- **`xs_mod(r, KEYS)` and `xs_mod(a*a, ...)/KEYS`**: modulo and division by
  constants by multiplying by a magic number: `shr`, `movabs`, `mul`, `shr`,
  `imul`, `sub` per modulo, and the square. About 13.
- **`home`**: `movabs`, `imul`, `shr`, `and`.
- **The probe's null and key tests, the hit test and the `op % 16` test**,
  each a compare and branch.
- **List surgery on a hit** (`unlink`, `link_front`, `f.val += 1`): 8
  four-byte stores and their 6 loads. The links are 4-byte offsets
  relative to the pool (§3.9), so each link read is `lea base+off` and
  each link written is `sub base`. (Whether Goose's generated C does the
  same arithmetic is not yet checked.)

## Required by Honk's semantics, likely absent from Goose release (unverified against its C)

To falsify one of these, show the check is provable from facts honkc has,
or that the spec lets it go.

- **Bounds checks on `slots[i]`**: `cmp len, i; jae` in every probe
  iteration (1.16) and again for `slots[at]` in `run` (1.0). `i` is masked
  by `len - 1`, but that only bounds it if `len` is a power of two, which
  nothing in the program states. Goose's release build has no bounds
  checks. A `slots.len` power-of-two invariant on `find`'s parameter (a
  port proof) would remove both.
- **Checked `as` conversions**: `(slots.len - 1) as u64`, which tests for
  a negative length (`cmp $0; jl`, 1.0), and `key as u64` in `home`
  (`cmp $0; jl`, 1.0). On a miss, `key as i32` and `(key % 1000) as i32`
  are two range checks each (`BrChain`, about 4 × 0.32). Goose's release
  build skips `as` checks. Facts at the call (`key >= 0`, because it is
  `(a*a)/KEYS` with `a >= 0`) would remove the `home` check.
- **Overflow checks**: `f.val += 1` (`add; jo`, 0.62) and `count++` on a
  miss (0.32) are checked i32/i64 adds. Goose release wraps.
- **The `assert p != null` / `q != null` in `unlink` and `link_front`**:
  `cmp $0; je` × 2 on the hit path (×0.62). They are `runtime_check()`s
  the port asks for; whether Goose's release build keeps its asserts is
  not yet checked.

## honkc gaps (no semantic reason)

- **Register copies the allocator adds** (about 11/op of the 20.5 "move"):
  - In the RNG step, the state lives in `rsi`, but the xors write `rax` and
    `rdi`, which costs 4 copies more than the 3 required.
  - `v79` (the key) is copied into `rax` for each `mul`/`imul`, where a
    choice of `rax` up front would save one.
  - On the hit path, `v234`/`v240` are copied before each `sub base` that
    turns an absolute pointer back into an offset. x86 has no
    three-operand `sub`, so the copy is needed while both stay live; these
    are gaps only where the pointer is dead after.
- **Reloads of spilled values** (11.9/op):
  - The `slots` header pointer `v9` (1.0) and `slots.len` (1.0) are
    reloaded each operation because they are spilled.
  - `head` (`v35`, 0.32 + 2 × 0.62), `v45` (0.94), `v51`
    (1.32) and the RNG state `v66` (1.0, reloaded after the `mul`s) are
    also reloaded.
  - The cause is register pressure: 15 allocatable registers for a loop
    twice clang's size. Whether clang keeps each of these in a register is
    not yet checked against its disassembly.
- **The loop counter** (`v58`): reloaded on both paths into the latch,
  incremented and stored (3/op).
- **The 8-byte `Slot` load split into halves**: `mov 8(...)`, `mov`,
  `shr 32`, `mov r32,r32`, then `movslq` (4 + 0.81 per probe iteration).
  Two 4-byte loads at the same point (`movl 4(p)`, `movslq (p)`) are 2.
  This is a be/opt rewrite still to be made (load narrowing).
- **`mov %edi,%edi` after `shr $32`** (1.16): a zero extension of a value
  whose top half is already zero. A known-bits fold of
  `uextend(ireduce(ushr x, 32))` to `ushr x, 32` removes it (it goes away
  anyway with the narrowing above).
- **The `jmp` closing the probe loop** (1.16): the probe loop's bounds
  check sits at the bottom with an unconditional jump back. A rotated
  layout (test at the bottom branching to the top) saves one per
  iteration.
- **Spill stores** (4.05/op): the RNG state (1.0) and the counters on
  their own paths (about 3). These go with the reloads above.

## Not yet accounted

Smaller groups under 0.3/op each (the eviction path's `find` and
`map_remove`, `alloc`'s freelist `pop`) are not itemised.
