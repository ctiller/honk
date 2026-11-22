# Acceptance cases for §4.4 destructuring checks are missing

Language §4.4 (`docs/design/language/04.4-assignability.md`) specifies
nominal type checking, exact fixed-array lengths and runtime `Check::index`
slice/dynamic-array lengths, nested variant refutability in `if let`/`guard
let`, rejection of irrefutable `if let`/`guard let` patterns, and by-reference
binding for non-fixed parts.

No acceptance cases under `tests/` yet cover:
* nominal type mismatch (`let Point { x, y } = q;` where `q` is not `Point`);
* fixed-array length mismatch (compile error) and slice/non-fixed array length
  mismatch (`Check::index` at run time);
* nested variant patterns inside `if let` / `guard let`;
* irrefutable `if let` / `guard let` rejection;
* destructuring non-fixed values by reference without copying into temporaries.

Add acceptance cases under `tests/` for each rule (updating `honk0`, `honkc`,
and `honki` or their baselines as needed).
