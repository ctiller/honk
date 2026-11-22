# honki emits secondary root errors for calls to callees whose bodies already failed

Tools §7.2 (`docs/design/07.2-diagnostics.md`) specifies that a call to a
callee whose body already has a compile error emits no secondary root error
(so the callee's real error is reported, matching `honk0` and `honkc`).

`honki/check/retroots.honk` currently reads a failed callee body's partial
return summary, so for a callee `pick(c)` with `if c.v == 1 { return c; }
let z: i64 = "bad"; return c;`, `honki` reports a root error at `kept.push(pick(mine))`
instead of `pick`'s type error. Fix `honki/check/retroots.honk` to suppress
root errors from failed callee bodies and add a reject case under
`tests/errors_tc/`.
