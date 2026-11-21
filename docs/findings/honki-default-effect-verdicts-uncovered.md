# honki verdicts on parameter default effects no case pins

Each needs an acceptance case under `tests/effects/`.
`docs/design/language/07.1-declarations-and-generics.md`: default effects
belong to omitted-argument calls, not to the callee's row;
`honki/check/rowdefaults.honk` judges them there. With
`capability Value { fn get() -> i64; }` and
`fn take(x: i64 = Value::get()) -> i64 / {} { x }`, main rejected each
program below at the default (`unhandled capability Value in call to
Value::get`).

Accepted now, with the output shown:
1. `take()` inside `with Value { fn get() { 5 } }` in a `/ {}` function: 5.
2. `take()` in a `for` loop of a `/ { Value }` function; `take(i)` in a
   `while` and `take(5)` in a `loop` of a `/ {}` function.
3. `fn inner(x: i64 = Value::get())` and `fn take(x: i64 = inner())`:
   `take(1)` in a `/ {}` function and `take()` in a `/ { Value }` one: 1 7.
4. `take(n - 1, x + 1)` in the body of a two-parameter `take`, and
   `fn take(x: i64 = take(Value::get()))`, each called omitting `x` from a
   `/ { Value }` function.
5. `take(4)` of a `take` nested in a `/ {}` function; `take()` in a
   nested `/ { Value }` function.
6. Method syntax: `n.take()` in a `/ { Value }` function and
   `n.take(2)` in a `/ {}` one: 8 3.
7. `fn take(a: i64, x: i64 = Value::get(), y: i64 = Other::get())`:
   `take(1, 2)` in a `/ { Other }` function.

Rejected at the omitted call instead (`unhandled capability Value in call
to take`): `take()` in a `/ {}` function, through a default chain as in 3,
of a nested `take`, in a nested `/ {}` function, in a `while` loop, by
method syntax, and in a function called by another; `take(1, 2)` of 7 in
a `/ { Value }` function reports `Other`.
