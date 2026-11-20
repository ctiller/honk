# honki misses a nested whole assignment reading the array through a captured reference

Language §4.4 (`docs/design/language/04.4-assignability.md`): a value
assigned to an array whole is built over its old contents, so nothing
may read or grow the array meanwhile; §9.6 and §7.5 make the nested
function's call an excl use of the array it assigns, and of what its
captured references name. honki accepts both reject cases:

* `tests/errors_tc/global_var_built_use.honk`: `fn fill() { spare =
  [Cell { v: peek() }]; }`, `peek` reading `gs[0]`, `gs: Cell[>..<]&`
  captured and retargeted to `spare` by `fn aim() { gs .= spare; }`
  between two calls of `fill`; the second call is expected rejected
  (27:5).
* `tests/errors_tc/global_var_grow_through.honk`: the same, `grow`
  pushing through `gs: append Cell[>..<]&` instead.

Retargeting `gs` in main (`gs .= spare;` in place of `aim()`) is
accepted too, so the miss is at `fill`'s call: what `gs` names there is
not judged against the whole assignment `fill` makes. So is a nested
shrink with `gs` used after the call, which needs a reject case: `fn
fill() { spare.clear(); }`, `gs .= spare; fill(); print(f"{gs[0].v}");`
(with `spare.clear();` written in main, honki rejects: "it borrows it
whole"); `nested_shrink` (`honki/check/nestsum.honk`) does not take a
reference to the whole array as a borrow, as `whole_borrows`
(`honki/check/shrinks.honk`) does for a direct shrink. Fix: at a call of
a nested function that assigns a captured array whole, count each
captured reference its callees read or grow through as a use of what
that reference names at the call.
