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
* Language §14.1: `matchitem := arm | constfor "{" arm ("," arm)* ","? "}"`
  allows only arms in a `const for` body, yet `tests/typing/const_for_arm_tails.honk`
  and `tests/coverage/tcf_const_for_valueless_tail.honk` nest a `const for`
  there and expect ok. Fix: let the body hold `matchitem`s.

## Cases

* `tests/coverage/eff_member_call_shadow.honk`: its stdout cannot show that
  `::Core::syms()` and `/ { ::Core }` name the global `Core`: a compiler
  reading every `::Core` as `core::Core` also prints "7 5", and its
  `wrong_stdout` "5 7" is reached by neither misreading. Fix: install both
  handlers around each call (`with core::Core {7} { with ::Core {5} { ... }
  }`), so the misreading prints "5 5".
* `tests/coverage/tce_size_global_method.honk`: `G` is `i64[3]`, which has no
  `.push` (§3.3), so a conforming compiler may report the missing member
  instead of the case's message. Fix: name a value `G` has that §3.3 does
  not count as constant.
* `tests/coverage/tcf_branch_adaptable_lets.honk`: it quotes §6.4 rule 1
  (floats adapt to `f32` when paired with `f32` branches), but neither branch
  is `f32`; its acceptance rests only on a branch tail being a use (§6.3).
* `tests/coverage/tcf_pending_push_string.honk`: its comment cites
  "questions_cov1 Q27", a file not in the repository.
