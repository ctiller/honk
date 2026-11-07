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
* Tools §7.6: "whose command or options fall outside this subset" leaves
  open whether a command or option §7.1 never names (as in
  `tests/tools/usage_error.honk` and `bad_option.honk`) falls outside it.
  Fix: "whose command or options are §7.1's that this subset leaves out".

## Cases

* `tests/tools/check_accept.honk`: its comment says `check` "writes
  nothing", but the case has no `writes` oracle (with `build` in place of
  `check` it still passes). Fix: `writes: []` with a `wrong_writes`.
* `tests/tools/check_reject_diagnostic.honk`: its comment claims the path
  "as named on the command line", but stderr lines match as substrings, so
  a `./`-prefixed path passes too. Fix: drop the claim, or a `wrong_stderr`
  of `/check_reject_diagnostic.honk:`.
