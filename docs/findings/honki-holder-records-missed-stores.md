# honki misses views stored into a local holder in several forms

`docs/design/language/09.5-writability.md` read-back rule 2 tracks all
stores into a holder; `honki/check/storeargs.honk` (`store_from_args`)
and `honki/check/nestsum.honk` (`through_ref_store`) record them. With
`struct Fragment { text: const u8[:] }`, `kept: Fragment[>..]` outer, and
inner `buf: u8[>..]` and `frags: Fragment[>..] = [Fragment { text: "x" }]`,
each of these, followed by `kept.push(frags[i])`, is accepted and
`honki run` reports `stuck` reading `kept`:

* `fill(frags, buf)` (`fs.push(Fragment { text: t })`, `t: const u8[:]`),
  `fill2(frags, buf)` and `fill2(frags[..], buf)` (`fs[0] = ...`,
  `fs: Fragment[:]`): an array given for a byte slice is not recorded;
  `fill(frags, buf); buf.clear();` with `frags` read after is accepted too;
* `let r .= frags[0]; r.text = buf;` (an array viewed implicitly);
* `var h = H { arr: frags }; h.arr.push(...)`, or `fillh(h, ...)`, with
  `struct H { arr: append Fragment[>..]& }`;
* `fillhs(HS { s: frags }, buf[..])`, `struct HS { s: Fragment[:] }`.

A direct `move_from` is `docs/findings/honki-move-from-stores.md`. Also
accepted (run stuck), a store judgement: with `frags` outer,
`app(frags, buf[..]) { fs, t => fs[0] = Fragment { text: t }; };`,
`fn app<{F}>(fs: Fragment[:], t: const u8[:]) { F(fs, t); }`.

§9.2 Store rejects each. Fix: record the stored view's root (the
array's own storage where it is viewed implicitly) in every holder the
destination may name; add reject cases.
