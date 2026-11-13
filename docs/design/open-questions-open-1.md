# Decided, not yet in the specification

Each was answered with its ★ pick. The specification does not yet say these; writing them in is a reviewed change.

## Follow-ups to the coverage rulings

- **F12 (Q38 plain initializers).** Which also count as plain: (a) field
  paths of names (`p.b`) and `as!` (which performs no Check), but not
  indexing (which can); (b) none of them. ★a
- **F20 (from honk0, Q71).** `qput(p)` with `p: const i64[>..]&`, a
  reference to non-fixed storage, against §4.1's rvalue-or-copy rule
  (tests/threads/codegen_threads.honk relies on it): (a) allowed, queuing a
  copy of the pointee's value; (b) an error, write `qput(copy(p))`. ★a
- **F22 (from honk0, case doubt).** tests/typing/float_literal_lets.honk and
  errors_tc/float_let_literal_{written,nested} word "a writable reference to
  an adaptable `let` is an error" as conditional on an adapting use, where
  §6.3 is unconditional. Their outcomes stand: (a) reword their comments and
  messages to §6.3's unconditional rule; (b) leave them. ★a
- **F28 (from honk0, QN15).** Where §6.3's "a writable reference to such a
  `let` is a compile error" lands, given §9.6's unmarked `&x` grants append
  (read when `const`): (a) the reference is read-only, as for a `const`, and
  the error is at a write through it or at binding it to a writable slot,
  so `let p = &d;` in tests/typing/float_literal_lets.honk stands (honk0 does
  this now); (b) `&k` itself is the error. ★a

## From honk0

- **NQ4: "returned by name" when a `return` and the function's tail hand back
  different locals.** Does §6.6 rule 3 (a `defer` may not name a result
  returned by name) apply? (a) No: two different locals mean there is no
  guaranteed NRVO (§7.3). (b) The one occupying the slot counts. ★a

## Typecheck

- **QN12: `.==` on scalar lvalues.** `x .== y`, with `let x = 1`, is
  accepted. (a) Reject, since §3.8's operands are references.
  (b) An lvalue binds by reference. ★a
