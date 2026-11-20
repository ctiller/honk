# honki misses a whole assignment of a variant field as a shrink

Language §5.2 (`docs/design/language/05.2-grow-shrink-arrays.md`) and §4.4:
assigning a place whole frees the grow-shrink array it holds.
`tests/errors_tc/growshrink_variant_field_assign.honk` assigns `w.v`, of
variant type `Value.A { items: i64[>..<] }`, while `r = &w.v.items[1]`
is live, and expects "cannot assign w.v while r (bound at ...) is still
used: it may refer into w.v".

Evidence: `honki check` accepts it. `honki/check/lend.honk`
(`owns_resizable`) and `honki/check/shrinks.honk` (`views_owned`) look
into struct fields but not ADT payloads. Adding `Variant` and `Enum`
payloads to both makes honki reject at 19:5, but with "cannot assign w
while r is still used: it may hold a reference or slice into it (§5.1)",
the message it also gives the same program with a struct field, not the
case's.

Fix: treat ADT payloads as fields in both, and report a whole assignment
of a field holding a grow-shrink array as a shrink of that field (the
`(bound at ...)` form of `still_used`).
