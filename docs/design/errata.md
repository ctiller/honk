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


* testing.md: ok-case stdout is compared "exactly", yet every runner reads
  `\r\n` as `\n` first; a case expecting `hi\n` passes on output `hi\r\n`.
* Tools §7.6: §7.1's `--help`, `-h`, and `-V` are not in the subset's option
  list, so read strictly `honk0` skips the three `*_help` tool cases it runs.

* Effects §3.3, language §9.3 and §7.8 omit a `Check` behind any proof block
  or proof; targets §5.3 keeps one behind `sorry`, `fuzz`, or `--admit`.
* Targets §5.3: a check removed on a function's own `requires` is unconditional
  only if every caller proves that `requires`, which nothing demands.
* testing.md: a `witness` need not meet the called function's `requires`, so
  it can confirm a false rejection; the `honki` paragraph still says it
  judges every rejection case.
* Targets §5.1: §10.4's abstract frame counts what an implementation keeps on
  the native stack, so stack parameters do not fix where `Check::stack` fires;
  §5.1 gives workers a budget though threads are outside `honki`.
* Targets §5.3: a backend gets one `Fn`, without the definitions it reaches;
  §1 says every transformation works on `Fn`, §5.3 that representations are
  the compiler's own.

* Language §7.8 makes a failed `decreases` an error only in `proof` and
  `verified(total)`; proofs §4.1 makes every contract of a `verified(...)`
  function a static obligation, and honkc rejects one under
  `verified(proven)`.
* Proofs §4.1: "an `invariant` is a proof obligation only" leaves open
  whether an unproven one in an unverified function is an error.

* testing.md "Compiler stages": "each running the acceptance suite" covers
  the `honkc` fixed point, which stages §6.3 defines only by byte-identical
  build output. Fix: apply it to `honk0`, `honkc0`, and `honki` only.

## Cases

* `tests/errors_tc/init_order_capacity.honk`, `init_order_relative.honk`,
  and `init_order_variant.honk`: each expects a reordered named initializer
  to be rejected, but §4.2 now counts its initializers (names, literals,
  including `f"..."`) as plain, so the reorder is allowed.
* `tests/proofs/loop_invariant_range_reject.honk`: `requires n >= 0` lets the
  invariant fail on entry at `n == 0`, so the back-edge claim has no
  evidence. Fix: `requires n >= 1 && n <= 100` and `tally(1); tally(3);`.
