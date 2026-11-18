# honki takes a link into another root in a fixed array literal

`docs/design/language/03.9-relative-references.md` (§3.9): a self-relative
reference must point within the root of its location; honki, honk0 and
honkc reject `pool.push(Cell { k: 3, next: a })` with `a` an element of
another array ("a relative reference must point within the same root as
its location").

With `struct Cell { k: u16, kids: (Cell&<u16>?)[1] }`, `a` pushed into
`other` and `pool.push(Cell { k: 3, kids: [a] })`, `honki run` prints `3`
(main's honki too); honk0 rejects at the element (6:50).
`honki/check/literals.honk` judges link elements against the literal's
storage root only in a limited array's literal
(`tests/errors_tc/limited_link_literal_foreign.honk`), not in a fixed
array's.

Fix: judge each link element of a fixed array literal against the root
of the storage it is built in, as for a limited one.
