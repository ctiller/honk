# Match slice-join verdicts no acceptance case pins

`honki/check/patterns.honk` (arms_slice_join) joins a match's arms as the
slice wanted where every arm is a fixed array of its element type naming
storage and no arm has a by-value binder, viewing the selected array as
an if's branches do (`docs/design/language/06.4-control-expressions.md`
§6.4 rule 7, §9.5). These verdicts follow that text; no case in `tests/`
pins them, and each needs an acceptance case:

* `fn pick(k: i64, a: i64[2]&, b: i64[3]&) -> i64[:] { return match k { 0 => a, _ => b }; }`
  is accepted (it was "returning a reference into a temporary"); a write
  through its result reaches the caller's array, as with an if.
* `bump(match k { 0 => a, _ => b })` with `fn bump(s: i64[:]) { s[0] += 100; }`
  is accepted and writes `a` or `b` (it was rejected as a read-only path).
* `let t: i64[:] = match k { 0 => a, _ => b }; a[0] = 50; print(t[0])`
  prints 50 when `a` is selected (it printed the copy's 1).
* The same match returned from a function whose `a` and `b` are locals
  is still rejected at the return, now naming `a`.

Arms that build an array (`_ => [7, 8, 9]`), have a by-value binder, or
are limited arrays still join as main's honki joins them: an owned copy.
Whether rule 7 makes such an arm a view of a temporary (an if's literal
branch is rejected so) is left as it was.
