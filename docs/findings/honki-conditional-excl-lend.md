# honki rejects a conditional excl lend to an excl parameter

`docs/design/language/05.1-grow-only-arrays.md` (shrinks across calls,
"Inexact roots"): "an `excl` borrow whose root is inexact (`if c { excl a
} else { excl b }`, ...) is an excl use of every candidate local and
caller parameter pointee of matching type". Such a borrow is a valid
argument for an `excl` parameter: the call is an excl use of `a` and of
`b`, and §5.1's "Arguments of one call" judges each candidate against
the other arguments.

honki (`honki/check/call.honk` `check_arg`) takes only `excl x` for an
`excl` parameter, so `drop(if c { excl a } else { excl b })`, with
`drop(xs: excl i64[>..<]&)`, is rejected ("lending if c { excl a } else
{ excl b } to an excl parameter needs excl"), and so is the same choice
written `match k { 1 => excl a, _ => excl b }`. That blocks
`tests/errors_tc/if_value_reference_argument_shrink.honk`,
`shrink_class_pair_holder_ref.honk` and `shrink_class_pair_slice_ref.honk`,
which expect the call's shrink of a candidate to be reported instead.

A fix exists and was held back to land on its own: accept each branch's
lend, check each candidate for the excl right and for overlap with the
other arguments, and make the call a shrink of every candidate.
