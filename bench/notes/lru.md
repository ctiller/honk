# lru: where honk-x64's instructions go

State at github main after this change: 119.0 instructions per operation
inside the executable (bench/icount.c, N = 100000, `setarch -R`); clang's
whole loop is about 84. History: 153.9 at ed2de2b69; 142.2 with the port's
`i64` masks and be/opt narrow; 138.2 with `find`'s proved `ensures`
(no `slots[at]` check); then, from the falsification review's gaps: a loop
view's slice passed to `find` (no header reload), simplify's
`(p + q) - p`, fold's bounds from how a value is made, and the x64 folds
(flags after `and`, a 4-byte load's own register as its zero-extension,
`p + c` in every memory operand): 119.0. The table below itemises it; the
sections after it say which items Honk requires and which are gaps.

## Per operation, by path (116.8 of 119.0 annotated)

| instr/op | where |
|---:|---|
| 28.2 | register allocator: moves, reloads, spill stores |
| 16.6 | `find` in `run`: guard, hash, probe (1.16 iterations), the jump into the probe loop |
| 13.3 | no source line (line 197): magic sequences of `xs_mod`, `/ KEYS`, `% 1000`; the slot's two words packed for its store |
| 9.0 | xorshift step and the key's square |
| 7.8 | `unlink` (hit 0.62, evict 0.16) |
| 6.6 | `link_front` (hit 0.62, miss 0.32) |
| 5.6 | hit path: checked `f.val += 1`, `hits++` |
| 5.2 | miss path: `misses++`, `count == CAP`, `as i32`, the slot's store, `count++` |
| 4.9 | `alloc` (freelist pop or push) |
| 4.0 | `slots[at].node`: the probe exit's reload and null test |
| 3.1 | `map_remove` (invalidation 0.06, evict 0.16) |
| 2.4 | evict's own lines: `tail.prev`, `find`, `free.push`, the refind |
| 2.2 | the final walk (once, over CAP nodes) |
| 2.0 | `op % 16` and its branch |
| 2.0 | the loop counter (line 13) |
| 1.7 | setup: `resize`, sentinels |
| 2.2 | other: `KEYS` operand 1.0, `count == CAP` 0.6, `home` 0.5, invalidation 0.1 |

The rest (2.2) runs outside `run` (start-up, printing).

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

(Counts in this section and the next two are ed2de2b69's unless they
say otherwise; the table above is current.)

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

## Gaps the falsification review found (2026-11-29)

Done:
- **The slots header loaded twice**: `find`'s slice argument now comes
  from `run`'s loop view of `slots` (be/lower, 65a8da91a), so the probe
  and `slots[at]` use one data pointer and length. -7.1.
- **`isub(iadd(base, off), base)`** is `off` (simplify, 0bbb01e2c) and
  the i32 written back is the loaded one; the extensions of 4-byte loads
  are their registers (x64). The three `lea disp(%rbx)` fold into each
  load's and store's operand, in any block (x64 const_form).
- **Compares against 0 of values known non-negative** and the key's
  `as i32` checks, the `% 1000` sign fix-up: fold's bounds from how a
  value is made (shape.honk, b68967dc8). The upper `key as i32` test
  (0.32) remains: the key's bound needs the square's operand, which fold
  sees only as a block parameter at its last run before the magic.
- **`op % 16`**: the `test` after `and` goes (x64 reuses ZF).
- **amode_at**: a constant plus an offset past 32 bits no longer folds
  into a missing index register (b74f82340, isel case amode_far).

Open, largest first:
- **The probe's exit is not threaded** (4.0 + 1.9): `slots[at].node` loads
  the slot the probe tested again, and `f0`'s null test is a `sete`
  tested after `op % 16`. Needs forwarding the probe's load of the slot
  through its two exits (null slot, key found) and then threading the
  known null test into the hit and miss paths; with `find` no longer
  guarding `len > 0` both exits leave the probe block directly. clang-20
  threads it.
- **Register allocation** (28.2): the RNG state and counters spilled
  across each operation, copies around two-operand instructions.
- **Read-modify-write increments**: `f.val += 1` loads, adds, `jo`s and
  stores in two blocks; a checked `addl $1, 4(%rbx); jo` would change
  the memory before the trap path reads the old value, so it needs that
  path to read the new one. The counters are spilled values (an RA
  matter).
- **`xs_mod` and the square**: `a < 25000` allows a 32-bit magic; the
  64-bit magic constant is made twice (two iconsts). The xorshift has 3
  copies more than needed.
- **Overflow checks**: `count++` can be discharged by a loop invariant;
  `f.val += 1` needs a forall invariant over the nodes.

