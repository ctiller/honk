# honki rejects a variant type held through another enum's variant

`tests/typing/variant_payload_variants.honk` says a payload may hold a
variant type of its own ADT by value unless a variant holds itself
(`docs/design/language/03.4-placement-rules.md`). `honki check` rejects

```honk
enum L { A { m: M.P, w: i64 }, B { y: i64 }, C { z: L.B } }
enum M { P { q: L.C }, Q }
```

with `enum L contains itself by value` at the `L.C` of `enum M` (2:17 with
the two enums on lines 1 and 2), though no variant holds itself; `honk0`
and `honkc` run a program building `L.A { m: M.P { q: L.C { z: L.B { y: 7
} } }, w: 99 }` and print `99 7`. `enum_cycles`
(`honki/check/rootstruct.honk`, through `closes_cycle` and
`payload_closes`) judges the variant type `M.P` by every variant of `M`,
and a field of type `L.C` as holding `L` itself. Fix: judge
containment by the variant held, and lay out such an enum's variant types
as `honki/check/nest.honk` does where an enum's payload holds its own:
each as its tag and own payload.
