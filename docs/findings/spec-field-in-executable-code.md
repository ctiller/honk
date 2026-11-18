# What executable code may do with a `spec` field is unstated

`docs/design/04-proofs-and-lean-kernel.md` §4.1 lets a struct declare ghost
`spec` fields and lets multi-assignment and block proofs (`{ ... } by
{ ... }`) make ghost updates, as `tests/proofs/demand_codec.honk` does
with `d.canonical = true;` inside one; `docs/design/04.6-spec-types.md`
makes "a `spec` field and each value given one", a contract, a claim, a
`where` predicate and a `by` block spec code. Neither says whether a
struct literal may omit one
(`docs/design/language/04.2-construction-contexts.md` §4.2 makes an
omitted field without a default an error, yet
`tests/coverage/syn_decl_forms.honk` expects `P { x: 3 }` to compile for
`struct P { spec m: i64, .. }`), what an omitted one holds, whether
executable code may read one, or assign one outside a ghost update, nor
whether `==`, `copy`, an f-string, an elementwise operator, a
destructuring pattern or `fields<T>` in executable code sees one.

Evidence: `honki/check/demands.honk` and its callers report "does not
define this yet" for a literal omitting a `spec` field, for reading one
outside spec code (in a block proof's own statements too), for assigning
one outside spec code but as a block proof's ghost update, and for each
operation above outside spec code on a value holding one, of a struct, a
generic struct's instance or a variant (destructuring one anywhere).

Options: (a) executable code may not name a `spec` field but to update
it in a ghost update, a literal may omit one (its value arbitrary,
constrained only by invariants), and value operations ignore it; (b) a
literal must give it and value operations see it; (c) as §4.2 reads,
with `syn_decl_forms` giving `m`.
