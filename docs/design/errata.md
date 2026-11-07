# Errata

Known defects in this design and in the acceptance cases (`tests/`) that a
review found and let land ([review.md](../rules/review.md#the-verdict)).
Each entry names where the defect is, what is wrong, and the evidence (the
statement or case it contradicts, or the program that shows it), and the
fix when one is known. A case or passage listed here is not evidence for
its claim until the entry is gone. A change that fixes an erratum deletes
its entry, and its review checks the fix.

## Cases

* `tests/globals/global_init_effect_reject.honk`: its comment says an
  initializer may call only functions whose row is empty, and its message
  ("calls noisy, whose row is not empty") states that rule, which §11.1 no
  longer makes. The rejection still follows: `Stdio` is not handled inside
  the initializer. Fix: state the comment and message as an unhandled
  capability.
