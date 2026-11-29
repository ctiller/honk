# lru: where honk-x64's instructions go

State at ed2de2b69: 153.9 instructions per operation inside the executable
(bench/icount.c, N = 100000, `setarch -R`); clang's whole loop is about 84.
Since then (2026-11-29): the port's masks are `i64` (below) and be/opt
narrow splits the slot load (below): 142.2/op; `find`'s proved `ensures`
drops `run`'s `slots[at]` check, and is itself no longer checked at run
time (only `runtime_check()` evidence checks, proofs §4.1): 138.2/op. The
groups below still give the ed2de2b69 counts unless they say otherwise; a
full re-itemisation of the miss and evict paths (about 44.6/op) is still owed.

Standard (Craig, 2026-11-29): no bounds, overflow or `as` check is a final
"required" entry. Each hot one must be removable by a proof added to the
port; where honkc cannot use such a proof to drop the check, that is a
honkc gap. Goose's release build keeps its bounds checks (GS_IDX) and
asserts; it skips only `as` and overflow checks.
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

## Checks a proof removes (each a port proof or a honkc gap)

- **Bounds check on the probe's `slots[i]`** (was 1.16/op): gone. `x & m`
  lies in `0..=m` for any `m >= 0` (no power of two needed), and with
  `m = len - 1` after a `len > 0` guard bce proves `i < len` itself
  (bce_domain_terms.honk ranged_op_term). The port's old `u64` mask, its
  `as u64`/`as!` casts and the call to `home` hid that from bce; the port
  now writes the mask as `i64` and `home` out in `find`.
- **Bounds check on `slots[at]` in `run`** (was 1.0/op): gone, by a real
  proof. `find` now `requires slots.len > 0` (the prover shows it at each
  call) and `ensures 0 <= result && result < slots.len`, with the probe's
  `invariant 0 <= i && i < slots.len` and the return inside the loop. Gaps
  closed for it: honkc checked every decidable `ensures` at run time
  whatever its evidence (now only `runtime_check()` evidence does, as 04
  says), bce takes a callee's `ensures` as facts about the call's result
  (bce_ensures.honk), and the prover knows `0 <= l & r <= r` for `r >= 0`
  (proof_bitwise.honk). 142.2 -> 138.2/op.
  Still a prover gap: after a `loop` left by `break` nothing is assumed
  (proof_loops.honk exec_loop_expr), so the ensures could not be proved
  with the old `break; ... return i;` shape.
- **Checked `as` conversions**: the mask's `as u64` is gone with the
  `i64` mask (the `len > 0` guard replaces its test). `key as u64` in
  the hash (`cmp $0; jl`, 1.0) remains. On a miss, `key as i32` and `(key % 1000) as i32`
  are two range checks each (`BrChain`, about 4 × 0.32). Goose's release
  build skips `as` checks. Facts at the call (`key >= 0`, because it is
  `(a*a)/KEYS` with `a >= 0`) would remove the `home` check.
- **Overflow checks**: `f.val += 1` (`add; jo`, 0.62) and `count++` on a
  miss (0.32) are checked i32/i64 adds. Goose release wraps. See the
  review's gaps below for the proofs that would remove them.
- **The `assert p != null` / `q != null` in `unlink` and `link_front`**:
  `cmp $0; je` × 2 on the hit path (×0.62). They are `runtime_check()`s
  the port asks for, as Goose's asserts are (its release build keeps
  them). A list invariant (sentinels: no link is null) would prove them.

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
- **The 8-byte `Slot` load split into halves**: done. be/opt narrow makes
  the two `ireduce`s two 4-byte loads at the 8-byte load's place, and x64
  takes `[base + index*8]` as each one's operand and folds the extensions
  in: `movl 4(b,i,8)` and `movl (b,i,8)` then `movslq` (0.81) remain.
  The `movslq` could be a `movslq (b,i,8)` if the low half's load sat in
  its use's block, which needs the load placed after the first half's
  branch (a sinking of loads be/opt does not do).
- **The `jmp` closing the probe loop** (1.16): the probe loop's bounds
  check sits at the bottom with an unconditional jump back. A rotated
  layout (test at the bottom branching to the top) saves one per
  iteration.
- **Spill stores** (4.05/op): the RNG state (1.0) and the counters on
  their own paths (about 3). These go with the reloads above.

## Gaps the falsification review found (2026-11-29), not yet fixed

Largest first. Each is a honkc gap unless it says otherwise.

- **The probe's exit is not threaded** (about 7.9/op): `slots[at].node`
  in `run` loads and checks again the slot the probe's last iteration
  loaded and tested. The slots header is loaded before the loop (`v328`,
  `v329`) and again in the inlined `find` (`v444`, `v445`); be/opt does
  not see them equal (loads are CSE'd only within a block), and the probe's
  last load does not reach the exit's use. clang-20 threads it.
- **Pool-relative offset arithmetic** (about 4.3 + 1.86/op):
  `isub(iadd(base, off), base)` is not folded to `off`; three
  `lea disp(%rbx)` before loads are not folded into the loads' operands.
- **A compare against 0 of a value known non-negative** (`cmp $0; jl`,
  1.0): honkc already uses the unsigned magic for it but keeps the test.
  `(key % 1000) as i32` is in range from the `srem` alone and its sign
  fix-up is dead once `key >= 0`; `key as i32` follows from
  `a` in `0..KEYS` (about 2.57 of BrChain plus 1 of fix-up).
- **Read-modify-write increments**: `f.val += 1` is 6 instructions where
  a checked `addl $1, 4(%rbx); jo` is 2; the counters reload, add and
  spill where clang uses `incq mem`.
- **`xs_mod` and the square**: 14 instructions to clang's 10 (`a < 25000`
  allows a 32-bit magic; the `movabs` is made twice). `op % 16`: 6 to 3
  (a `test` after `and`). The xorshift has 3 extra copies, not 4.
- **Overflow checks**: `count++` can be discharged by a loop invariant
  (bce reads invariants; untested here); `f.val += 1` needs a forall
  invariant over the nodes, which honkc does not use today (a gap).

## Not yet accounted

Smaller groups under 0.3/op each (the eviction path's `find` and
`map_remove`, `alloc`'s freelist `pop`) are not itemised.
