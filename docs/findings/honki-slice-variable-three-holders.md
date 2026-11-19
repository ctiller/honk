# honki misses an element of a slice viewing one of three holders

`docs/design/language/05.1-grow-only-arrays.md` rule 1 with
`docs/design/language/09.2-roots-and-depth-check.md` merged values rejects
`show(ws[0], clr(excl out))` after `third[0] = out[..];` and
`let ws = if c { words[..] } else if c { other[..] } else { third[..] };`
(shapes of `tests/errors_tc/shrink_slice_inexact_element_operand.honk`),
as honk0 does. `honki run` accepts it. With two holders it is rejected.
`honki/check/liveops.honk` `push_viewed_holders` reads the slice's
recorded roots, which hold no third candidate here.

Fix: record every branch's holder; add the case.
