# Implement local lifetime captures, lifetime forcing-function asserts, and unbound label rejection

Language §9.7 (`docs/design/language/09.7-inferred-and-declared-rights.md`)
and §4.4 (`docs/design/language/04.4-assignability.md`) specify that local
declarations `var<'a> x = ...;` / `let<'a> x = ...;` bind `'a` to `x`'s live
range (from declaration through last use and any live borrows into it, even
within the same block), `'a T&` / `'a T[:]` require the target's lifetime to
be at least `'a`, `assert 'a disjoint 'b;` (and `&&`-conjunctions of `>=`, `>`,
`<=`, `<`, `==`, `disjoint`) act as static forcing functions checked per
specialization during typecheck (unaffected by `--admit`, rejecting `by`
clauses or mixed value predicates, not replacing `requires` for `excl`-escape),
and any unbound lifetime label is a compile error.

`honki/check/stmt.honk` currently ignores local lifetime labels (even unbound
`'a`) and rejects named captures as not defined yet; `tests/lifetimes/emptied_static_fields.honk:42`
also has `assert 'a disjoint 'b && 'a >= 'b by { runtime_check(); };` over
overlapping live ranges, which contradicts §9.7 and must be removed/updated
when static lifetime asserts are implemented. Implement these rules in `honki`
(and `honk0`/`honkc`) with acceptance cases under `tests/`.
