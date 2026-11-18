# What executable code may do with a `spec` field is unstated

`docs/design/04-proofs-and-lean-kernel.md` §4.1 lets a struct declare ghost
`spec` fields, and `docs/design/04.6-spec-types.md` makes "a `spec` field
and each value given one" spec code, computed mathematically and erased
before emission. Neither says whether a struct literal may omit one
(`docs/design/language/04.2-construction-contexts.md` §4.2 makes an
omitted field without a default an error, yet
`tests/coverage/syn_decl_forms.honk` expects `P { x: 3 }` to compile for
`struct P { spec m: i64, .. }`), what an omitted one holds, whether
executable code may read or assign one, nor whether `==`, `copy`, an
f-string, an elementwise operator, a destructuring pattern or `fields<T>`
sees one.

Evidence: before abstaining, honki ran `P { x: 1, m: v + 1 }`, `v` the
largest `i64`, to an overflow abort, though spec arithmetic does not
overflow, and printed `p.m`. `honki/check/demands.honk` and its callers now
report "does not define this yet" for a literal giving or naming a
`spec` field outside spec code, one omitting it anywhere, and each value
operation above on a value holding one.

Options: (a) executable code may not name a `spec` field, a literal
outside spec code may omit one (its value arbitrary, constrained only by
invariants), and value operations ignore it; (b) a literal must give it,
its value an obligation to fit its type (§4.6); (c) as §4.2 reads, with
`syn_decl_forms` giving `m`.
