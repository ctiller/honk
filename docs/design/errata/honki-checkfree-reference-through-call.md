# honki's checkfree misses references reached through calls and structs

`writers` in `honki/check/checkfree.honk` follows only `&y`, `.= y` and a
declared reference bound to `y`, so honki accepts `verified(checkfree)`
functions that bind `let r: i64& = id(j);` or `let r .= id(j);` (with `fn
id(x: i64&) -> i64& { x }`) and write `r = 100` inside the guard, that
pass `W { p: j }` to a `setw` writing `w.p = 100`, or that write a
by-value `W` parameter aliasing the index; each run ends "index 100 out
of bounds", and honk0 and honkc reject all four (§10.5). Fix: a reference
a call returns from a writer argument, and a struct with a reference
field, count as writers.
