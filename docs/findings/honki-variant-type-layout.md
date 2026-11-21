# honki lays out a variant type as its whole enum

`docs/design/language/03.4-placement-rules.md` §3.4 forbids only a type
containing itself by value, so `enum L { A { x: L.C, y: L.B }, B { y:
i64 }, C { z: L.B } }` is valid (`tests/typing/variant_payload_variants.honk`).
`honki/check/types.honk` (`size`) gives a variant type (`L.C`) its enum's
size, the tag and largest payload, so `L.A` cannot hold `L.C` and `L.B`
within `L`. `layout_enum` (`honki/check/decls.honk`) marks `L` laid out
before its payloads, so `L.A`'s fields read `L`'s size before it is set
(0). `honki check` accepts the case; `honki run` fails with "honk runtime
error: index 2 out of bounds (length 2)" in `honki/run/text.honk`.

Fix: lay out a variant type as its tag and its own payload, and widen it
to the enum's size wherever it becomes the enum (§8.2 shape hierarchy):
every copy, conversion, binder and rendering in `honki/run/` that now
takes a variant value at its enum's size.
