# Nested u8 arrays render other bytes raw in the compilers

Language §3.7 writes bytes below 0x20 or above 0x7e in a nested `u8` array,
other than tab, newline and carriage return, as `\x` and two lowercase hex
digits; `honk0` and `honkc` write 0x00, 0x1b, 0x7f, 0x80 and 0xff raw
(tests/codegen/nested_u8_escapes.honk). Fix: escape as §3.7 says.
