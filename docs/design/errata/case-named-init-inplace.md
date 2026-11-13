# `named_init_inplace`'s reordered fields

`tests/codegen/named_init_inplace.honk` reorders two `u8[]` fields, which
language §4.2 now forbids.
