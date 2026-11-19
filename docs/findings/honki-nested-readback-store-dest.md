# honki judges a nested store through a captured holder's read-back against the outermost scope

`tests/errors_tc/shrink_global_readback_dest.honk` (nested `fn later() {
let r .= GR.h; r.s = bs[0].name[..]; }`, `GR = HR { h: G }` and `bs`
locals of main) expects `bs.clear()` rejected while `G` is used. honki
rejects the store at 21:39 instead: "storing a reference rooted at bs,
which does not outlive the destination".

`docs/design/language/09.5-writability.md` read-back rule 2: for a local
holder "(and nested functions/blocks capturing it, §7.5, §7.6), the
compiler tracks all stores into `C`; if all recorded stores target a
single root, reads from `C` ... retain that root": `G`, which `bs`
outlives. The same two statements written in main are accepted and the
clear rejected (25:5). In the nested body `honki/check/roots.honk`
`root` of the captured `GR` is static data, the outermost root.

Fix needs both: root a captured holder's read-back at its recorded
stores, and record, at the call of `later`, the store through `r` into
what `GR.h` names (`honki/check/storesum.honk` `apply_nested` follows
captured names only); the first alone would accept the case.
