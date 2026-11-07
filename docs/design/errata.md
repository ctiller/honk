# Errata

Known defects in this design and in the acceptance cases (`tests/`) that a
review found and let land ([review.md](../rules/review.md#the-verdict)).
Each entry names where the defect is, what is wrong, and the evidence (the
statement or case it contradicts, or the program that shows it), and the
fix when one is known. A case or passage listed here is not evidence for
its claim until the entry is gone. A change that fixes an erratum deletes
its entry, and its review checks the fix.

## Design

* Tools §7.6: "or that expects a proof to be checked, is not run by
  `honk0`" contradicts testing.md, which lets `honk0` skip only cases whose
  command or options §7.6 leaves out, and no frontmatter key tells a runner
  which cases expect a proof to be checked. Fix: a criterion by command or
  options, or a testing.md change.
* Tools §7.5: "the modules of their own package they import" leaves direct
  versus transitive imports open, and "in source order" does not order lines
  across files (§7.2 does, for diagnostics).
* Tools §7.1 `check` "prints nothing when they pass" contradicts §7.2's
  warnings on standard error. Fix: "prints nothing on standard output".
* Proofs §4.5: "owes the generator demands of `{ gen(Arbitrary<S>()) }`"
  leaves `S` outside `Arbitrary`'s domain for a reference or slice parameter
  (`mutate_bytes(s: const u8[:])`).
* Tools §7.1 `build foo` with no file `foo`: whether the default output
  equal to the input is a usage error (2) or an unreadable input (1) is not
  ordered.

## Cases

* `tests/globals/global_init_effect_reject.honk`: its comment says every
  capability a function the initializer calls uses must be handled by a
  `with` inside it, but §11.1 excepts `Check` and `Abort` (an initializer
  calling `fn pick(i: i64) -> i64 / {} { let a: i64[3] = [7, 8, 9]; a[i] }`
  leaves `Check` unhandled and is valid). The oracle still follows. Fix: add
  "other than `Check` and `Abort`" to the comment.
* Rejection columns on a keyword, not the token their message names:
  `tests/coverage/eff_with_capability_no_members.honk` (21:5 is `with`;
  `Log` is 21:10), `eff_with_check_no_members` (19:5; `Check` is 19:10),
  `eff_handler_for_no_capability` (15:1 is `handler`; `Nope` is 15:15), and
  `eff_handler_named_incomplete` (21:1; `H` is 21:9).
