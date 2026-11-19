# honki roots a returned narrowed optional local at its own slot

`stdlib/json/tree.honk`'s `member` (`var c = n.first; while c { if
c.key == key { return c; } c .= c.next; } return null;`, `n: Node?`)
returns links read out of the caller's document. Language §3.8
(`docs/design/language/03.8-references.md`: within the guarded scope
"the optional narrows to a transparent `T&`") and §9.2 Return
(`docs/design/language/09.2-roots-and-depth-check.md`) root that value
in what `c` names, the caller's storage. `honki check` rejects it at
156:34, "returning a reference rooted in c, which dies with this
function", which fails `tests/stdlib/stdlib_json.honk`,
`tests/lifetimes/nested_rebind_loop.honk` and
`tests/threads/thread_static_views.honk` there.

`honki/check/call.honk` (`want_ref`, through `narrowed_owner`) takes
the deeper of what the narrowed local names and its own slot, and
`honki/check/carried.honk` (`ref_ret_root`) its slot, so `fn f(p: i64&)
-> i64& { var r: i64&? = p; guard r else { return p; } return r; }` is
rejected too (1:70, "rooted in r").
Taking `root()` instead is unsound: an optional whose initializer names
a local (`var loc = Node { key: 5, next: null }; var c: Node? = loc;
if c { return c; }` in `fn m(n: Node&) -> Node?`) is rooted by its
declaration (`honki/check/stmt.honk`) at the initializer's value root,
not at `loc`; a build taking `root()` accepted it, and its run got
stuck. `honki check` rejects it now, as it should.

honki rejects `tests/errors_tc/shrink_class_read_self.honk`,
`shrink_class_read_var.honk` and `shrink_class_copy_rebind.honk` with this
error at their `return` (18:9, 20:9, 22:9), not at the shrink each expects.

Fix: root a narrowed optional at the storage its bindings name (the
initializer's owner for a place, as `.=` records), then return that.
