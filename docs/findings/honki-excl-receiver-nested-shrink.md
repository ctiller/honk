# honki accepts a nested excl-parameter shrink through a method-call receiver

`docs/design/language/05.1-grow-only-arrays.md` (§5.1): a shrink while a
view of the array is live is rejected, and `excl a` lent to a parameter
the callee shrinks is an excl use of `a` at the call. In `program main`
(importing `os`, declaring `Stdio` and `Foreign`):

```honk
var a: u8[>..] = [1, 2, 3];
fn g(x: excl u8[>..]&) { x.clear(); }
let r = a[..];
(excl a).g();
print(f"{r.len}");
```

`honki run` accepts it and prints `3` although `r` views the cleared
array; the same call written `g(excl a)` is rejected naming `r`
(`honki/check/nestsum.honk`, the call's excl use). Needs a reject case.
