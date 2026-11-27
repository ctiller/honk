# `honki` accepts moving a linear target while an in-flight borrow is live

Language §9.8 (`docs/design/language/09.8-linear-resources.md`) specifies that
any already-evaluated in-flight subexpression carrying a borrow (call receiver,
reference/slice argument, value argument holding a reference/slice, or earlier
aggregate initializer, §2.5) is an un-redirectable borrow live until the
enclosing call or construction completes, so moving or discharging its target
in a later subexpression (`f2(r, mv())`, `f2(View { r: &t }, mv())`, `View { r:
&t, x: mv() }`) is a compile error.

Currently `honki/check/tbwalk.honk` accepts `f2(r, mv())` and reads stale
storage at run time. Reject in-flight borrow invalidation in `honki` and add
reject cases under `tests/resources/`.
