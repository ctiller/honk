# `honki`'s sole-binding test searches unsorted tokens

`sole_local` in `honki/check/ownlocal.honk` finds a function's first token
by a binary search of `Ast.toks` on source offset. `Ast.toks` is not
sorted: the tokens of each hole of an interpolated literal follow their
file's (`parse_fstr_hole` in `honki/syntax/parse_primary.honk`). Where
hole tokens lie in the search's way it ends past the function, the scan
after it reads no token, and `sole_local` answers true for a local whose
name the function binds again.

Evidence: the same search in `rebinds_null` makes `honki` accept a
rebinding it should reject
(`docs/findings/honki-narrowing-rebinds-by-token.md`), and `sole_token` in
`honki/check/holdlocal.honk` lexes a declaration again for this reason. No
program whose verdict `sole_local`'s wrong answer changes has been found,
so there is no case yet.

Fix: find the function's tokens run by run, or judge its nodes, with a
case that fails without it.
