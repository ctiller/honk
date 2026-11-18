# An excl parameter's borrow escapes into a parameter through a nested function

`docs/design/language/09.7-inferred-and-declared-rights.md` forbids
storing a borrow derived from an `excl` parameter into another
parameter's storage without lifetime labels. `honki/check/rterms.honk`
(`excl_escape`) checks only stores whose root and destination are the
current function's own parameters, so
`fn fill(buf: excl u8[>..]&, out: V&) { fn inner() { out.a = buf[..]; } inner(); }`
is accepted, while the same store written directly in `fill` is
rejected ("cannot escape").

Fix: resolve captured roots (upvalues) to the enclosing function's
parameters in `excl_escape`.
