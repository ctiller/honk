# Value generics: compile-time value parameters

The owner's sketch (2026-11-20), for `lower` and shader specialization:

```honk
fn foo<x: int>() {
  if (x > 3) { ... }
}
foo<2>(); // branchless
```

A generic parameter may be a compile-time value; each distinct argument is
its own specialization, so tests on it fold (SPIR-V specialization
constants fall out of it at `lower`, targets §5.3). The spec has no such
parameter today:

* `docs/design/language/03.3-the-array-family.md` §3.3: "Honk has no size
  parameters (`fn f<N>(a: i64[N])` is an error)".
* `docs/design/language/07.1-declarations-and-generics.md` and
  `07.7-generics-and-monomorphization.md`: generic parameters are types
  (and capability instances, effects §3.7); instantiation is by type.

Points to settle:

* Which types a value parameter may have: the exact spec types (`int`,
  `nat`, as sketched), machine integers, `bool`, enums, flat structs.
* Arguments: constant expressions only (literals, named constants, other
  value parameters)? Inferred from a call's arguments, or explicit only?
* Whether a value parameter may size an array (`i64[x]`), which §3.3 now
  forbids, and whether `T[x]` takes part in type identity and unification.
* Monomorphization (§7.7): one specialization per value; the instantiation
  trace and the limit on the number of instances.
* Proofs: a value parameter is a known constant in contracts and in the
  prover's facts for that specialization.
* honki: how its reference checker and interpreter represent a value
  instantiation (targets §5.1).

No implementation follows until spec text exists; no acceptance case
covers it. Related: `docs/findings/lower-program-bindings.md`.
