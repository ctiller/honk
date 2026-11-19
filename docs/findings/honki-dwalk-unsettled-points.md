# Which operations may end a Check handler's region is not settled for three kinds

`honki/check/dpoints.honk` makes a point where a region whose Check or
Abort handler unwinds may end only of what
`docs/design/language/09.3-runtime-checks.md`, §6.2 and §6.3 say may
perform Check. Three the spec does not settle:

* `add(v)` on a signed atomic (§11.1): §11.1 says what it returns, not
  whether it wraps or performs `Check::overflow` as signed `+` does
  (§6.2). Taken as no point, as main's honki does.
* a local declared with a value of a limited-array type (`var xs: i64[..]
  = ys;`) or of a relative-reference type: §9.3 names a "whole
  assignment exceeding `.cap`" and a relative reference's offset "at
  store"; whether a declaration's initialization (§4.2 construction) is
  such a store is unstated. Taken as no point, as main's honki does.
* a check that can be shown never to fail, such as `arr[1]` on a
  three-element array: effects §3.3 omits it "before code generation"
  where bounds-check elimination (§10.5) shows its precondition, but
  whether definite assignment (§4.4), a typing judgment, sees that
  omission is unstated. Taken as a point (so `y = 1; z = arr[1];
  return;` in such a region, then `y = 2`, is rejected).

Evidence: with `let y: i64;` and `y = 1; hits.add(1); return;` (or
`var xs: i64[..] = ys;`) in such a region and `y = 2` after it, honki
accepts; if either may check, y is assigned twice.

Fix: state in §11.1 whether atomic `add` wraps, in §4.2 or §9.3 whether
initializing a limited or relative local checks, and in §4.4 whether a
check §10.5 eliminates still ends such a region; then make
`dpoints.honk` follow, with a case for each.
