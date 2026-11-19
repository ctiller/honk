# Results rooted at a component an argument gives have no reject cases

`honki/check/retroots.honk` (`call_roots`, `gives_storage`) roots a
call's result at the root struct component of storage an argument or a
method call's receiver gives, where the callee's returns give that
component (`slot_pool`'s `alloc_ref`, `alloc_with`, whose returns give
`pool.items`), whatever the result's type. Before, honki accepted each
program below; it now rejects it where `honkc` does. Each reference
outlives the local owning its target, which
`docs/design/language/09.1-outlives-rule.md` forbids (§9.2 Return and
Store; §3.4: a component lives as long as its owner). No case under
`tests/` rejects any of them, so reverting the rooting passes the suite.

Each is one function: line 1 `import slot_pool;`, line 2 its header,
line 3 the local `var q = slot_pool<i64> {};`, then one statement a
line; `out: (i64&)[>..]&` is a parameter.

* `let r .= q.alloc_ref(5); return r;`: 5:5, returning a reference
  rooted in items
* `let r .= alloc_ref(q, 5); return r;`: 5:5, likewise
* `let r .= q.alloc_with() { 5 }; return r;`: 5:5, likewise
* `let r .= q.alloc_ref(5); let s .= r; return s;`: 6:5, likewise
* `out.push(q.alloc_ref(5));`: 4:14, storing a reference rooted at items

Still accepted, as on main (§9.2 Store): `let r .= q.alloc_ref(5);
out.push(r);` (`honk0` and `honkc` reject at 5:14), and, with
`q = slot_pool<const u8[:]> {}` and `out: (const u8[:]&)[>..]&`,
`out.push(q.alloc_ref("ab"));` (`honkc` rejects at 4:14).

Fix: a reject case for each program above, with its position and
message; for the last, honki's store check through `r` too.
