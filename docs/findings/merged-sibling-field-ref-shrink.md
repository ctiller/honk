# `sibling_field_ref_shrink.honk` expects `ok` for an inexact merged reference at a tail shrink

Language §5.1 (`docs/design/language/05.1-grow-only-arrays.md`, rule 4) and
§9.2 (`docs/design/language/09.2-roots-and-depth-check.md`) specify that only
an exact reference to a sibling field is exempt from blocking a tail shrink;
an inexact reference merged across a sibling field and another variable (`var
q = &m; if s.v.len > 1 { q .= &s.n; }`) may refer into any storage in its
root's scope that could hold its pointee (§9.2, §9.5), blocking `s.v.clear()`
when the array's elements can.

`tests/lifetimes/sibling_field_ref_shrink.honk` currently expects `ok` (while
`honk0` and `honkc` already reject at 20:5). Convert the merged `q` part of
`sibling_field_ref_shrink.honk` to a reject case under `tests/errors_tc/` (and
update `honki` to reject it).
