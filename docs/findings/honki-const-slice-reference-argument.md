# honki passes `&s` to a slice parameter only for a writable slice

`docs/design/language/03.8-references.md` (§3.8): a reference behaves as
its pointee in by-value argument passing;
`docs/design/language/09.5-writability.md` (§9.5): a parameter declared
`u8[:]` specializes to the caller's constness. With `fn f(v: u8[:]) ->
i64 { return v.len; }` and `let s: const u8[:] = b[..];`, both say
`f(&s)` is `f(s)`.

Evidence: `honki check` accepts `f(s)` and rejects `f(&s)` with
"expected a value of type u8[:], got const u8[:]&"
(`honki/check/constness.honk`, `slice_arg`, reads `&s` as its pointee
only when the pointee widens to the parameter's type, and `const u8[:]`
does not widen to `u8[:]`). With `s` a writable `u8[:]`, `f(&s)` is
accepted.

Fix: read `&s` as its pointee wherever `s` itself would be accepted, a
`const` slice included (the parameter specializing to it), with a case
for this program.
