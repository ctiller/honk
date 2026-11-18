# Bare runtime_check() and sorry() outside a by block are unspecified

`docs/design/04-proofs-and-lean-kernel.md` §4.1 defines `runtime_check()`
and `sorry(...)` only within `by { ... }`; nothing says whether a call of
either elsewhere is valid. `honki run` executes
`fn f() -> i64 { runtime_check(); return 1; }` as a no-op (prints 1);
`honkc check` rejects it ("unknown function: runtime_check"), likewise
`sorry("x");`. Under `verified(abortfree)`, `honki/check/afevidence.honk`
now judges only calls within parsed `by` blocks, so `honki check` accepts
that body where `main` rejected it ("forbids runtime_check"), and `honk0`
still rejects it.

Options: (a) a call of either outside a `by` block is a compile error;
(b) it is an ordinary no-op call and no evidence. A case either way.
