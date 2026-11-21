# A scalar method receiver before an excl argument keeps its holder live

`docs/design/language/02-lexical-structure.md` §2.5 reads an earlier
by-value operand before a later one runs, and method syntax `x.f(a)` is
`f(x, a)` (§7.1). `honki/check/exclhold.honk` `in_scalar_arg` exempts
number and bool arguments written before the lent one, but only
`c.args`, never the receiver. With `fn runf(n: i64, tape: excl Tape&) ->
i64 { tape.ops.clear(); n }` and pool holding `tape.ops[0..1]`,
`runf(pool.len, excl tape)` is accepted, but `pool.len.runf(excl tape)`
is rejected ("cannot call runf: it shrinks tape while pool is still
used"), as on main. Fix: treat a scalar receiver passed by value to a
scalar first parameter as an earlier argument. Needs an ok case under
`tests/lifetimes/`.
