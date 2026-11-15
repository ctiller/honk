# honki adapts a named constant operand without checking its value fits

Language §3.1 adapts an untyped named constant in an operand "as a literal
does", which includes checking that its value fits. In
`honki/check/operators.honk` `check_binary`, it adapts to the other
operand's type unchecked: with `x: u8` and `let Z = 300;`, `x / Z` runs
(prints 0), `x % Z` prints 3 and `x + Z` prints 47, where `x / 300`,
`x % 300` and `x + 300` are rejected with "constant 300 does not fit u8",
as `honk0` and `honkc` reject both forms. Fix: check the named constant's
value against the type, as for a literal.
