# Acceptance case missing for global function hiding builtin `sorry` in `by`

Language §11.1 (`docs/design/language/11.1-modules-and-globals.md`) specifies
that a program function hides prelude/built-ins of its name (including
`sorry`, `fuzz`, and `runtime_check` inside `by` blocks), while `format` joins
overloads via Koenig lookup on the formatted value's namespace.

Add a reject acceptance case under `tests/errors_tc/` pinning that declaring
`fn sorry(n: i64) -> i64` hides builtin `sorry` inside
`assert a.len > 0 by { sorry("x"); };` (`honki` already rejects; `honkc`
currently overloads it).
