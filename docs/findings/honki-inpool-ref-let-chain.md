# honki does not follow a reference `let` when judging a pool-relative store

`docs/design/language/03.9-relative-references.md`: a reference stored in an
`in pool` link must point into that pool. honki accepts
`let r1: Cell<Pool>& = Pool::spare()[0]; let r2: Cell<Pool>&? = r1;`
then `Pool::cells().push(Cell<Pool> { key: 2, next: r2 })`; honk0 rejects it.
`honki/check/inpool.honk`'s `pool_of` stops at a `let` whose scope `is_ref`.
