# Empty const-slice arguments still have temporary-lifetime oracles

`docs/design/language/04.2-construction-contexts.md` and
`docs/design/language/09.2-roots-and-depth-check.md` make `[]` at a
`const T[:]` destination static data, like `""`, storable anywhere.
Section 4.2 includes by-value argument slots among construction contexts;
`docs/design/language/06.4-control-expressions.md` supplies an empty branch's
element type from usage.

Three rejection cases instead require that such empty literals have temporary
roots:

* `tests/errors_tc/empty_array_param_store.honk`: `keep([], kept)` passes
  `[]` to `const i64[:]`; the oracle rejects storing that slice.
* `tests/errors_tc/empty_array_block_store.honk`: `F([])` passes `[]` to a
  block's `const i64[:]` parameter; the oracle rejects its store.
* `tests/errors_tc/empty_array_branch_slice.honk`: both branches supply `[]`
  to `const i64[:]`; the oracle rejects their temporary lifetime.

With static roots for syntactic `[]` at these const-slice destinations, honkc
accepts all three. Nonempty literals, zero-count fill literals, and named
zero-length arrays still have storage lifetimes and are not this exception.

Reconcile these rejection oracles with the static-data rule. If argument or
branch destinations are intended exceptions, the specification needs to say
so; it currently gives no such restriction. No acceptance oracle or baseline
has been changed.
