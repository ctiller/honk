# honki copies a fixed array of self-relative links by assignment

`docs/design/language/03.9-relative-references.md` (§3.9): values holding
self-relative references cannot be copied ("Assignment from an lvalue").
With `struct Cell { k: u16, kids: (Cell&<u16>?)[1] }`, `c` a pool element
and `var l: (Cell&<u16>?)[..] = [..4]`, `l = c.kids;` is rejected by honk0
at 7:9 ("copying a value of type Cell&<u16>?[..], which contains
self-relative references, ..."); `honki run` (main's too) prints `1`.

`honki/check/array.honk` (`no_implicit_copy`) judges the copy with
`no_rel_copy` at the destination's type, here a non-limited array, which
holds no link inline, and `copied_in` waives the rest for a fixed array
source; a limited array source is judged at its own type
(`tests/errors_tc/limited_links_assign_copy.honk`).

Fix: judge a fixed array of links copied out of storage as a copy of
self-relative references, as for a limited one.
