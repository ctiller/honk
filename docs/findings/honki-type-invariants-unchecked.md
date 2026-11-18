# Type invariants have no stated scope or placement

`docs/design/04-proofs-and-lean-kernel.md` §4.1 lets structs and enums
carry `invariant P;` clauses that hold at every construction and field
mutation, and `docs/design/05.2-demands-through-honki.md` records where
such an obligation is placed as open design debt. Nor does the spec say
which names an invariant may use: a struct's fields, as
`tests/proofs/demand_codec_helper.honk`'s `invariant tag >= 0;` suggests,
and, for an enum, which variant's payload.

Evidence: `honki/check/decls.honk` can neither typecheck an invariant nor
record its obligation, so it reports "does not define this yet" for any
struct or enum with one, keeping `tests/proofs/demand_codec.honk` and
`tests/coverage/syn_decl_forms.honk` listed.

Fix: state the scope and placement in §4.1 and targets §5.2; then honki
typechecks each invariant in that scope and records it there, with a
rejection case for an ill-typed one and a witness case for a false one.
