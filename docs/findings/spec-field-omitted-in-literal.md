# Whether a struct literal may omit a `spec` field is unstated

`docs/design/language/04.2-construction-contexts.md` §4.2 makes an omitted
field without a default a compile error, with no exception for the ghost
`spec` fields of `docs/design/04-proofs-and-lean-kernel.md` §4.1, yet
`tests/coverage/syn_decl_forms.honk` expects `P { x: 3 }` to compile for
`struct P { spec m: i64, .. }`. Nor does the spec say what value an
omitted `spec` field has where spec code reads it, or whether executable
code may read one.

Evidence: accepting the omission, `honki/check/literals.honk` ran
`assert s.m == 77 by { runtime_check(); }` and
`assert s.m != 77 by { runtime_check(); }` both without failure, and
`print(f"{s.m}")` ended stuck; it now reports "does not define this yet".

Options: (a) omission is an error, as §4.2 reads, and the test gives `m`;
(b) omission is allowed, §4.2 says so, and §4.1 states the omitted value
(arbitrary, constrained only by invariants) and forbids reading a `spec`
field outside spec code (`docs/design/04.6-spec-types.md`).
