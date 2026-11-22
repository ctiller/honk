# honki leaves destructuring refutability rules unimplemented

Language §4.4 (`docs/design/language/04.4-assignability.md`) and §6.4
(`docs/design/language/06.4-control-expressions.md`) specify that variant
patterns (`E.V { ... }`, including nested inside another pattern) are allowed
only in `if let` or `guard let`, or where the value's static type is already
`E.V` (§8.2); an irrefutable pattern (one containing no variant pattern) in
`if let` or `guard let` is a compile error.

`honki/check/destructure.honk` currently reports these as not defined yet.
Implement them in `honki` (and verify `honk0`/`honkc`) and add cases.
