# `honk0` does not check `return … from f` from another function

`docs/design/language/07.3-returns-and-placement.md` converts a
`return … from f`'s value to `f`'s declared result type. With
`fn f(n: i64) -> (i64 where it > 0)` and the value -1:

```honk
fn f(n: i64) -> (i64 where it > 0) { helper(n); return 5; }
fn helper(m: i64) -> i64 { return m⚠️ from f; }
```

`honk0` prints -1 and exits 0, whether `helper` is nested in `f` or not.
`honkc` and `honki` fail the refinement contract (exit 70). A
`return n⚠️ from f` written in `f` itself is checked.

Fix: check `f`'s result refinement where a `return … from f` written in
another function arrives, with a case for each form.
