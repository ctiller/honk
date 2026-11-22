# Acceptance cases missing for `defer` definite assignment at loop exits and `let` double-assign

Language §6.6 (`docs/design/language/06.6-defer.md`) specifies that definite
assignment (§4.4) judges a `defer`'s assignments where it runs (at every
block exit: fallthrough, `break`, `continue`, `return`, and `return ... from`).

No acceptance cases under `tests/` yet cover:
* `var y: i64; loop { defer { y = 1; } break; } print(f"{y}");` (valid: `y`
  is assigned by the `defer` on `break`);
* `let y: i64; { defer { y = 1; } y = 2; }` (reject: `let y` is assigned
  twice when the `defer` runs at block exit).

Add both acceptance cases under `tests/` (updating `honk0`/`honkc`/`honki`
or their baselines as needed).
