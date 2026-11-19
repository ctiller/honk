# honki roots a call's result where the call leaves its arguments

`tests/lifetimes/slice_ref_views.honk` (92:5) calls
`fn swap_out(p: u8[:]&, other: u8[>..]&) -> u8[:] { let old = p[0..2];
p = other[..]; return old; }` as `let old = swap_out(s, other);` with
`s = src[..]`, then clears `other` and prints `old`. The result views
what `p` viewed on entry (`src`), as language §9.2
(`docs/design/language/09.2-roots-and-depth-check.md`: "parameters
inherit roots from each call site"; Return) gives it; `honki check`
rejects the clear ("cannot clear other while old is still used: it may
hold a reference or slice into it (§5.1)").

`honki/check/retroots.honk` maps a result term "what argument i gives"
through `root()` of the argument after `honki/check/storesum.honk`'s
`apply_summary` has recorded the call's store of `other[..]` into `s`,
so the result takes the root the call leaves in `s`, not the one it was
given.

Fix: map a call's result terms through its arguments' roots as they
were before the call's own stores (or keep both where the callee may
both read and rebind the parameter).
