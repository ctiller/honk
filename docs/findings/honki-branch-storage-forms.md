# honki takes no `match`, `loop` or keyword-block branch as storage

`docs/design/language/04.1-values-and-passing.md` (§4.1): "At a
reference-typed destination (... a reference parameter), each branch binds
by reference instead", the constructs being "an `if`, `match`, `block`,
`loop` or bare `{ }`"; a
function's own local "is *moved* by `return`, or as its body's final
expression"; §6.4 counts `break` values among a construct's branches.

* `tests/typing/branch_reference_parameters.honk` passes
  `match a { 10 => b, _ => a }` (line 60), then `block { ... break a; ...
  b }` and `loop { break a; }`, to `set(x: i64&, ...)`: `honki check`
  reports "a mutable reference argument must name storage" at 60:9.
  `honki/check/lend.honk` (`branch_storage`) knows `if` and bare blocks
  only, and `honki/run/eval.honk`'s `place` evaluates no `match` or
  `loop` as a place.
* `tests/typing/branch_reference_arguments.honk`: a local named by a
  `break` out of a function's tail `loop`/`block` is copied, not moved:
  `honki check` reports "a is not fixed-size and is not copied implicitly
  (§4.1): pass copy(a) for a copy" at 67:25.

Fix: treat `match` arms and `break` values as branches in both the
storage and the move judgments, and evaluate them as places in the run.
