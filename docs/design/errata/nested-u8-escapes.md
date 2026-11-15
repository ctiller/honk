# Nested u8 arrays render other bytes raw

Language §3.7 writes bytes below 0x20 or above 0x7e in a nested `u8` array
as `\x` and two hex digits; `honki`, `honk0` and `honkc` write 0x00, 0x1b,
0x7f, 0x80 and 0xff raw, and `honki` also writes tab and carriage return
raw. Fix: escape as §3.7 says.
