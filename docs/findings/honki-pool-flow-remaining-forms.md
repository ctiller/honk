# honki `poolflow` leaves non-`var` and aliased pool-link forms unjudged

`honki/check/poolflow.honk` judges pool-relative links (§3.9,
`docs/design/language/03.9-relative-references.md`; §9.2) through a plain
`var` reference local, but still gives no class (accepting wrong-pool links)
for:

* values read through a `let` reference, out of a local array, from a `var` no
  link reads, by a method or function value, or returned through a block
  literal;
* a `var` whose address is taken (`&v`), that is lent exclusively (`excl v`),
  that is assigned with `=`, or that is named by an inline handler's member.

Fix: extend `honki/check/poolflow.honk` (or unify with general pool-root
tracking) to reject wrong-pool links through these forms, with rejection cases
under `tests/errors_tc/`.
