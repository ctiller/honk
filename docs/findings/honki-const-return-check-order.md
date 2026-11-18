# honki judges a write through a call's result before the callee's constness

`docs/design/language/09.5-writability.md` (§9.5): "Return constness
matches the returned expression (read-only if any return path is
read-only ...)"; `docs/design/language/07.1-declarations-and-generics.md`:
top-level declarations are order-independent.
`tests/errors_tc/return_const_cycle.honk` writes through `let x .= f()`
where `f`, in a recursive cycle, returns a read-only reference.

`honki check` exits 0 on it. `honki/check/places.honk` reads a callee's
read-only result (`ro_ret`) as bodies are checked, so a write through the
result of a callee whose body is checked later is not judged against it.

Fix: record such writes and judge them once every body's return
constness is known (with `judge_constness`).
