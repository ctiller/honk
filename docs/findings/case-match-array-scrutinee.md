# tcc_cycle_result_scrutinee matches on an array, which §8.1 does not define

`tests/coverage/tcc_cycle_result_scrutinee.honk` expects the §7.8
rejection for `match f(n - 1) { _ => {} }` with `f` returning
`i64[>..]`. `docs/design/language/08-adts-in-use.md` §8.1 defines a match
"Over ADTs" and "Over integers" only, and says nothing of a match over an
array. `honki check` rejects at the case's position (16:11) with "cannot
match on a value of type i64[>..]" (`honki/check/patterns.honk`,
`check_match`), so the case cannot pass on its message.

A variable-mode ADT scrutinee keeps the case's point (a non-fixed call
result held as a `match` header temporary, §7.8, §3.5). With
`enum E { A { s: u8[] }, B }`, `fn f(n: i64) -> E..` and
`match f(n - 1) { _ => {} }` in `f`, `honki check` exits 0:
`honki/check/cycles.honk` (`nf_class`, via `non_fixed` in
`honki/check/array.honk`) does not count `E..` as non-fixed, though §3.5
gives variable mode the variable class.

Options: rewrite the case over a variable-mode ADT result (and count
`E..` as non-fixed in `cycles.honk`); or state in §8.1 that a match with
only a `_` arm is allowed over any type.
