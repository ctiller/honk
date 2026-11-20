# honki does not define generic capability members

`docs/design/03-effects-and-lowering.md` (§3.1): "A handler member may
restate its member's generics". `tests/coverage/eff_member_generic_function_value.honk`
declares a generic member and passes it as a function value.

`honki check` reports "honki does not define this yet: a generic member"
at 20:5 (`honki/check/capdecl.honk`), which implements only members typed
by their position.

A handler member's body is checked by `check_member_body`
(`honki/check/effects.honk`) for its handler or `with`, not per call, and
`run_member` (`honki/run/effects.honk`) takes no function-value binding
from the call.

Fix: instantiate a generic member per call (and per function value), as a
generic function is: each handler member that may serve the call checked
and run with the call's bindings.
