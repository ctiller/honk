# Element-copy call verdicts no acceptance case pins

`honki/check/elemcopy.honk` judges a call whose callee only copies whole
elements of a slice parameter into an array another parameter refers to
(`fn keep(s: Fragment[:], kept: Fragment[>..]&) { kept.push(s[0]); }`)
by what the argument's elements hold (§9.2 Value copying,
`docs/design/language/09.2-roots-and-depth-check.md`), where the argument
gives a local holder bound once, named before the call only as an
argument of such read-only parameters. With `kept` outer and a holder
`frags` of static strings inner, these are accepted (each was rejected
as "keep is called with one rooted at frags") and need ok cases:

* `let n = count(frags); keep(frags, kept);` with
  `fn count(s: Fragment[:]) -> i64 { return s.len; }`;
* `keep(frags, kept); fill2(frags, buf);` (the store follows the copy);
* `for i in 0..2 { keep(frags, kept); }`; a `for i in 0..s.len` copy
  loop; `kept.push(s[s.len - 1])` given `frags[1..]`; a fixed-array
  holder; a recursive function copying its block's holder into its
  `kept` parameter.

The copy records the holder's roots in `kept`: `w.clear()` while a
`kept` given `[Fragment { text: w[..] }]`'s copy is used stays rejected.
Any other use of the holder (a push, an element or field write, a view,
reference or `move_from`, a struct holding it, a use in a block or nested
function or after the call in a loop, a call whose parameter writes,
passes on or returns it), and a generic or method callee, keep the
holder-rooted judgement; each such form copying a view of an inner `buf`
into `kept` stays rejected.
