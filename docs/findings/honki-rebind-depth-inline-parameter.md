# honki judges a parameter-to-local rebinding in a callee but not inline

`docs/design/language/09.2-roots-and-depth-check.md` (rebinding: only
within the same root or to a root at the same scope depth): a reference
first bound to a parameter's storage, rebound to a local of the same
function, moves to a deeper root. `tests/errors_tc/spec_depth_rebind.honk`'s
comment says the same of `inner`.

Evidence: `honki check` accepts

```honk
struct N { v: i64 }
fn mid(a: N&) { var y = N { v: 2 }; var r: N& = a; r .= y; }
```

(called as `mid(x)`), but rejects the same `.=` moved into a callee,
`fn keep(a: N&, b: N&) { var r: N& = a; r .= b; }` with `mid` calling
`keep(a, y)`, at keep's `.=` ("re-binding r with a reference rooted at a
different scope depth"). `honki/check/rebind.honk` (`depth_rebind`)
skips a first root at depth 0, a parameter's.

Fix: judge a rebinding from a parameter's root to a local's as one to a
deeper root, with the inline program as a rejection case.
