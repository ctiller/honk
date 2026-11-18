# honki judges nested installations by text order, not liveness

`docs/design/03.7-capability-instances.md` makes installing a nested
handler for a capability an error while a value naming its outer pool is
live. `pool_nest_judge` in `honki/check/poolregion.honk` instead looks for
a use of the local textually after the nested `with`. With `capability
Pool { fn nodes() -> append i32[>..]&; }`, `handler Arena(nodes: append
i32[>..]&) for Pool`, and `i = 2 as (u32 in Pool.nodes)` under an outer
`with Arena(a)`:

* `fn show() / { Pool, Stdio } { print(f"{Pool::nodes()[i]}"); }` before
  `with Arena(b) { show(); }` is accepted and fails at run time with
  `index 2 out of bounds (length 1)`;
* a `for` loop reading `Pool::nodes()[i]` before a nested `with` in its
  body is accepted, though `i` is live across it;
* `var i`, assigned anew after the nested `with` before its next read,
  is rejected, though dead across it.

Fix: judge liveness at the nested `with` (back edges and calls of
nested functions capturing the local included).
