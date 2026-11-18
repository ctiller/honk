# A case does not show that a bare `guard let` continues a loop

`tests/syntax/destructuring_if_guard_let.honk` claims a bare `guard let`
in a loop body "goes on to the next iteration" (§6.4), but the only
`Shape.Dot` is the first element and no later iteration prints, so
leaving the loop gives the same output: with `else { break; }` added to
that `guard let`, `honki run` prints the case's `stdout` exactly.

Fix: put a `Dot` after an element that fails the pattern (e.g. order the
array `Box, Dot, Empty`, adjusting `stdout`).
