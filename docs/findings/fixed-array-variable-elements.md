# Whether a fixed array may hold variable-size elements

`docs/design/language/03.3-the-array-family.md` lists `T[k]` as of the
fixed class but restricts elements only for `T[>..<]`, `T[..k]` and
`T[..]` (fixed-size) and `T[]`, `T[>..]` (fixed or variable); `T[k]` is
in neither bullet. §1.1 (`01-core-concepts.md`) makes a compound's class
the max over its parts, so `varint[2]` (§3.6: a varint is 1–10 bytes) or
`S[2]` with `struct S { v: varint }` would be variable, against the
table's "fixed", and indexing it ("bounds-checked: against `k` for fixed
arrays", §3.3) would index a sequential array.

`honkc` and `honk0` reject each such type where it is written (`struct S
{ xs: varint[2] }`, a payload `B { s: varint[2] }`, `let a: S[2]`,
`u8[][2]`): "fixed array elements must be fixed-size: varint". `honki`
(`honki/check/`) accepts all four and runs them (`s.xs[1]` prints 300).
I found no case under `tests/` that covers it.

Options:
1. `T[k]` elements must be fixed-size: add `T[k]` to §3.3's first
   bullet (what both compilers do); `honki` then rejects these types.
2. `T[k]` may hold variable elements, the array then of the variable
   class and sequential like `T[]`: fix the table's class for that case.
