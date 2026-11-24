# honki and honk0 accept `Pool::cells().clear()` without `excl`

`docs/design/language/09.7-inferred-and-declared-rights.md` ("Returns")
specifies that a capability member's result cannot be `excl`, and
`docs/design/language/09.6-borrow-rights.md` (§9.6) / `05.1-grow-only-arrays.md`
(§5.1) require the `excl` right to shrink a `[>..]` array via `.clear()`.
Additionally, `docs/design/03.7-capability-instances.md` ("Indexed pools never
shrink") forbids `excl` or `excl(p)` from covering a pool named by a
pool-relative type (`Cell&<u32 in Pool.cells>`).

With `capability Pool { fn cells() -> Cell[>..]&; }` and
`handler Arena(var cells: Cell[>..]) for Pool { fn cells() -> Cell[>..]& { cells } }`,
both `honki check` and `honk0 check` accept `Pool::cells().clear();` with exit 0
(even though `let cells .= Pool::cells(); cells.clear();` is rejected with
`shrinking cells needs the excl right (§9.6)`).

Fix: enforce the §9.6/§9.7 `excl`-right requirement on direct calls of
shrinking methods on capability-member return values (`Pool::cells().clear()`),
and add a rejection case under `tests/errors_tc/`.
