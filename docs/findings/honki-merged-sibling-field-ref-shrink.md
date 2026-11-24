# `honki` accepts an inexact merged reference to a sibling field at a tail shrink

Language §5.1 (`docs/design/language/05.1-grow-only-arrays.md`, rule 4)
and §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`) exempt
only an exact reference to a sibling field from blocking a tail shrink.
An inexact reference merged across a sibling field and another variable
(`var q = &m; if s.v.len > 1 { q .= &s.n; }`) blocks `s.v.clear()`.

`tests/errors_tc/merged_sibling_field_ref_shrink_reject.honk` pins this
rejection (`honk0` and `honkc` reject at 17:5), while `honki` currently
accepts it (listed under `## lag` in `tests/baseline/honki.txt`).

Fix: in `honki`, restrict the sibling-field exemption to exact sibling
references and remove `tests/errors_tc/merged_sibling_field_ref_shrink_reject.honk`
from `tests/baseline/honki.txt`.
