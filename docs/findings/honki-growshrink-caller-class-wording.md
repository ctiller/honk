# honki words a grow-shrink store through a parameter without its callers' classes

`tests/errors_tc/growshrink_reach_*.honk` expect "storing a reference that
may point into a grow-shrink array reached through the caller's storage
behind t" where a caller's holder (`tops`) holds Tops for two arrays, and
`tests/errors_tc/growshrink_exact_byteview_call.honk` (passing) expects
"storing a reference into t" where it holds one: the wording follows §9.5
read-back rule 3's caller precision
(`docs/design/language/09.5-writability.md`). `honki/check/gsstore.honk`
judges each body once, whatever calls it, so it always says "into t" at
the right position:

* `growshrink_reach_byteview`, `_byteview_branch`, `_byteview_call`,
  `_byteview_slot`, `_gs_container`, `_holder_param`, `_ref_param`
* `growshrink_exact_byteview_branch` ("..., as t may")

Related cases honki accepts, where the view comes through a parameter's
slot or a slice's storage and only the callers show a grow-shrink array:
`tests/errors_tc/slice_view_elem_reach.honk`,
`tests/errors_tc/slice_view_gselems.honk`.

Fix: defer a body's grow-shrink store through a parameter to its calls
(as `taint` in `honki/check/storesum.honk` does for parameters given a
grow-shrink view), choosing the wording from whether every call's
argument names the array exactly; stores of values derived from the
parameter (`p[..][0]`, `p[0].a`) need the same marking.
