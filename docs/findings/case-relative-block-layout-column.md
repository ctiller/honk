# Block-result layout rejection column predates `{F}` parameters

`tests/errors_tc/relative_block_result_layout.honk` expects its rejection
at 12:36, the `=` of `a = F();` in
`fn replace<{F}>(a: Node[..4]&) { a = F(); }`. The message names the block
result, `F()` at 12:38; the column fits the line before function-value
parameters were written `<{F}>` (two characters longer than `<F>`).
The analogous `tests/errors_tc/relative_result_layout.honk` places the same
rejection for a function result at the call (`make(a[0])`, 17:9), and
`honki` and `honkc` both report 12:38.

Fix: set the case's column to 38. `docs/design/language/03.9-relative-references.md`
is unaffected.
