# When an argument's excl lend starts is open for later scalar arguments

`docs/design/language/02-lexical-structure.md` §2.5 reads an earlier
by-value operand before a later one executes, and §5.1 rule 1 keeps only
references and slices of earlier arguments live. Neither says whether a
scalar argument written after the `excl` one (`runn(excl tape, pool.len)`,
`runn(excl tape, first_inc(pool[..]))`, pool holding a slice of
`tape.ops`) conflicts with that lend: §9.6 forbids another borrow rooted
in the target live at an excl use, and §5.1 counts a variable named later
in the same statement as live.

The reference checker rejects both ("cannot call runn: it shrinks tape
while pool is still used"); `honki/check/exclhold.honk` in_scalar_arg
exempts only scalar arguments before the lent one. It already accepts
`runn(excl tape, tape.ops.len)`.

Options (no pick): (a) the lend starts when its argument is evaluated, so
a later argument naming a holder of the target is live at it and both
programs stay errors; (b) the lend takes effect at the call, after every
argument is read, so a later by-value scalar is exempt like an earlier
one; (c) as (b) for reads of the target or holder only, not for calls
that could reach it. An acceptance case pins the choice.
