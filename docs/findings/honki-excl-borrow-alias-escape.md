# honki misses an excl borrow stored past the call through a local alias

`docs/design/language/09.7-inferred-and-declared-rights.md` (§9.7): an excl borrow
"derived from" an excl parameter, or from an exclusive capture, is never
stored past the call. `honki/check/rterms.honk` (`excl_store_escape`)
judges `.= excl p` only where `p`'s root is the parameter or capture
itself. In `fn retarget(s: excl S&, cfg: excl u8[>..]&)` honki accepts
`let c: excl u8[>..]& .= excl cfg; s.text .= excl c;` and
`var c .= excl cfg; s.text .= excl c;`, and the run then writes `"x"`
into the caller's `cfg` through `s.text`. The nested-function form
`let q: excl i64[>..<]& .= excl gb; r .= excl q;` is accepted too. So are
`var c2: excl u8[>..]& .= excl cfg; s.text .= excl c2;`, `s.text .= cfg`
(a `u8[>..]&` field) and `s.r .= cfg[0]`, while `s.v = cfg[..]` is
rejected (`excl_escape`).

Fix: apply `excl_escape` to `.=` rebinds into parameter storage and follow
a local excl reference back to the parameter or capture it borrows from;
add a reject case for each form.
