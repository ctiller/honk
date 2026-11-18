# honki lays out no image of varint, relative, limited or variable data

`docs/design/language/13-c-representation.md` gives the C image of
every fixed and variable value, which `to_bytes`, `bytes_of` and
`from_bytes` (§12) expose. `honki/run/array.honk` (`cimage`) and
`honki/run/serial.honk` lay out only scalars, plain structs, fixed arrays
and fixed-mode enums; for the rest a run is "not defined by honki yet":
`tests/codegen/varint_elements.honk` (varint elements),
`tests/coverage/cga_bare_pad_relative.honk` (a relative reference),
`cga_from_bytes_variable_minimums.honk` (a variable-mode enum's array),
`tests/storage/serialize_image_checks.honk` and
`tests/coverage/cgn_pad_layouts_images.honk` (a varint field), and
`cgn_wide_tags_lengths.honk` (a limited array's length field).

Fix: lay out each of §13's forms (ULEB128 varints, a relative reference's
encoded offset, `T[]`'s and `T[..k]`'s length fields, a variable-mode
ADT's active payload), sharing the byte offsets
`honki-relative-store-width.md` needs, and decode them in `from_bytes`.
