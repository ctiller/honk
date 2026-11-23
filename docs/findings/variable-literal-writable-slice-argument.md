# honki rejects an array literal at an unannotated `T[:]` parameter at the call instead of the write

Language §4.2 (`docs/design/language/04.2-construction-contexts.md`) and §9.5
(`docs/design/language/09.5-writability.md`) specify that an array literal
passed to an unannotated `T[:]` slice parameter specializes `T[:]` as
read-only (`const T[:]`), so read-only callees succeed and mutating callees
fail at the write inside the callee.

`tests/errors_tc/variable_literal_slice_argument.honk` passes `[Txt { .. },
Txt { .. }]` to `fn mutate(ts: Txt[:])` and expects `"cannot assign"` at the
write (14:47); `honki` currently rejects at the literal (16:21). Fix `honki`
to allow viewing variable-element literals as read-only slices at unannotated
`T[:]` parameters so the write is reported.
