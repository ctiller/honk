# Parameter defaults are checked against the callee's effect row

`docs/design/language/07.1-declarations-and-generics.md` requires a
parameter default's effects only at calls omitting that argument.
Declaration-site typechecking does not add them to the callee's row.

`tests/effects/param_default_effect_at_call_ok.honk` gives `take` an empty
row, supplies an explicit value in a pure caller, and handles Value at an
omitted-argument caller. It should print `9 7 1`, but the reference checker
rejects Value::get in take's declaration as unhandled. The missing-effect neighbor requires its error at the omitted call, but the
same premature error masks it. The mistyped-default neighbor preserves
declaration-site typechecking and already passes the reference checker.

Check default types in `honki/check/call.honk` without imposing the
callee's row on their effects, and discharge effects in the omitted call's
context. Preserve type errors for unused non-generic defaults.
