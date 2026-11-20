# honki misses a parameter-to-parameter rebinding reached through a function value or a nested call

`docs/design/language/09.2-roots-and-depth-check.md` (rebinding: only
within the same root or to a root at the same scope depth). With
`fn keep(h: H[>..]&, a: N&, b: N&) { var r: N& = a; r .= b; h.push(H {
r: r }); }`, honki rejects a direct call giving `a` and `b` storage of
different depths, at keep's `.=` ("re-binding r with a reference rooted
at a different scope depth"), but accepts the same call made:

* through a function value: `fn via<{F}>(h: H[>..]&, x: N&) { var y = N
  { v: 42 }; F(h, x, y); }` called as `via(hs, x, keep)`;
* from a nested function in an inner block: `{ var y = N { v: 42 }; fn
  go() { keep(hs, x, y); } go(); }`, `x` outside the block; `honki run`
  then prints `hs[0].r.v` after `y`'s block ends: `42`.

`honki/check/indexing.honk` (`rebind_requirements`) judges the calls
recorded in `ixcall` only, not those in `fvcall`; and inside `go` the
captured `x` and `y` are both rooted at depth 0 (`honki/check/roots.honk`,
`owner`), so the call there looks like one of equal depths. See also
`honki-rebind-depth-forwarded-params.md`.

Fix: judge the requirement at function-value calls and at a nested
function's calls with its captured variables' depths, with a rejection
case for each program.
