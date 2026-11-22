# honki names the wrong live holder in five shrink diagnostics

`docs/design/07.2-diagnostics.md` specifies that when several holders are live
at a shrink (language §5.1), the diagnostic names the holder whose next use
comes first after the shrink, and a variable that a live reference refers to
is live through that reference.

`honki` currently names a different live holder in five cases:
* `tests/errors_tc/shrink_holder_slot_loop.honk` (expects `rr`; honki names `r1`)
* `tests/errors_tc/shrink_lit_var_copy_loop.honk` (expects `s`; honki names `h`)
* `tests/errors_tc/growshrink_slot_deref_for.honk` (expects `x`; honki names `r`)
* `tests/errors_tc/shrink_result_copy_own_store.honk` (expects `h`; honki names `hs`)
* `tests/errors_tc/shrink_slice_ref_byteview_param.honk` (expects `s`; honki names `r`)

Fix `honki`'s shrink diagnostic selection to pick the holder whose next use
comes first after the shrink.
