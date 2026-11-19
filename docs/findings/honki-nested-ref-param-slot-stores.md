# honki reports a nested function's own shrink through its reference parameter at the call

Language §3.8 (`docs/design/language/03.8-references.md`: assigning
through a reference assigns what it names), §7.5 and §5.1 rule 4 make a
nested function's store through its reference parameter a store into
the caller's slot it names, live inside the function while it runs. Two
reject cases expect the shrink reported inside the nested function:

* `tests/errors_tc/slice_ref_store_captured_later.honk`: nested
  `set(p: u8[:]&)` assigns `p = g[..]`, then clears `g` while `t` (one
  slot `p` may name) is printed; expected at `g.clear()` (25:9).
* `slice_ref_store_captured_parent.honk`: `inner()`, nested in nested
  `f(p: u8[:]&)`, assigns `p = b[..]`; `f` then clears `b` and prints
  `s`, the slot `p` names; expected at `b.clear()` (23:9).

honki rejects each at the call instead ("cannot call set: it shrinks g
while p is still used", 29:5; "cannot call f: it shrinks b while p is
still used", 27:5). The cases say the error is the nested function's
("set's own, not either call's"). Fix: judge the nested body's shrink
against what its own store through the parameter put there, before the
callers' calls are judged.
