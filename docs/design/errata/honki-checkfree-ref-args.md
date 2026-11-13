# honki's checkfree misses changes through reference arguments

`changes()` in `honki/check/checkfree.honk` ignores a place passed to a
writable reference parameter, so honki accepts `verified(checkfree)`
functions whose bounds check fails: a guarded `j` then `bump(j)` with `fn
bump(x: i64&) { x = 100; }` before `a[j]`, and a `reslice(v, e)` that
re-points `v.s` inside `for i in 0..v.s.len` or after `assert b.s.len >=
a.len`; honkc rejects each (§10.5). Fix: passing a place to a writable
reference parameter is a change.
