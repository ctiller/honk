# honki misses a write through a call result of a T& parameter

Writing through a read-only argument for a `T&` parameter is an error
(language §9.5). `honki` follows `let r .= p`, `&p`, a nested function's
rebinding and a direct `let r .= id(p)`, but not a call result used again
as an argument or an lvalue, nor a nested function's returned capture.
With `struct P { x: i64 }`, `fn id(p: P&) -> P& { return p; }` and
`fn f(q: const P&) { setx(q); }`, each of these in `setx(p: P&)` makes
`honki run` print 3, where `honk0` and `honkc` reject it at the write:

- `let r .= id(id(p)); r.x = 3;` (3:38)
- `id(p).x = 3;` (3:18)
- `bump(id(p));` with `fn bump(p: P&) { p.x = 3; }` (4:18)
- `fn g() -> P& { return p; } let r .= g(); r.x = 3;` (3:59)

With `f(q: P&)`, all three print 3. Fix: carry read-only views through
call results used as arguments or lvalues, and through a nested
function's returned capture.
