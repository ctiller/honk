# Errata

Known defects in this design and in the acceptance cases (`tests/`) that a
review found and let land ([review.md](../rules/review.md#the-verdict)).
Each entry names where the defect is, what is wrong, and the evidence (the
statement or case it contradicts, or the program that shows it), and the
fix when one is known. A case or passage listed here is not evidence for
its claim until the entry is gone. A change that fixes an erratum deletes
its entry, and its review checks the fix.

## Design

* §11.1 Globals: the first bullet lets an initializer call only Honk
  functions whose row is `/ {}`, while the bullet on handlers lets a `with`
  inside the initializer handle a callee's capabilities (`let t = { var n =
  0; with Emit { fn emit(v: i64) { n += v; } } { produce(); } n };` with
  `produce` performing `Emit`; also `apply()` in
  `tests/errors_tc/inpool_null_nested_read_init.honk`). Fix: the first bullet
  keeps only the no-`extern fn` limit, and the `/ {}` check of the whole
  initializer governs what callees may use.
