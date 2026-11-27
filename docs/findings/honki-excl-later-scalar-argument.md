# `honki` allows later call arguments to access targets lent `excl` earlier

Language §5.1 (`docs/design/language/05.1-grow-only-arrays.md`, Arguments of
one call) and §9.6 (`docs/design/language/09.6-borrow-rights.md`) specify that,
apart from §9.6's two-phase method/UFCS receiver borrow (`xs.resize(xs.len -
1)`), an explicit `excl` argument's lend begins when evaluated (§2.5
left-to-right) and freezes its target through the call, so any later argument
that accesses the target or keeps a borrow or holder of it live across the
`excl` argument (`run(excl tape, pool.len)`, `run(excl tape, tape.ops.len)`) is
a compile error.

Currently `honki/check/exclhold.honk` (`in_scalar_arg`) exempts scalar-valued
later arguments on direct field reads: while `honki` rejects `run(excl tape,
pool.len)`, it still accepts `run(excl tape, tape.ops.len)`. Reject it in
`honki` and add reject/ok acceptance cases.
