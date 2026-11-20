# Verdicts of honki's by-value hook and assigned-literal rules no case pins

Two rules in `honki/check/formats.honk` (`self_rel_by_value`) and
`honki/check/rebind.honk` (an assigned struct literal rooted at its
place) change verdicts beyond their cases'. With `struct S { t:
T&<u8>?, k: i64 }` and `struct Blob { ts: T[4], s: S }`
(`docs/design/language/03.9-relative-references.md`):

* Newly rejected, settled by §3.9 ("by-value `format` overloads ... are
  compile errors"), each at the value rendered: with `fn format(out:
  u8[>..]&, s: S)`, `print(f"{blobs[0].s}")` (an `S` itself), and
  `let r: Blob& = b; print(f"{r}")` (a part reached through a
  reference). Each needs a reject case.
* Newly accepted where main said "does not define this yet", settled
  by §3.9 (same root): `b.s = S { t: b.ts[2], k: 6 }` on a local
  (prints `3,6` through an `S&` hook), the same in a block whose own
  `b` shadows it, and `fn set(b: Blob&) { b.s = S { t: b.ts[1], k: 1 }; }`.
  Each needs an ok case.
* Newly rejected with "a relative reference must point within the same
  root as its location (§3.9)": `b.s = S { t: c.ts[2], k: 6 }` (two
  locals), `bs[0].s = S { t: cs[0].ts[2], k: 6 }` (two arrays), and
  `fn set2(b: Blob&, c: Blob&)` doing so, called as `set2(b, c)`. Each
  needs a reject case.

Not settled, unchanged from main: a by-value overload of a type holding
self-relative references that nothing renders is accepted; §3.9 does not
say whether the overload's declaration or each rendering is the error.
