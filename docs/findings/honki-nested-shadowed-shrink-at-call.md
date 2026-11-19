# honki charges a nested function's shrink of its own name to the captured array

`docs/design/language/07.5-nested-functions.md` (lexical resolution) makes a
nested function's parameter or local hide an enclosing local of its name;
honki (`honki/check/storesum.honk`, `apply_nested`) still records the
shrink at a call from the enclosing function as one of the captured local.
In `outer` with `var buf: i64[>..] = [1, 2];`, each of these rejects
"cannot call step: it shrinks buf while r is still used" at `let z = ...`
after `let r .= buf[0];`, where honk0 and honkc run them:

* `fn step(n: i64, buf: excl i64[>..]&) -> i64 { buf.clear(); buf.push(n); return 0; }`, called `step(1, excl t)`;
* `fn step(n: i64) -> i64 { var buf: i64[>..] = [n]; buf.clear(); return 0; }`;
* `fn other() -> i64 { var buf: i64[>..] = [5, 6]; let r .= buf[0]; let z = step(); return r + z; }`, `step` clearing the captured `buf`.

Fix: resolve the shrunk name against the nested body's parameters and
earlier locals before charging it to a capture, and keep a caller's own
local apart from a capture of its name; add an ok case for each.
