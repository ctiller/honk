# `x.s++` on a `spec` field

`docs/design/04.6-spec-types.md` lets executable code assign a `spec` field
in an assignment statement, so `x.s += 1;` is allowed. `x.s++;` is an
`incdec`, not an `assign`
(`docs/design/language/14.1-statements-and-expressions.md`), so it is not.

Options: count `incdec` as an assignment for `spec` fields and invariant
deferral, or keep it excluded.
