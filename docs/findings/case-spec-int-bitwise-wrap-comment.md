# spec_int_bitwise says executable overflow wraps

`tests/proofs/spec_int_bitwise.honk`'s comment says `x + 1` would wrap to
`i64.min`; executable overflow performs `Check::overflow` (language §6.2).
Fix: say it traps.
