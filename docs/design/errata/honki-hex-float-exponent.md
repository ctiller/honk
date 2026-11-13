# honki's hex float exponent

honki's `hex_float` accumulates the exponent in an i64, so
`0x1p99999999999999999999` performs Check::overflow in honki itself where
both compilers give inf.
