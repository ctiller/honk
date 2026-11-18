# Whether an atomic add or a limited or relative local's initializer may end a Check handler's region

`honki/check/dpoints.honk` makes a point where a region whose Check or
Abort handler unwinds may end only of what
`docs/design/language/09.3-runtime-checks.md`, §6.2 and §6.3 say may
perform Check. Two the spec does not settle, which the walk takes as no
point (as main's honki does):

* `add(v)` on a signed atomic (§11.1): §11.1 says what it returns, not
  whether it wraps or performs `Check::overflow` as signed `+` does
  (§6.2).
* a local declared with a value of a limited-array type (`var xs: i64[..]
  = ys;`) or of a relative-reference type: §9.3 names a "whole
  assignment exceeding `.cap`" and a relative reference's offset "at
  store"; whether a declaration's initialization (§4.2 construction) is
  such a store is unstated.

Evidence: with `let y: i64;` and `y = 1; hits.add(1); return;` (or
`var xs: i64[..] = ys;`) in such a region and `y = 2` after it, honki
accepts; if either may check, y is assigned twice.

Fix: state in §11.1 whether atomic `add` wraps, and in §4.2 or §9.3
whether initializing a limited or relative local checks; then a point
in `dpoints.honk` where it does, with a case.
