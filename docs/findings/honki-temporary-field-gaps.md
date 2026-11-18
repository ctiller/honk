# Temporary slice fields: `[]` and literals inside array literals

`honki/check/destroot.honk`'s `temp_field` judges only struct literals and
skips `[]`. Language §9.2 Temporaries and §4.2 Viewing make an array literal,
`[]` included (`f([])`), a temporary of its statement when viewed through a
field, but `honki` accepts `let h = H { s: [] };` and
`let hs = [H { s: [1, 2] }];` (`s: const i64[:]`); `honk0` rejects both
("rooted at <temporary>"). `arg_view_root` in `honki/check/storesum.honk`
already takes `[]` given for a slice parameter as a temporary.

Options: reject both, as the text reads; or say in §9.2 that an empty
literal viewed as a slice is static data, and reject only the second.
