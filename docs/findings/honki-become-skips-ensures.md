# Tail calls in honki skip `ensures` contracts and return refinements

`docs/design/language/07.12-tail-calls.md` defines `become call(args)` as transferring control to the target call, with the enclosing function's return contracts still governing what the call returns.

In `honki/run/call.honk` (line 568), `eval` returns early as soon as `becomes(body)` holds:

```honk
if (body.k != OUT_NORMAL && body.k != OUT_RETURN) || becomes(body) { return body; }
```

This bypasses return type conversion checking (`convert`), limited-array length checks (`len_fits`), refinement predicates (lines 578-588), `Proof` obligation recording (lines 590-596), and the postcondition loop over `ensures` contracts (lines 598-605).

Fix: evaluate or discharge return refinements and `ensures` contracts using the tail-call's return value (or trampoline return state) rather than returning early on `becomes(body)` before lines 578-605.
