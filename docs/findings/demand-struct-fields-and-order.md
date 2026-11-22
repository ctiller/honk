# Acceptance cases missing for mistyped demanded fields and concrete-before-open struct order

Proofs §4.4 (`docs/design/04.4-demands-and-evidence.md`) specifies that a
concrete struct completing open declarations folds regardless of declaration
order (language §11.1) and must match every demanded executable field's type
and mode.

No acceptance cases under `tests/proofs/` yet cover:
* a concrete struct declaring a demanded field with a different type or mode
  (`struct S { x: i64, .. }` with `struct S { x: bool }`);
* a concrete struct written before its open declaration
  (`tracked struct S { x: i64 }` followed by `struct S { x: i64, .. }`).

Add acceptance cases for both under `tests/proofs/` (updating `honk0`/`honkc`
baselines or implementations as needed).
