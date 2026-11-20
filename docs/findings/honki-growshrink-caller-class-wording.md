# honki words a grow-shrink store through a parameter without its callers' classes

`tests/errors_tc/growshrink_reach_*.honk` expect "... reached through the
caller's storage behind t" where a caller's holder (`tops`) holds Tops
for two arrays; `growshrink_exact_byteview_call` (passing) expects
"storing a reference into t" where it holds one: §9.5 read-back rule 3's
caller precision (`docs/design/language/09.5-writability.md`), kept
"in non-recursive functions when the argument names an unaliased local
holder with a single recorded target root". `honki/check/gsstore.honk`
judges the body once and says "into t" at the right position for
`growshrink_reach_byteview`, `_byteview_branch`, `_byteview_call`,
`_byteview_slot`, `_gs_container`, `_holder_param`, `_ref_param` and
`growshrink_exact_byteview_branch` ("..., as t may"). Related accepts:
`slice_view_elem_reach`, `slice_view_gselems`.

The wording needs every call's arguments, which honki learns only by
checking later bodies, after the store's error. Two designs were
declined: holding the error and dropping later diagnostics (checking
went on past them and crashed); re-checking later bodies in rounds
without the store's error (they reached crashes main never reaches, and
a 24-deep call chain took ~400x longer).

Open, not picked:
* how honki may learn the calls without checking past an error: a
  summary per call recorded before the store, or wording that does not
  depend on later calls (a spec change). A pass over call sites before
  the bodies sees `excl tops[0]` but not what `tops` holds, a flow fact
  honki learns only by checking `main`;
* whether precision survives a recursive caller that forwards the
  parameter (rule 3 names only the function itself);
* `growshrink_reach_holder_param.honk`'s comment says that "called from
  main with tops[0], t's class holds the arrays themselves", which reads
  as "into t" for a direct call although `tops` there holds Tops for two
  arrays; its oracle or comment needs settling against rule 3.
