# honki roots a narrowed optional `var` at its own slot

`stdlib/json/tree.honk`'s `member` (`var c = n.first; while c { if
c.key == key { return c; } c .= c.next; } return null;`, `n: Node?`)
returns links read out of the caller's document. Language §3.8
(`docs/design/language/03.8-references.md`: within the guarded scope
"the optional narrows to a transparent `T&`") and §9.2 Return
(`docs/design/language/09.2-roots-and-depth-check.md`) root that value
in what `c` names. `honki check` rejects it at 156:34, "returning a
reference rooted in c, which dies with this function", behind the error
`docs/findings/honki-narrowed-optional-return-root-masked.md` names, for
`tests/stdlib/stdlib_json.honk`, `tests/lifetimes/nested_rebind_loop.honk`
and `tests/threads/thread_static_views.honk`.

`honki/check/roots.honk` (`owner`) roots a narrowed optional at what it
names only for a `let` read out of a parameter's or a reference local's
storage whose slot no `&`, argument, receiver or `let .=` reaches
(`honki/check/optional.honk` `let_names`). A `var` keeps its own slot:
its recorded root misses rebindings, so rooting at it accepts, with
`fn m(n: Node&) -> Node&` and `var loc` local, `var c: Node? = n; var i
= 0; while i < 2 { if c { if i == 1 { return c; } } c .= loc; i += 1; }`
(a run then gets stuck), and slot references (`set(c, loc)` with `p:
Node?&`) are not on its record.

Fix: record every root a `var` optional's bindings give, loops'
earlier iterations included (§9.2 Rebinding and loops), and take that.
