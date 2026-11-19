# honki does not count a local `let` derived from a named constant as one

`docs/design/language/03.1-scalars.md` (§3.1): a named constant is any
`let` (global, or local not mutated) whose initializer is, among others,
"a named constant" or "arithmetic/bitwise/shift/comparison/cast
operations on constant expressions", and named constants "may supply
array sizes, capacities, fill counts". In `program main` (importing `os`,
declaring `Stdio` and `Foreign`):

```honk
let K: u8 = 5;
let N = K >> 1;
let a: i64[N] = [0; N];
print(f"{a.len}");
```

`honki run` rejects it at 5:16, "array size N names a local variable, not
a constant"; the same with `let N = K + 1;`. Both should print the size
(2 and 6).

Fix: treat a local `let` whose initializer is a constant expression of
named constants as a named constant, as §3.1 lists, with an ok case.
