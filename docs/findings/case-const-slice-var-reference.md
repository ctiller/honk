# A `var` of type `const u8[:]` bound by reference is not read-only

`tests/errors_tc/slice_ref_readonly_slot_const_var.honk` expects
`skip(t)` with `fn skip(q: (const u8[:])&) { q = q[1..]; }` and
`var t: const u8[:];` to be rejected at 15:30, saying "A variable of a
`const` type is assigned by its own name alone (§9.5)". No such rule is in
`docs/design/`:

* §2.4 (`docs/design/language/02-lexical-structure.md`): `const` "qualifies
  the first reference or slice built on the base type", so `const u8[:]` is
  a slice whose elements cannot be written and `(const u8[:])&` a writable
  reference to one;
* §4.4 (`docs/design/language/04.4-assignability.md`): "A `var` of type
  `const T` can be reassigned but its elements/fields cannot be mutated";
* the counterpart `tests/lifetimes/slice_ref_slot_writes.honk` passes
  `b.s`, a field of the same type `const u8[:]` in a `var` struct, to the
  same `skip`, which re-points it.

Observed: `honki run` accepts the case and prints `yz`; with
`var t: const u8[:] = "ab";` and no later assignment it prints `b`.

Fix: delete the case (or name the rule in §9.5 that distinguishes a
variable from a field, then make the counterpart agree).
