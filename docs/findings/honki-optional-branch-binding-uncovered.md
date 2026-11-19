# Optional reference bindings whose verdicts no case pins

`honki/check/kwblock.honk` (`opt_branches`) binds an `if`'s storage
branches by reference at an optional destination
(`docs/design/language/04.1-values-and-passing.md`, §4.1: "each branch
binds by reference instead"), and `honki/check/stmt.honk` roots an
optional `let`/`var` given storage at that storage. Only
`tests/errors_tc/inpool_merged_null_other_pool.honk` pins either. With
`struct C { k: i64 }`, `var s: C[>..]` and `var x: C[>..<]`, one element
each, and `c` a condition, `honki` gives, each needing a case:

* ok, was rejected at the `if` (a type mismatch): `let m: C&? = if c { null }
  else { s[0] }; if m { m.k = 7; }` (then `s[0].k` is 7); also `{ s[1] }
  else { s[0] }`, a `const C&?`, a `(C&?)[2]` element, an argument to
  `fn g(r: C&?)`;
* ok, was "stuck" at run: `let m: C&? = if c { s[0] } else { null }`;
* reject, was "stuck": `fn f(c: bool) -> C&? { var y = C { k: 3 }; if c
  { y } else { null } }`, "returning a reference rooted in y, which dies
  with this function" (§9.2);
* reject at `x.clear()`, "cannot clear x while m ... may refer into x"
  (§5.2), each accepted before (the run printing 1):
  `let m: C&? = x[0]; x.clear(); if m { .. }`, the same with `var`, with
  `let o: C&? = m;` using `o`, and with `let o: C&? = if c { &s[0] } else
  { m };` using `o`.
* reject, "storing a read-only reference of type const C& in a slot of
  type C?", at the branch: read-only storage (`t[0]` of `let t: const
  C[2]`, `s[0]` of `s: const C[:]`) as such a branch, at a `C&?` `let`,
  `var`, assignment or argument (even to `fn gr(r: C&?)` that only reads,
  where `gr(t[0])` is accepted), and in an `else if`; main rejected these
  with a type mismatch, except `if c { t[0] } else { null }`, which it ran.
