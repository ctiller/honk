# honki lays out a variant type as its whole enum

`docs/design/language/03.4-placement-rules.md` §3.4 forbids only a type
containing itself by value, so `enum L { A { x: L.C, y: L.B }, B { y:
i64 }, C { z: L.B } }` is valid (`tests/typing/variant_payload_variants.honk`).
`honki/check/decls.honk` gives a variant type (`L.C`) its enum's layout
(tag and largest payload), so `L.A`'s payload would hold `L` inside `L`,
and the run reads past the value (an index error in
`honki/run/text.honk`).

Fix: lay out a variant type as its tag and its own payload, widening it
to the enum's size where it becomes the enum (§8.2 shape hierarchy).
