# An array given for a slice parameter: call verdicts no case pins

An array reaching a slice parameter converts to `a[..]` (language §3.10,
`docs/design/language/03.10-slices.md`). `honki/check/storesum.honk`
(`outlives_store`) judges a callee's recorded store from such a
parameter by where the array lies, as it judges `a[..]`. With
`fn g(s: const u8[:], kept: Fragment[>..]&) { kept.push(Fragment {
text: s[..1] }); }` and `kept` declared outside the block of `word`:

* `g(word, kept)`, `word: u8[>..]` or `u8[5]`, is rejected at 3:15
  ("storing a reference rooted at s, which does not outlive the
  destination ... g is called with one rooted at word"). §9.2 Store
  rejects it. Needs a reject case (the cycle form is
  `tests/errors_tc/cycle_holder_backedge_outlives.honk`).
* With the body `kept.push(Fragment { text: if s.len > 0 { "a" } else {
  "b" } })`, or `fn g(s: Fragment[:], ...) { kept.push(s[0]); }` given
  `frags: Fragment[>..]` holding static views, `honki` rejects the call
  the same way, as it rejects the `word[..]` and `frags[..]` spellings:
  the store summary records every parameter a stored value names. §9.2
  accepts both. Needs an ok case before the summary may be narrowed.
