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


* `honki` evaluates spec and ghost integer arithmetic with overflow checks,
  not mathematically as targets §5.1 says.

* `honki/` cites labels (HQ2a–HQ10a, IQ2b, A1, A3, A5a, FQ1b, FQ2,
  K2a, K6b, OR1, FI1) and dated rulings no document defines.
* `honki/check/overload.honk` ranks every integer literal exact at i64, so
  `f(9223372036854775808)` beside `f(u64)` is rejected and a generic beats
  `f(u64)`; language §3.1 types the literal u64.
* `honki::start` re-runs global initializers under the host budget, not the
  program's `stack(n)`: one recursing 87,000 deep under `stack(32 MiB)`
  ends "break or continue".
* Language §3.3 makes a later global's type-fixed `.len` and a string
  global's `.len` known without running code; honki rejects sizes naming
  them, and all three implementations reject `let N = B.len;` before them.
* honki rejects `[Shape.Circle { r: 1 }, Shape.Dot]` (expects
  `Shape.Circle`) yet accepts the reverse order (language §8.2).
* honki's `hex_float` rounds twice in the subnormal range
  (`0x1.0000000000001p-1075` gives 0.0, C99 5e-324) and overflows its i64
  exponent on `0x1p99999999999999999999` (Check::overflow; compilers: inf).
* honki ranks an adaptable float (`let k = 0.5; a(k)`, `a(n * 0.5)`) at
  f64, not as a literal (language §6.3): `a(f32)` beside `a(i64)` fails.
* honki's package diagnostic names no owner (`error:  needs the package`).
* `honki/driver/suite.honk` does not compare `stderr`, which testing.md's
  shared oracles include.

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
* `tests/proofs/spec_int_runtime_exact.honk`: `b + 1 == 256`'s executable
  counterpart is a compile error, not a wrap as its comment says.

* Language §11.1: "`std` holds the prelude scope's declarations, whatever
  the program declares" vs both compilers, for which a program's `fn std::last`
  hides std's `last`.

* Targets §5.2 requires written evidence for an unbounded `requires` where
  proofs §4.1 accepts a proof the compiler finds.
* Language §9.3 keeps a check behind `sorry`, `fuzz`, or `--admit`; targets
  §5.3 and proofs §4.1 owe nothing past a false assumed `assert`.
* Language §14: `requires P by { ... }` has a slot but no stated meaning.
* `honki` refuses `runtime_check` on a quantifier only inside operators, not
  under `if` or in an `assert` (targets §5.2).

## Cases

* `tests/proofs/spec_and_proof_fn.honk`'s `spec fn tri` declares
  `decreases n` with no `requires` or `by`, so `n` may be negative where it
  is entered and no proof discharges it (proofs §4.1, language §7.8).
* `tests/codegen/named_init_inplace.honk` reorders two `u8[]` fields, which
  language §4.2 now forbids.
* `tests/coverage/cgn_program_stack_no_params.honk:21` quotes §11.3's removed
  "the budget is 8 MiB".
* `prelude_name_hidden_call`, `syn_program_name_hidden`, `prelude_names_hidden`
  and `eff_prelude_abort_in_namespace` quote §11.1 text since replaced.
* `tests/proofs/refinement_and_tracked.honk:45`'s `consume(p2)` is provable
  only through `settle`'s body, which a contract-only prover need not use.
* `tests/tools/obligations_sorry_narrowing.honk`'s oracle cannot see the
  run-time check its comment says is absent.
* `tests/errors_tc/param_default_mistyped.honk` says a default is checked
  where declared; language §7.1 says nothing of it, `param_default_misfit`
  says at each call leaving it out, and honk0's and honkc's lag entries rest
  on it.
* `tests/baseline/honkc.txt` lists 14 proof-dependent ok cases under lag
  (`call_owner_alias_ok`, `callee_local_*_discharge_ok`, `array_*_ok`,
  `spec_and_proof_fn`) because honki passes them, but honki judges no proof
  (targets §5.2); they are incomplete.
* `refinement_cast_reject` has no witness, so honki skips it and nothing
  evidences the cast's obligation at `as`; `loop_invariant_undischarged_reject`
  passes with instance comparison removed, so that comparison is unevidenced.
