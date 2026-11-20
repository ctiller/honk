# honki accepts index_of through a holder whose conditional view picks one non-target array

With `fn find(h: H, xs: N[>..]&) -> i64 { return xs.index_of(h.r); }`, the
call `find(H { r: if c { os[0] } else { os[0] } }, ns)`, both branches
pointing into the same array `os` rather than `ns`, passes `honki check`,
and `honki run` then reports "honki: stuck". `find(H { r: os[0] }, ns)` is
rejected. Language §3.3
(`docs/design/language/03.3-the-array-family.md`, `index_of` needs a
reference into the array itself) and §9.5 read-back rule 2 reject both.

Fix: judge a conditional's branches by their roots even when they agree;
add a reject case.
