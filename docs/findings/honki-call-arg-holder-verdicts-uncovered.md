# The reference checker keeps a length argument's holder live through the call

`docs/design/language/02-lexical-structure.md` §2.5 reads an earlier
by-value argument before evaluating later arguments. Under §5.1,
`pool.len` does not keep pool's held references live through the call.

`tests/lifetimes/holder_length_argument_before_shrink_ok.honk` passes
`pool.len` before lending tape exclusively to a callee that clears it.
Pool holds a slice into tape, but has no later use. The case must print
`1 0`; the reference checker reports that runn shrinks tape while pool
is still used. Restrict `honki/check/exclhold.honk` and shrink liveness
to arguments whose values actually retain those views.

The `tests/errors_tc/holder_call_direct_reject.honk`, inline-slice,
aliased-payload, later-argument, recursive, for-body, and if-body neighbors
keep a holder live as an argument. The struct-reference form is pinned by
`tests/errors_tc/holder_struct_reference_call_reject.honk`. Each must
remain rejected: a reference or slice argument lives through the call (§9.6).
