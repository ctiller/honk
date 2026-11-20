# Usage-based integer width for initialized and copied unannotated locals

`docs/design/language/04.4-assignability.md` ("Mutability and definite
assignment"): "Unannotated locals (`let x = ...;`, `var x = ...;`,
`var x;`, `let x;`) infer their type via a usage-based **minimum-shape
unification** pass across their initializer, assignments, mutations, and
uses: ... adapting unconstrained numeric literals to the width demanded by
usage (defaulting to `i64` / `f64` when unconstrained, §3.1)."
`docs/design/language/03.1-scalars.md` ("Constant adaptation") gives
per-use adaptation only to unannotated `let` bindings with constant
initializers.

`tests/typing/uninitialized_local_later_narrowing_ok.honk` covers `var x;
x = 1; let y: u8 = x;` and the `let` form; honk0 and honkc now type such a
local `i64` until its first use, and when that use's destination demands
another integer width that every constant assigned so far fits, that width
becomes its type (honk0 `typecheck/flex_locals.rs`, honkc
`tc/tc_flex_locals.honk`). Any other first use, a compound write
(`x += 1;`) or a reference to the local keeps `i64`.

Not covered by any case:

* `var x = 1; let y: u8 = x;` (an initializer, not an assignment) is
  rejected by both compilers as i64-to-u8 narrowing, though §4.4 lists
  `var x = ...;` among the unified forms.
* A demand after another use (`var x; x = 1; print(f"{x}"); let y: u8 =
  x;`) is rejected as narrowing: whether every use takes part in the
  unification (and how a use already compiled at `i64`, such as `let q =
  x;`, then changes) is unstated.
* A first use that demands a width through an operator rather than a
  destination (`let y: u8 = x + 1;`) leaves `x` `i64` and is rejected.
* Two uses demanding different widths (`let b: i16 = x; let a: u8 = x;`):
  the first fixes the type and the second is rejected; whether the
  unification should instead pick a common width is unstated.
