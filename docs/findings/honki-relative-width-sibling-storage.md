# honki skips the width check of a link into a sibling component

`docs/design/language/03.9-relative-references.md`: stores of a relative
reference are range-checked against its width (`Check::convert`).
`tests/storage/relative_elements_u8.honk` expects the second
`f.links.resize(113, f.nodes[0])` to abort (link 112 is 129 bytes past
node 0, beyond a `u8` offset); `honki run` prints `0` and exits 0. The
same holds for pushing that link 113 times (main's honki too).

`honki/run/layout.honk` (`rel_check`) measures only a link whose target
is in the same interpreter storage as its slot; `f.nodes` and `f.links`,
limited arrays, each have a storage of their own, so the distance through
their enclosing value `f` is never computed and the store passes.
Fix: measure both through the storage root they share (`f`'s layout),
or have `honki run` say it does not define such a store yet.
