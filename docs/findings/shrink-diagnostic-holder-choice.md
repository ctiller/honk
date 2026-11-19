# Which live holder a shrink's diagnostic names is not specified

`docs/design/language/05.1-grow-only-arrays.md` (§5.1 rules 3 and 4,
liveness) makes a shrink an error when any live variable may refer into
the array, and `docs/design/07.2-diagnostics.md` fixes the first error's
message, but neither says which variable the message names when several
are live. Five cases name one honki also finds live, and honki names
another:

* `tests/errors_tc/shrink_holder_slot_loop.honk` expects `rr`; honki names
  `r1`, declared outside the loop and named in it (`rr = r1`).
* `tests/errors_tc/shrink_lit_var_copy_loop.honk` expects `s`; honki names
  `h`, declared outside the loop and named in it (`h.s = out[..]`).
* `tests/errors_tc/growshrink_slot_deref_for.honk` expects `x`; honki names
  `r`, the reference the `for &x in r` loop's sequence reads (§6.5).
* `tests/errors_tc/shrink_result_copy_own_store.honk` expects `h`; honki
  names the parameter `hs`, whose caller's storage `first` stored a view
  into.
* `tests/errors_tc/shrink_slice_ref_byteview_param.honk` expects `s`, not
  named after `let r = &s;`; honki names `r`, an argument of the call.

Candidate rules: the holder whose next use comes first after the shrink
(fits the first four); the holder declared first; or messages that do not
name one holder. `shrink_slice_ref_byteview_param` also needs §5.1 to say
whether a variable a live reference refers to is itself live.
