# honki calls a function's `if` of struct literals a copy

`honki/check/relref.honk` (`no_rel_copy`) rejects a function whose result is an `if`
whose branches are struct literals holding self-relative links:

```honk
fn pick(first: Node&, c: bool) -> Node { if c { Node { id: 6, next: first } } else { Node { id: 7, next: first } } }
// xs.push(pick(xs[0], true));
```

`honki check` (as `main`'s): `copying a value of type Node, which contains
self-relative references, is not supported; construct it in place` at
the `if`; `honkc` prints. An `if` is a construction context whose branches
are built in its destination
(`docs/design/language/04.3-in-place-construction.md`), and the
function's result is built in its caller's
(`docs/design/language/07.3-returns-and-placement.md`), so no copy is
made. Fix: treat an `if`/`match` of literals in result position as built
in place.

The same rejection stops `tests/coverage/tcf_relative_branch_built_in_place.honk`
(19:5, `make`'s `if`, one branch returning) and
`tests/storage/relative_block_results.honk` (32:26, an `if` that is a
trailing block's result).
