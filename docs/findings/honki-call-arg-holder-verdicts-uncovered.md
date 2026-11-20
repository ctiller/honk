# honki verdicts the call-argument holder fix changed that no case pins

`honki/check/exclhold.honk` (`call_arg_holder`, §5.1 rule 1,
`docs/design/language/05.1-grow-only-arrays.md`) now rejects, as
`tests/errors_tc/cycle_binding_shrink_aliased.honk`, these with
`return tape.ops.len;` after the call: `run(ops, excl tape)` with
`ops = pool[0..1]` and `pool` holding `Op.Loop { body:
tape.ops[0..1] }` (also with `body: b` of `let b = tape.ops[0..1]`, and
with a recursive `run`), and `run(pool[0..1], excl tape)`. The rule
settles each as invalid; each needs a reject case.

Unchanged and wrong: with a statement in place of the return,
`runn(pool.len, excl tape)` is rejected ("cannot call runn: it shrinks
tape while pool is still used"), though `pool.len` is read by value
first (§5.1 rule 1); it needs an ok case. With the return it is
accepted.
