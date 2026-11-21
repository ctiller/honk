# The reference interpreter's copies share the arrays an array's elements hold

`docs/design/language/04.1-values-and-passing.md`: `copy(x)` is "a fresh
copy of the stored value", costing O(size) for a variable or resizable
value. §7.3 makes each return of one of several locals a copy made
before the defers run (§6.6).

`honki/run/array.honk` (`copy_arrays`, used by `deep_copy` for `copy(x)`
and by `copy_returned` for those returns) gives a fresh storage to each
array the value holds directly or in a struct field, but copies an
array's elements cell by cell, so an array an element holds stays shared
with the original. Probes (`show` iterates the result and prints each):

* `S[>..]` locals, `struct S { id: i64, xs: i64[] }`, a and b one element
  each, `defer { for &s in a { s.xs[0] = 99; } }`, `if first { return a; }
  return b;`: `pick(true)` prints `99`; the copy gives `1`.
* The same with `u8[][>..]` locals `["x"]`, `["y"]` and
  `defer { for &s in a { s[0] = 'z'; } }`: prints `z`; due `x`.
* `struct W { ws: u8[][>..] }` locals, the defer writing through `a.ws`:
  prints `z`; due `x`.
* `var a: S[>..] = [S { id: 1, xs: [1] }]; let c = copy(a);` then
  `for &s in a { s.xs[0] = 99; }`: `c`'s element prints `99`; due `1`.

A struct inside a struct is copied (`a.t.ys`, printed `1`), and fixed
arrays cannot hold arrays, so these are the forms left. No acceptance
case pins any of them; each needs an `ok` case with the output above
marked due. Candidate fix: copy element storages recursively in
`copy_arrays` (each element's arrays, at any depth), owned by the copy.
