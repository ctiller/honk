# honki's checkfree misses &j passed to a writable reference

`changes()` in `honki/check/checkfree.honk` doesn't see `bump(&j)` with
`fn bump(x: i64&) { x = 100; }` inside `if 0 <= j && j < a.len { bump(&j);
return a[j]; }` as a change to `j`: `honki check` exits 0 and the run
fails "index 100 out of bounds"; honkc rejects with "nothing shows j >= 0"
(§10.5). Fix: look through a unary `&` before taking the argument's root.
