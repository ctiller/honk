# Reference checker accepts abortfree functions whose runs abort

`honki/check/aflin.honk` treats `+`, `-`, `*` as exact integer arithmetic
and keys a place by its text and root; `honki/check/affacts.honk` keeps a
fact while that root is unchanged. `honki check` exits 0, and `honki run`
ends in an unhandled `Check::index`, against
`docs/design/04-proofs-and-lean-kernel.md` §4.1, on:

* `var i = 0; if a.len == 2 && 0 <= j && j < a[i].len { i = 1; return a[i][j]; }`
  (likewise a guard on `ss[i].n`): the index's local is not a place read;
* `x: u8`, `if x + 1 < a.len { return a[x]; }` with `x = 255`, `a.len == 1`
  (and `u64`): unsigned `+` wraps (`docs/design/language/06.2-integer-semantics.md`);
* `let i: u64 = 100; if a.len > 1 { for i in 0..1 { invariant i < a.len; } return a[i]; }`:
  the binder's invariant is assumed of the shadowed local after the loop.

No case covers these. Fix: a place reads every local in its path; arithmetic
that may wrap gives no exact fact; an after-loop invariant does not apply to
names its loop binds; a rejection case for each.
