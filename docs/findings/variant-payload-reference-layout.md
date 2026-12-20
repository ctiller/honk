# Which layout a reference to a variant names is not stated

`docs/design/language/03.5-algebraic-data-types.md` §3.5 says a bare `pad`
in a variable-mode variant payload inserts nothing. A variant value of its
own (`let own = P.A { … }`) is of fixed class, where
`docs/design/language/03.2-structs.md` §3.2 makes a bare `pad` align the
next field. `docs/design/language/13-c-representation.md` §13.2 gives the
layouts of an ADT's tag and payload, not of a variant on its own beyond the
empty one. A reference to either has the one type `P.A&`:

```honk
enum P { A { x: u8, pad, y: i64 }, C }
let own = P.A { x: 1, y: 2 };   // y at offset 8
var r: P.A& = own;
match j { A & a => r .= a, … }  // j: P.. — y at offset 1
```

Question: which layout does `P.A&` name?

honki accepts all of the programs below. Until this is settled honkc gives
each value its own layout, and compiles a function once for each layout its
`P.A&` parameters are given, so `fn get(a: P.A&) -> i64 { return a.y; }`
takes both. Where the layouts differ it rejects a reference to a
variable-mode payload, as not supported yet, wherever else a written
`P.A&` takes one:

* a local or a field: `r .= a` above;
* a declared result: `fn back(a: P.A&) -> P.A& { return a; }`, called with
  `a`;
* a block's written parameter: `app(a) { q: P.A& => q.y }`, where
  `fn app<{F}>(a: P.A&) -> i64 { return F(a); }`.
