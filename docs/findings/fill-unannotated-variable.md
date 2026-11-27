# honki accepts non-fixed lvalues in unannotated array and fill literals

Language §4.1 (`docs/design/language/04.1-values-and-passing.md`) specifies
that elements of an unannotated array literal `[v, ...]` or fill literal
`[v; n]` are value-typed destinations and reject implicit copying of
non-fixed lvalues (requiring `copy(v)` or `v[..]` explicitly).

With `var base: u8[] = "ab";`, `honki` (`honki/check/literals.honk`) currently
accepts both `let c = [base; 3];` and `let c = [base, base];` as slice views
(and `honk0` accepts `[base; 3]` as a copy). Fix `honki` to reject both and
add reject cases under `tests/errors_tc/` (with `copy(base)` / `base[..]`
counterparts).
