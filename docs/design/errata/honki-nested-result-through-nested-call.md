# honki misses a write through a nested function's result reached through another nested function

With `struct P { x: i64 }`, `fn id(p: P&) -> P& { return p; }`,
`fn bump(p: P&) { p.x = 3; }` and `fn f(q: const P&) { setx(q); }`,
`honki run` prints 3 for each of these `setx(p: P&)` bodies, where `honk0`
and `honkc` reject at the write (language §7.5, §9.5):

- `fn g() -> P& { fn h() -> P& { return p; } return h(); } g().x = 3;`
- `fn g() -> P& { return id(p); } fn k() -> P& { return g(); } k().x = 3;`
- `fn g() -> P& { fn h() -> P& { return id(p); } return id(h()); } bump(g());`

Fix: a nested function's result derived from another nested function's
call stands for what that call's result stands for.
