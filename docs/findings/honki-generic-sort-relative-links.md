# honki rejects std's element moves of self-relative links, by four gaps

`tests/stdlib/stdlib_relative_elements.honk` stops at 95:5, `sort(cells[0].links)`:
"this reference is rooted at v". Language §3.9
(`docs/design/language/03.9-relative-references.md`): generic code moving
elements through `T` "operates on plain references and re-encodes on
writeback". The case needs four forms honki rejects, each in a program of its
own (`Cell { v: i64, links: (Cell&<u32>)[..8] }`, `cells: Cell[>..]`):

1. `fn f<T>(xs: T[:]) { let t: T = xs[1]; xs[0] .= t; }` on `cells[0].links`
   (so `swap_at`, `sort`): "rooted at xs"; `xs[0] .= xs[1]` is accepted.
   `rebind_slot` (`honki/check/rebind.honk`) roots the location at `owner` of
   `xs`, the slice variable, and `t` is rooted at what the call gives `xs`; an
   element of a slice lies in what the slice views. Lines 89, 91, 95.
2. `fn put(c: Cell&, d: Cell&) { c.links.push(d); }`: `put(cells[0],
   &cells[1])` is rejected, "a call of put gives this one a root that is not
   known exactly", and so is `put(cells[1..], cells[0])` with `c: Cell[:]`
   writing `c[0].links`; `put(cells[0], cells[1])` and `put(cells, cells[0])`
   are accepted. `exact_arg` (`honki/check/indexing.honk`) is false for `&x`
   and `x[a..]`, each one storage. Lines 103, 105, 107.
3. `b.idx[0] == b.idx[1]` with `idx: (i64&<u16>)[..8]`: "does not define this
   yet: == on a value of this type" (`honki/check/operators.honk`); §4.5
   compares references' pointees. Line 143 (`dedup`).
4. `let top = arr[0]; arr.pop(); print(f"{top.v}");` with `arr: (P&<u32 in
   Pool.pool>)[>..]`: "cannot pop arr while top is still used"; §3.9 roots a
   loaded `in pool` link exactly at the pool. With `arr: (P&)[>..]` it is
   accepted. Line 180 (`heap_pop`).

Fix: each as the cited text says; the case uses all four.
