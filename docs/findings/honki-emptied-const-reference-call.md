# `honki` misjudges holder emptying across `const` and capability-performing calls

Language §5.1 (`docs/design/language/05.1-grow-only-arrays.md`, Emptied holders
and liveness) and §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`)
leave an emptied holder intact across a call when every reference or slice
reaching the holder's storage (passed directly, in a passed value, or inside any
copyable sub-aggregate or copyable array/slice element reachable through passed
references, optionals, or slices, §3.8, §9.5, even beneath a non-copyable
`const` outer pointee) has right `read` (`const T&` / `const T[:]`, never `const
append`), and void emptying when a call performs a capability (directly or via a
callee's unhandled row) resolved to an inline `with Cap { ... }` capturing the
holder/array or `with H(args...)` reaching the holder's storage with right `!=
read`.

Currently `honki` (`honki/check/heldfield.honk`) rejects `w.path.clear()` after
`rd(w)` (`fn rd(w: const Walk&)`) when `w` is an `excl Walk&` parameter, accepts
`const Wrap&` / `const Outer&` / `const Wrap[:]` where copying recovers writable
`Walk&`, and only checks direct `R_PERFORM` in `store_call` (accepting a callee
`rearm(...) / { Put }` whose `with` handler stores a dying reference into an
emptied holder or re-views a cleared array, causing `honki: stuck` on return).
Update `honki` and add acceptance cases for all forms.
