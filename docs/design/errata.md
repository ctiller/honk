# Errata

Known defects in this design and in the acceptance cases (`tests/`) that a
review found and let land ([review.md](../rules/review.md#the-verdict)).
Each entry names where the defect is, what is wrong, and the evidence (the
statement or case it contradicts, or the program that shows it), and the
fix when one is known. A case or passage listed here is not evidence for
its claim until the entry is gone. A change that fixes an erratum deletes
its entry, and its review checks the fix.

## Design

* Tools §7.1 `build foo` with no file `foo`: whether the default output
  equal to the input is a usage error (2) or an unreadable input (1) is not
  ordered.
* Language §10.5: checkfree is judged on exactly the listed discharges, which
  leave the check on `q[qh]` under `while qh < q.len` with no `0 <= qh` guard,
  so `tests/optimizer/checkfree_bfs.honk` (ok) is contradicted (open question
  F18).
* Language §4.2's plain initializers name no field read or `as!`, yet
  `tests/codegen/named_init_order.honk` reorders `c: p.b, a: p.a` and
  `tests/coverage/tce_reorder_unchecked_cast.honk` reorders `a: x as! i32`
  (open question F12).
* testing.md: ok-case stdout is compared "exactly", yet every runner reads
  `\r\n` as `\n` first; a case expecting `hi\n` passes on output `hi\r\n`.
* Tools §7.6: §7.1's `--help`, `-h`, and `-V` are not in the subset's option
  list, so read strictly `honk0` skips the three `*_help` tool cases it runs.

* Tools §7.5: "imports in resolution order" is defined nowhere; with two
  imports sharing a third, honkc's order matches no stated one.
* Effects §3.3: bounds-check elimination by §10.5's `b.len >= a.len`
  assertion contradicts keeping checks behind `sorry`, `fuzz`, or `--admit`.

* `honki`: `Check::stack` fires after 10,000 activations, not at the
  8 MiB abstract-frame budget of language §10.4 and targets §5.1.
* `honki` records `decreases` only under `verified(total)` or in a proof,
  against language §6.4, §7.8 and targets §5.2.
* `honki` rejects positional struct literals (language §4.2), and types a
  variant literal as its enum (§3.5); `growshrink_store_parameter` and
  `variant_literal_slice_return` pass in `honki` only through these.
* `honki/run/call.honk`'s header says an unverified callee's false
  `requires` performs `Check::contract`; the run ends with requires
  violated (targets §5.2).
* Baselines: `honki.txt` lists `nested_array_{clear,scope}_reject` as
  incomplete though `honk0` passes them; `honkc.txt` leaves cases `honki`
  passes outside `lag`.

* Language §6.5: "no type-level name shadows another (§11.1)" says more
  than §11.1 and §3.2, which forbid only a generic parameter or binder
  sharing another's name; a generic `T` beside a global `struct T` is valid.
* Language §7.1, §11.1: the namespace of a built-in type is undefined for
  method calls, and a global-namespace type's is not looked up first;
  `tests/syntax/global_function_names.honk` lost its `xs.last()` line.

* `honki` does not track loop or measure instances (targets §5.2), and its
  suite ignores `instance`; any value passes.
* `honki` records a cast's refinement at the operand, not at `as` as targets
  §5.2's table says (`refinement_cast_reject`, 12:13 for 12:15).
* `honki` evaluates spec and ghost integer arithmetic with overflow checks,
  not mathematically as targets §5.1 says.

* Targets §5.2: "such a `requires` needs a written proof" has no ground in
  proofs §4.1, which lists every evidence; whether `sorry` in `by` counts is open.
* `honki` checks a function's `decreases` only under `verified(total)` and in
  proofs, even with `runtime_check()` evidence (language §7.8).
* `honki/driver/suite.honk` still passes a proof-phase case on a static
  evidence rejection without a witness (testing.md); no case reaches it.
* `honki/run/state.honk` says requires violated is for verified callees; and
  `honki/` cites labels (HQ2a–HQ10a, IQ2b) no document defines.

* Language §14: a function's `contract` rule has no `by` slot, so
  `decreases n by { ... };` parses as a proof expression on `n`;
  `runtime_check_fn_decreases` relies on the other reading.
* `open-questions-open-1.md` F27 still lists `assert` as contextual or
  reserved, though §14.1 now reserves it.
* Targets §5.2 does not give `honki` the `Check::contract` a narrowing
  `assert` keeps behind `sorry` or `fuzz` (proofs §4.1), which
  `assert_narrow_keeps_check` expects.

* `tests/optimizer/hoisted_branch_check.honk`: a later tail-loop check gives
  the same exit and stdout, so the else arm's shared check is unevidenced.
* `tests/runtime/heap_pop_empty.honk`: `sift_hole`'s check gives the same
  outcome, so "the sifts never run on an empty heap" is unevidenced.
* Ten cases name the `Check` member they perform but no longer observe it
  (`overflow_checked_by_default`, `div_euclid_overflow_i16`/`_i32`,
  `convert_checked_by_default`, `convert_wider_slot`, `nonneg_division_wrap`,
  `folded_overflow_aborts`, `assert_statement_fails`, `narrow_negate_wider_slot`,
  `for_end_global_names`). Fix: a handler reporting the operands.

* Proofs §4.6 makes `tri`'s `n + tri(n - 1)` an `int`, whose return as
  `i64` must fit: `tests/proofs/spec_and_proof_fn.honk` now holds a false
  obligation (n = 2^32). Fix: `tri` over `int` or `nat`, or a `requires`.
* Proofs §4.6 and language §6.1/§6.3: an integer meeting a float in spec code
  converts both to `real` or stays IEEE; `n as f64` for an `int` is unstated.
* Language §6.1 rejects `b < 300` for `b: u8`; proofs §4.6 makes spec
  comparisons exact, so the same `assert` is valid by one and not the other.
* Proofs §4.6 lists conversion sites without assignment or compound
  assignment in spec code.
* Proofs §4.6 leaves the narrowing `assert`'s kept check (§4.1) out of where
  spec code runs.
* `tests/proofs/spec_int_runtime_exact.honk`: `b + 1 == 256`'s executable
  counterpart is a compile error, not a wrap as its comment says.

## Cases

* Cases a call's `requires` contradicts, now that it needs evidence at the
  call (proofs §4.1): `tests/coverage/syn_tracked_moves.honk` (lines 32, 39,
  43) and `syn_tracked_tail_move.honk` (line 34) call `consume` where
  nothing shows `p.settled`, with no discharge.
* Cases a loop contract or `decreases` contradicts, now that each needs
  evidence outside `verified(...)` (proofs §4.1, language §6.4, §7.8):
  `tests/tools/obligations_decreases_unverified.honk` expects §7.8's failing
  `g` to be reported `unverified` with exit 0; and
  `tests/proofs/spec_and_proof_fn.honk`'s `spec fn tri` declares
  `decreases n` with no `requires`, so `n` may be negative where it is
  entered and nothing discharges it.
* `tests/codegen/named_init_inplace.honk` reorders two `u8[]` fields, which
  language §4.2 now forbids.
* `tests/proofs/refinement_and_tracked.honk:45` calls `consume` without
  evidence for its `requires` (proofs §4.1).
* `tests/coverage/cgn_program_stack_no_params.honk:21` quotes §11.3's removed
  "the budget is 8 MiB".
