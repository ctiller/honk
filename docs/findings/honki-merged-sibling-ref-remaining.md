# Remaining `honki` gaps for merged sibling-field references at tail shrinks

`honki/check/shrinks.honk` (`whole_borrows_at`) now blocks direct tail
shrinks on an inexact merged sibling-field reference (`s.rname2 != -2`,
`tests/errors_tc/merged_sibling_field_ref_shrink_reject.honk`, §5.1 rule
4, §9.2), while three narrower variants are still accepted by `honki`
and rejected by `honk0`:

1. Loop-carried shrink (`honki/check/carried.honk`, lines 231-244):
   duplicates the old `whole_borrows_at` condition without the `merged`
   branch and uses the owner's struct type `S` instead of the shrunk
   tail field's array type (`while i < 2 { s.v.clear(); if i == 0 { q .=
   &s.n; } print(f"{q}"); i += 1; }`).
2. Nested-function shrink (`honki/check/nestsum.honk`, lines 550-557):
   `nested_shrink` passes the captured struct type `S` rather than the
   shrunk tail field `s.v` to `whole_borrows_at`, so `is_arr` is false
   (`fn wipe() { s.v.clear(); } wipe(); print(f"{q}");`).
3. Optional-element tail (`honki/check/wholeassign.honk`, lines 386-431):
   `holds_value` omits `TK.Opt`, so `holds_value(g, i64?, i64, 0)`
   returns false for `struct S { n: i64, v: i64?[>..] }`.

Fix: share the `merged` tail-element check in `carried.honk` and
`nestsum.honk`, add `TK.Opt` to `holds_value` in `wholeassign.honk`, and
add rejection cases under `tests/errors_tc/`.
