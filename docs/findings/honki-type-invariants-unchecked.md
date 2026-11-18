# Reference checker accepts type invariants without checking them

`docs/design/04-proofs-and-lean-kernel.md` §4.1 lets structs and enums
carry `invariant P;` clauses that hold at every construction and field
mutation, and `docs/design/05.2-demands-through-honki.md` records where
such an obligation is placed as open design debt. `honki/check/decls.honk`
therefore accepts a struct's or enum's invariants without typechecking
them or recording any obligation: `enum E { A, invariant 1 + true; }` is
accepted, and so is a program that builds a struct breaking its invariant.

What is missing from the spec: which names an invariant may use (a
struct's fields, as `tests/proofs/demand_codec_helper.honk`'s
`invariant tag >= 0;` suggests; for an enum, which variant's payload),
and where its obligation is recorded (construction, each field write, the
end of a multi-assignment or `{ ... } by` block).

Fix: state the scope and placement in §4.1 and targets §5.2; then honki
typechecks each invariant in that scope and records it there, with a
rejection case for an ill-typed one and a witness case for a false one.
