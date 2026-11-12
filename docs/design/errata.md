# Errata

Known defects in this design and in the acceptance cases (`tests/`) that a
review found and let land ([review.md](../rules/review.md#the-verdict)).
Each entry names where the defect is, what is wrong, and the evidence (the
statement or case it contradicts, or the program that shows it), and the
fix when one is known. A case or passage listed here is not evidence for
its claim until the entry is gone. A change that fixes an erratum deletes
its entry, and its review checks the fix.

## Design

* Tools §7.5: "the modules of their own package they import" leaves direct
  versus transitive imports open, and "in source order" does not order lines
  across files (§7.2 does, for diagnostics).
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

* Targets §5.1, testing.md: `honki` judges proof-phase rejections "with the
  reference checker", which decides no proofs; nothing in the reference gives
  those 256 verdicts.
* Targets §5.3: a compiled outcome is always one `honki` gives, yet rewrites
  may remove a `Check` behind a `sorry`, `fuzz`, or admitted obligation, which
  may be false.
* Targets §5.1: no outcome for `exit(code)` (language §9.3), and the trace
  carries no exit status, though cases compare `exit`.
* Targets §5.1: `Check::stack` depends on §10.4's stack budget and per-target
  frame constant, which no `honki` run parameter fixes.
* Targets §5.3: nothing relates a backend's `ExecFn` to the `Fn` its
  `requires` is over.
* Targets §5.3: "not yet proven" states status in a design document.
* testing.md "Adequacy": "every mutant fails some case" cannot hold for
  mutants the acceptance contract cannot observe (an inlining budget).
* testing.md "Baselines": whether `honki`, which has no baseline yet, counts
  among "every other implementation" for `shared` is open.
* `honkc/README.md`, `stdlib/README.md` link `ExecFn` and `lower` to §5, not
  §5.3.

* testing.md: ok-case stdout is compared "exactly", yet every runner reads
  `\r\n` as `\n` first; a case expecting `hi\n` passes on output `hi\r\n`.
* Tools §7.6: §7.1's `--help`, `-h`, and `-V` are not in the subset's option
  list, so read strictly `honk0` skips the three `*_help` tool cases it runs.

## Cases

* `tests/errors_tc/init_order_capacity.honk`, `init_order_relative.honk`,
  and `init_order_variant.honk`: each expects a reordered named initializer
  to be rejected, but §4.2 now counts its initializers (names, literals,
  including `f"..."`) as plain, so the reorder is allowed.
