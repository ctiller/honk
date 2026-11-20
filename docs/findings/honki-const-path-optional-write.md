# honki lets an optional reference read through a `const` path be written

`docs/design/language/09.5-writability.md` (§9.5): `const` is transitive,
a reference "read through a `const` path (`const T`, `const T&`, `const
T[:]` ...) is read-only", an unannotated variable "inherits `const` when
initialized from a read-only expression", and an annotated variable
accepts a read-only reference "only if the slot's declared type is
`const`". A `T?` narrows to a transparent `T&` (§3.8). With `struct R {
n: i64 }`, `struct Box { r: R&? }` and, at top level,

```honk
fn poke(b: const Box&) { let c = b.r; if c { c.n = 7; } }
```

a `program main` (importing `os`, declaring `Stdio` and `Foreign`)
running `var x = R { n: 1 }; let bx = Box { r: &x }; poke(bx);
print(f"{x.n}");` is accepted by `honki run`, which prints `7`. Also
accepted, each writing what the path reaches: `let c: R&? = b.r;` in
`poke`; `let bx: const Box = ..; let c = bx.r; if c { c.n = 7; }` in
`main`; and, with `struct N { v: i64, next: N&? }`, `fn poke(ns: const
N[>..]&) { let c = ns[1].next; if c { c.v = 5; } }` given
`nodes[1].next .= &other`. The reference forms are rejected: `let c .=
b.r;` (with `r: R&` or `r: R&?`) then the write gives "cannot assign
through this path (const, or a read-only instantiation, §9.5)", and `let
c: N& = ns[0];` gives "storing a read-only reference of type const N& in
a slot of type N&".

Fix: give a by-value optional `let` loaded through a `const` path the
path's read-only constness (rejecting the write), and reject a
non-`const` annotated `R&?` slot given one; then a reject case for each
form above and an ok case that only reads through it.
