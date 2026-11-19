# honki takes no first result of a two-result call as an argument

`docs/design/language/07.1-declarations-and-generics.md` (Multiple return
values): "In single-value contexts, only the first return value is
retained", and `docs/design/language/12-builtins-and-stdlib.md` gives
`from_bytes<T[>..]>(b: u8[:]) -> T[>..], bool`. With
`fn tv(x: u8[]) -> i64 { return x.len; }`, `h: u8[>..]` holding `"abc"`
and `let img = to_bytes(h);`, `honki check` rejects
`print(f"{tv(from_bytes<u8[]>(img[..]))}");` with "expected a value of type
u8[], got (u8[], bool)"; it should print `3`. A `u8[..]` parameter is
rejected the same way.

`tests/codegen/call_array_adaptation.honk` passes such results to
`tl(x: u8[..])` and `tw` (227:17) and fails there, now that §6.4 rule 7
lets its owned-destination `if`s pass.

Fix: in an argument (a single-value context), take a multi-result call's
first result, then adapt it to the parameter as a single result is.
