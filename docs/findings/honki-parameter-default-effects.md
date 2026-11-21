# Parameter default effects still judged against some callees' rows

`docs/design/language/07.1-declarations-and-generics.md`: "Default effects
belong to omitted-argument calls, which must handle or declare them, not to
the callee's row. Supplying an argument neither evaluates its default nor
requires its effects."

`honki/check/rowdefaults.honk` adds a default's effects to each call that
omits its argument, and stops judging them against the callee's own row,
only when the callee is not generic and every such call is in a
non-generic function with a written row. Otherwise honki still reports
`unhandled capability Value in call to Value::get` at the default. With
`fn take(x: i64 = Value::get()) -> i64 / {} { x }` that happens when
`take()` is in a generic function, in a function without a written row
(nested or not), in an inline handler's member, in a global's
initializer, in a block literal given to a generic function, or is `F()`
for `apply<take>`; also for
`fn take<T>(y: T, x: i64 = Value::get()) -> i64 / {} { x }` called as
`take(true)`. So `fn wrap<T>(y: T) -> i64 / { Value } { take() }`, called
inside a `with Value`, is rejected though wrap declares Value.

A callee without a written row still takes its defaults' effects into its
inferred row: `fn take(x: i64 = Value::get()) -> i64 { x }` called as
`take(9)` in `fn pure() -> i64 / {}` is rejected, `unhandled capability
Value in call to take`.

These are over-rejections; each needs an ok acceptance case. Fixing them
needs rows judged through function values and generic functions without
written rows, which `honki/check/rows.honk` does not judge yet.
