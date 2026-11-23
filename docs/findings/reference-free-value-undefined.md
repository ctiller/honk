# Acceptance case missing for non-literal overwrite not emptying a holder

Language §5.1 (`docs/design/language/05.1-grow-only-arrays.md`) specifies
that a reference-free value emptying a holder's reference slots is `null`,
`[]`, a string literal, or a struct or non-fill array literal whose
reference/slice-holding fields or elements (including omitted field defaults)
are recursively such (non-reference fields may take any expression).

With `let other = "o"; words = ["", other]; out.clear();`, `honki`
(`honki/check/heldfield.honk`, `ref_free`) already rejects per §5.1, while
`honk0` and `honkc` currently accept. Add a reject acceptance case under
`tests/errors_tc/` pinning this rule (updating compiler baselines if needed).
