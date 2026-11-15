# honki misses a write through a nested function's result derived from its capture

Writing through a read-only argument for a `T&` parameter is an error
(language §9.5). With `struct P { x: i64 }`,
`fn id(p: P&) -> P& { return p; }` and `fn f(q: const P&) { setx(q); }`,
`honki run` prints 3 for each of these `setx(p: P&)` bodies, where `honk0`
and `honkc` reject at the write:

- `fn g() -> P& { return id(p); } let r .= g(); r.x = 3;`, or `g().x = 3;`,
  or `bump(g());` with `fn bump(p: P&) { p.x = 3; }`
- `fn g() -> P& { let t .= p; return t; } let r .= g(); r.x = 3;`

`return p;` and a tail `p` are caught. Fix: carry a capture's read-only
view through whatever the nested function returns, not only the capture
itself.
