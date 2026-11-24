# Remaining §4.4 destructuring checks are unimplemented across compilers

Language §4.4 (`docs/design/language/04.4-assignability.md`) specifies
nominal type checking (now pinned by
`tests/errors_tc/destructuring_nominal_mismatch_reject.honk`), exact
fixed-array lengths and runtime `Check::index` slice/dynamic-array
lengths, nested variant refutability in `if let`/`guard let`, rejection
of irrefutable `if let`/`guard let` patterns, and by-reference binding
for non-fixed parts.

These four checks still lack compiler implementation and acceptance
cases under `tests/`:

* fixed-array length mismatch (compile error; `honki` exits 2, `honk0`/
  `honkc` accept) and slice/non-fixed array length mismatch
  (`Check::index` at run time);
* nested variant patterns inside `if let` / `guard let`;
* irrefutable `if let` / `guard let` rejection (`honki` exits 2,
  `honk0`/`honkc` accept);
* destructuring non-fixed values by reference without copying into
  temporaries.

Implement these checks and add acceptance cases under `tests/`.
