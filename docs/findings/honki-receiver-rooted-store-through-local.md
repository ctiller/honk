# honki misses stores of receiver-rooted component references through a local

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`, Store)
and §3.4 (`docs/design/language/03.4-placement-rules.md`).

`honki/check/retroots.honk` (`call_roots`, `gives_storage`) rejects returning
a component-rooted reference from `slot_pool<i64>::alloc_ref` and directly
pushing `out.push(q.alloc_ref(5));`, but still wrongly accepts storing the
same reference through a local binding:

`var q = slot_pool<i64> {}; let r .= q.alloc_ref(5); out.push(r);`

(`honk0` and `honkc` reject at `r` in `out.push(r)`).

Fix: propagate component-rooted call-result provenance through local bindings
at `push`/store sites in `honki/check/`, and add a rejection case under
`tests/errors_tc/`.
