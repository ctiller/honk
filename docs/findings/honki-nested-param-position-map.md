# honki maps a nested function's parameter to an argument by position at any call

`honki/check/nestcall.honk` (`dest_holder`) takes a store into a nested
function's reference parameter to land in the caller's holder given at the
same argument position of whatever call is being judged, not the call
actually made. With `struct H { s: const u8[:] }`, `var hs: H[>..]` outside
a block declaring `var t: u8[>..]` and `var mine: H[>..]` (after `t`), and
nested `fn put(h: H[>..]&) { h.push(H { s: t[..] }); }`:

1. `fn via(n: i64, h: H[>..]&) { put(h); }`, `via(0, hs)`: accepted;
2. `hs.put()`: accepted;
3. `fn put2(h: H[>..]&, k: H[>..]&) { k.push(H { s: t[..] }); }`,
   `mine.put2(hs)`: accepted;
4. the same with `h.push(...)` in `put2`: rejected at `t`.

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`)
rejects 1 to 3 (a view of `t` stored into `hs`, which outlives it) and
accepts 4 (into `mine`). `tests/errors_tc/spec_depth_init_named_value.honk`
passes only through this mapping (`both(hs, put)` taken as giving `put`
`hs`), and with `each(h, F)` removed from `both` honki still rejects
(it abstained at c286029ac). Each program needs a case.

Fix: map by the call actually made: a direct call of the nested function
by position, its receiver first; any other call conservatively, into
every holder it lends.
