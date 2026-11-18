# honki rejects a variant type held through another enum's variant

`tests/typing/variant_payload_variants.honk` says a payload may hold a
variant type of its own ADT by value unless a variant holds itself
(`docs/design/language/03.4-placement-rules.md`). `honki check` rejects

```honk
enum L { A { m: M.P, w: i64 }, B { y: i64 }, C { z: L.B } }
enum M { P { q: L.C }, Q }
```

with `enum L contains itself by value` (3:17), though no variant holds
itself; `honk0` and `honkc` run a program building `L.A { m: M.P { q: L.C
{ z: L.B { y: 7 } } }, w: 99 }` and print `99 7`. `holds_own_variant`
(`honki/check/decls.honk`) does not look through `M.P`, so `honki` neither
abstains (as `docs/findings/honki-variant-type-layout.md` says it does on
such an enum) nor judges it. Fix: as that finding's, lay a variant type
out as its tag and own payload.
