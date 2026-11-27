# honki leaves ghost-only `spec` field rules unimplemented

Proofs §4.6 (`docs/design/04.6-spec-types.md`) specifies that `spec` fields
are ghost-only: executable code may not read them and may assign them only in
ghost updates (multi-assignment or block proof `by` blocks), struct literals
may omit them (value arbitrary, constrained by invariants), and value
operations (`==`, `copy`, interpolated strings, elementwise operators,
destructuring, `fields<T>`) ignore them.

`honki/check/demands.honk` and its callers currently report "does not define
this yet" for these forms. Implement the §4.6 rules in `honki` and add
acceptance cases covering omitted `spec` fields, ghost-update writes,
rejected executable reads/writes, and value operations ignoring `spec` fields.
