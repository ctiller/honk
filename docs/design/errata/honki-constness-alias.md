# honki misses a write through a view of a T& parameter

Writing through a read-only argument for a `T&` parameter is an error
(language §9.5). `honki` follows `let r .= p`, but not `let r = &p`, a
nested function's rebinding, or a returned reference. With
`struct P { x: i64 }` and `fn f(q: const P&) { setx(q); }`, each of these
makes `honki run` print 3, where `honk0` and `honkc` reject it at the write
(3:30, 3:39 and 4:34):

- `fn setx(p: P&) { let r = &p; r.x = 3; }`
- `fn setx(p: P&) { fn w() { let r .= p; r.x = 3; } w(); }`
- `fn setx(p: P&) { let r .= id(p); r.x = 3; }`, with
  `fn id(p: P&) -> P& { return p; }`

With `f(q: P&)`, all three print 3. Fix: carry read-only views through
`&`, captures and returned references.
