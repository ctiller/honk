# `relative_result_multi_layout.honk` expects representation-change wording instead of type mismatch

Language §7.3 (`docs/design/language/07.3-returns-and-placement.md`) specifies
that returned call results must match the declared return type's array shape
(`T[k]` never converts implicitly to `T[..m]`; a shape mismatch is a type
error).

`tests/errors_tc/relative_result_multi_layout.honk` (`fn forward(...) -> i64,
Node[..4] { return make(first); }` where `make` returns `i64, Node[2]`)
currently expects `"a result containing relative links to its destination
cannot change representation"`, whereas `honki` reports `"expected a value of
type (i64, Node[..4]), got (i64, Node[2])"`. Update the case's oracle to the
type mismatch.
