# honki accepts returning an optional into a dead local's storage

Language §9.2 Return (`docs/design/language/09.2-roots-and-depth-check.md`):
a returned reference's root must be visible to the caller. With `struct
Node { key: i64, next: Node? }`, `struct Nest { nodes: Node[..4] }` and
`fn pick(t: Nest&) -> Node&? { if t.nodes.len > 0 { return t.nodes[0]; }
return null; }`, `honki check` accepts each of these, which return a
reference into the local `b` or `loc`:

* `fn f() -> Node? { var b = Nest { nodes: [] }; b.nodes.push(Node { key:
  2, next: null }); return pick(b); }` (also via `let l = pick(b); return
  l;`); `honki run` prints the dead node's 2;
* `fn m() -> Node? { var loc = Node { key: 5, next: null }; var pr = Pair
  { a: loc, b: 1 }; return pr.a; }` with `struct Pair { a: Node?, b: i64
  }` (also via `let c = pr.a; return c;`); `honki run` gets stuck.

`honki/check/roots.honk` (`lent_place`) counts `b` as lent only to a
call whose result is a reference (`nref`), not an optional, so the
result takes `b`'s contents' root, static; why `pr.a` escapes is not
traced. Each program needs a reject case.

Fix: root an optional result like a reference one, and a literal's
optional field given storage at that storage.
