# `honki` abstains on struct and enum type `invariant` clauses

`docs/design/04-proofs-and-lean-kernel.md` (§4.1), `language/14-grammar.md`,
and `05.2-demands-through-honki.md` (§5.2) specify type `invariant P;`:
struct invariants have fields in scope, enum invariants have `self` in scope
(`match self`), and per-variant invariants have payload fields in scope;
obligations are recorded at construction and field/whole-value mutation (at
the construction/mutation's first token, or `by` for a deferred block proof).

Evidence: `honki/check/decls.honk` currently abstains ("does not define this
yet") on any struct or enum with an `invariant`, keeping
`tests/proofs/demand_codec.honk` and `tests/coverage/syn_decl_forms.honk`
listed.

Fix: typecheck struct, enum, and per-variant invariants in `honki` and record
their obligations per §5.2, with rejection and witness cases.