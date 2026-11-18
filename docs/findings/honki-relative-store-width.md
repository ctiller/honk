# honki does not range-check a relative reference's store

`docs/design/language/03.9-relative-references.md` range-checks each
store of a relative reference against its width, and an optional
self-relative one whose non-null target encodes as `0` performs
`Check::convert`; offsets are bytes of the C layout (§13). `honki/run/stmt.honk`
stores a relative reference as an absolute one and checks neither, so
`tests/effects/check_relative_offset_handled.honk` prints `99 0` for
`-6 -6`, and `tests/storage/reloff_u16.honk`, `inpool_u16.honk`,
`root_component_width.honk` and `tests/runtime/relative_optional_zero.honk`
run past the store their oracles end at.

Fix: give the run each cell's byte offset in its storage root
(`hchk::csize` and `pad_bytes` already lay out fixed values) and, at
each store into relative storage, encode the offset (self: target minus
field; `in pool`: target minus pool base, plus 1) and check it against
the width.
