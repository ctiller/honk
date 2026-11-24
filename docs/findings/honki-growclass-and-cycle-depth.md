# honki `growclass` misses unclassifiable args and `cyclestore` stops at depth 8

Two gaps remain in `honki/check/growclass.honk` and `honki/check/cyclestore.honk`:

* **`growclass.honk` (§4.2, `docs/design/language/04.2-construction-contexts.md`)**:
  an argument `growclass` cannot classify (a global, a call's result, an element
  or field path of a local, or a function value's call) is still treated as
  distinct storage, accepting overlapping growth during construction where §4.2
  rejects when distinctness cannot be proven.
* **`cyclestore.honk` (`val_params`, §7.8, §9.2)**: traces a stored value's
  parameter roots through `id(...)` calls only 8 levels deep, accepting a
  cycle store nested 11 levels deep.

Fix: conservatively treat unclassifiable arguments as potentially aliasing in
`honki/check/growclass.honk` and remove the fixed depth-8 cutoff in
`honki/check/cyclestore.honk`, with rejection cases under `tests/errors_tc/`.
