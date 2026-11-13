# honki misses quantifiers under match and let

`honki/check/expr.honk`'s `quant_kind` doesn't look inside `match` or a
block's `let` initializer, so `runtime_check()` is accepted on
`requires match n { 0 => true, _ => exists b: u8, n == b }`, on
`requires { let ok = exists b: u8, n == b; ok }` and on an `assert` over a
`match` holding `forall`; honk0 and honkc reject all three (proofs §4.1).
