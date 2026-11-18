# honki does not check a limited array's capacity in a multi-value result

`docs/design/language/05.3-limited-arrays.md` and
`docs/design/language/09.3-runtime-checks.md` abort with `Check::capacity`
when a static-capacity limited array is built from more elements than it
holds. `honki/run/call.honk` (`run_body`, `len_fits` on `fi.ret`) checks a
lone result only: with
`fn clip2(s: u8[:]) -> u8[..4], i64 { return s, s.len; }`,
`let b, m = clip2(h[..]);` on a 5-byte `h` prints `abcde 5` under
`honki`; honkc and honk0 abort "limited array capacity exceeded".

Fix: check each component of a tuple result as a lone result is checked.
