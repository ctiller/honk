# Whether a holder's reference field names only its last `.=` target

`struct H { r: u8[:]& }`; in main `var t = b[0..1];` and, in an inner
block, `var s = a[..];` (`a`, `b` resizable, `a` inner). `honki check`,
with the holder records of `honki/check/roots.honk`, gives:

1. `var h = H { r: s }; h.r .= &t; h.r = b[1..];`: accepted (run prints
   `abc yz`);
2. `var h = H { r: t }; h.r .= &s; h.r = a[1..];`: accepted (`bc x`);
3. `var h = H { r: s }; h.r .= &t; h.r = a[1..];`: rejected at 12:15
   "storing a reference rooted at a, which does not outlive the
   destination".

That is the reading where `.=` replaces what `h.r` names. Language §3.8
("Rebinding (`.=`)") and §9.5 read-back rule 2
(`docs/design/language/09.5-writability.md`: "tracks all stores into
`C`") do not say which applies to a field re-pointed in straight-line
code:

* (a) `h.r` names only its last `.=` target: 1 and 2 accepted, 3
  rejected (honki today);
* (b) `h.r` may name any slot recorded into `h` (its initializer's and
  each `.=`'s): 1 rejected (re-binding `s` at another depth, §9.2), 2
  rejected (`a` does not outlive `t`), 3 rejected.

Cases for the chosen reading (an ok or reject case for 1 and 2) are
needed before honki changes.
