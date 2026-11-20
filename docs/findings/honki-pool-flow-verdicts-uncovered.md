# Pool links through a var reference judged by flow: verdicts no case pins

`honki/check/poolflow.honk` rejects a link into a pool made through a
`var` reference that the bindings reaching it may point into another
pool (language §3.9, `docs/design/language/03.9-relative-references.md`;
§9.2 rebinding and loops). The nine cases it fixes in
`tests/errors_tc/` reach the link through a loop's back edge, a nested
function or block, or a recursive cycle. With `capability Pools { fn
cells() -> append Cell<Pools>[>..]&; fn spare() -> ... }` and `struct
Cell<G: Pools> { key: i64, next: Cell<G>&<u16 in G.cells>? }`, honki
now also rejects, at `v` in `Pools::cells().push(Cell<Pools> { key: 2,
next: v });`, "a relative reference in Pools.cells must point into
Pools.cells", where main accepts, when before the push comes:

* `var v: Cell<Pools>&? = &Pools::spare()[0];` (no rebinding);
* `if args.len > 3 { v .= &Pools::spare()[0]; }`;
* `var v: Cell<Pools>&? = pick<Pools>(true, Pools::spare()[0]);`
  (`pick` returns its reference parameter or null);
* a call of `fn bind() { v .= &Pools::spare()[0]; }` (no loop);
* the push in a `while` loop whose body goes on to `if i == 1 { v .=
  &Pools::spare()[0]; }` (a later pass reads it).

Each needs a reject case. These stay accepted, as on main, and need an
ok case: a rebinding to `spare` after the last link; a pass of a loop
binding `v` into `cells` before its link; a nested function reading
`v` called only before the rebinding; one rebinding `v` into `cells`.

No class is given (the link accepted, as on main) to a value read
through a `let` reference, out of a local array, from a `var` no link
reads, by a method or a function value, or returned through a block
literal, nor to a `var`
also taken `&v`, lent exclusively, assigned with `=`, or named by an
inline handler's member.
