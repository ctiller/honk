# `honki` never checks refined struct fields or array elements

`honki` performs no check converting a value to a refined struct field or
array element type. With `struct S { f: i64 where it > 0 }`,
`fn first(xs: (i64 where it > 0)[2]) -> i64`, and `b = 0`:

```honk
let m = first([b, a])⚠️;
let s = S { f: b }⚠️;
print(f"{m} {s.f}");
```

prints `0 0` and exits 0. By `docs/design/04.8-evidence-scope.md`, each
mark's `runtime_check()` covers that conversion, so the run should fail the
check (exit 70). The judge in `honki/check/evcover.honk` already counts these
conversions as obligations; `honki/run/` does not check them.

A refinement given as a type argument, or on an enum variant's field
(`tag(E.A { x: b })⚠️` with `x: (i64 where it > 0)`), is not checked
either:
`pos(Box { v: b })⚠️` with `struct Box<T> { v: T }` and
`fn pos(b: Box<(i64 where it > 0)>)` runs with `b = -3`. `honkc` and
`honk0` check none of these forms, with or without the mark.

Fix: check field and element refinements, a type argument's included,
where a struct or array literal is built and where a value converts to
such a type, in each implementation, with an acceptance case.
