# `shrink_temporary_for_copy.honk` expects a traversed array-of-holders to be exempt from liveness

Language §5.1 (`docs/design/language/05.1-grow-only-arrays.md`) specifies
that a resizable array traversed by value in `for` is exempt from liveness
only for its own storage: if its elements hold references or slices (e.g.
`for h in wrap(arr) { print(f"{h.r}"); arr.pop(); arr.push(99); }`), it
remains a live holder across the loop and blocks the shrink.

`honki` already rejects both `for h in wrap(arr)` and `let w = wrap(arr); for
h in w`, whereas `tests/errors_tc/shrink_temporary_for_copy.honk` still claims
the loop holds nothing of a resizable result. Update
`shrink_temporary_for_copy.honk` and add a reject case for `for h in
wrap(arr)` shrinking `arr`.
