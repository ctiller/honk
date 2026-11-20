# honki `ensures` constant evaluation misses unary `u64` and `::K` globals

`docs/design/language/07.3-returns-and-placement.md` §7.3 and
`docs/design/language/03.1-scalars.md` §3.1 allow a non-returning capability
to prove completion via a compile-time constant `false` `ensures` clause.

In `honki/check/completion.honk`, `const_bool` fails to evaluate two valid
compile-time constant `ensures` clauses to `false`, causing `honki` to
reject `fn go() -> i64 / { Stop } { Stop::stop(); }` as falling off the end:

- `let K: u64 = 0; ... ensures ~K < 1;` (`is_u64_operand` does not handle
  `Unary`, so `~K` is compared signed as `-1 < 1`)
- `let K: i64 = 1; ... ensures ::K == 2;` (`const_operand` rejects
  `q.name.global`)

Fix: handle `Unary` in `is_u64_operand`, allow `q.name.global` (`::K`) in
`const_operand` and `is_u64_operand`, and add acceptance cases.
