# honkc proves floor obligations no case exercises

`docs/design/04-proofs-and-lean-kernel.md` §4.1: executable `fn`s "may
be called in `proof` bodies and contracts".
`docs/design/04.2-proof-automation.md` §4.2's floor: "bit-vector
decision (`bv_decide`), congruence closure ... from the facts in scope",
the caller's `requires` among them, each holding "while the places it
reads are unchanged". `docs/design/language/03.7-strings.md`: string
literals are "static constant `u8` data".

honkc (`honkc/proof/`) now proves these with no `by`; no case covers them
(each needs an ok case and a reject counterpart; honk0 admits all):

* a callee `requires is_section(o, s)` (`o: Obj&`, an ordinary
  `fn is_section(o: const Obj&, s: i64) -> bool { 0 <= s && s < o.secs.len }`,
  or one that calls a write-free helper) met by the caller's identical
  `requires` or branch; also a direct `requires s < o.secs.len`.
  Reject: the caller shrinks `o.secs`, passes `s + 1` or another object;
* `&`, `|`, `^`, `<<`, `>>` on constants, directly and in an unfolded
  call: `bits(16)` for `requires (x & (x - 1)) == 0`, `align_to(v, 16)`
  for `requires is_pow2(align)`, `(1 << x) == 16` at 4 and at 68 (count
  masked, language §6.1). Reject: `bits(24)`, `align_to(v, 12)`, `0`,
  `-16`;
* a bitwise term over non-constant operands, equal where its operands
  are: `requires (a & (a - 1)) == 0` passed on to `bits(a)`. Reject:
  `bits(a | 1)`, or `a` changed first;
* a string literal's length: `named("abc")` for `requires name.len > 0`.
  Reject: `named("")`, `three("ab")`.

Not done: a call that cannot be unfolded (a loop, `match`, element read
`o.secs[s].ty`) on a reference argument is still no opaque term in
honkc, so an identical `requires` does not meet it, though §4.2's
congruence covers it; honkc keys opaque calls by scalar values only.

Options: add these cases to `tests/proofs/`; or leave them as compiler
strength beyond any case.
