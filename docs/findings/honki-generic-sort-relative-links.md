# honki rejects std's generic element moves of self-relative links

`tests/stdlib/stdlib_relative_elements.honk` has
`fn by_value_order(c: Cell&) { sort(c.links) { a, b => a.v < b.v }; ... }`
with `struct Cell { v: i64, links: (Cell&<u32>)[..8] }`: `stdlib/std/sort.honk`
moves the links through `T` locals and parameters. Language §3.9
(`docs/design/language/03.9-relative-references.md`): "Generic code
moving elements through type variables (`T`) operates on plain
references and re-encodes on writeback", and every link sort writes back
was read out of the same `c.links`, so each stays within its root.

`honki check` rejects the call (80:5): "a relative reference must point
within the same root as its location (§3.9); this reference is rooted
at v", `v` being the sort helpers' slice parameter. The writeback inside
the instance is judged against the parameter, with no call-site root
(§9.2: parameters inherit roots from each call site) to say that the
slice it reads and the one it writes are one storage. Neither sort nor
the parameter is needed: in a program of its own, `swap_at`, `reverse`
(`stdlib/std.honk`) and `sort` of `cells[0].links`, main's local `var
cells: Cell[>..]`, are each rejected at the call ("this reference is
rooted at xs", or "at v").

Fix: judge a relative writeback between two places reached from one
slice parameter as within that parameter's root, and between two
parameters as a requirement on the calls (as `honki/check/indexing.honk`
does for links between reference parameters).
