# Local integer constant oracles retain the old storage type

`docs/design/language/03.1-scalars.md` §3.1 gives unannotated local `let`
constants the same per-use adaptation as literals. Two cases still demand
the former fixed `i64` behavior:

* `tests/errors_tc/narrow_store.honk` rejects `let y = 1; s.x = y;`
  for `s.x: u8`. The constant fits; this assignment must be accepted. Keep
  a narrowing rejection with an explicitly typed `let y: i64 = 1`, and
  cover the unannotated neighbor as accepted.
* `tests/typing/named_constant_literals.honk` says a local `let` keeps its
  type and expects `259` from `let local = 9; local + b`, where `b: u8 = 250`.
  Adaptation makes this `u8` addition, wrapping to `3` under
  `docs/design/language/06.2-integer-semantics.md` §6.2. Its final output
  line must be `257 3`; the explicitly typed global's `257` is unchanged.

Correct these oracles and comments without weakening the adaptation rule.
