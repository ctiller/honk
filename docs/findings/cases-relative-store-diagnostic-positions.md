# Relative-store rejection positions need reconciliation

These rejection positions in `tests/errors_tc/` select an operator or
whitespace rather than the source reference whose pool is rejected:

| Case | Declared position | Token there | RHS starts |
| --- | --- | --- | --- |
| `root_component_cross_field.honk` | 18:28 | `.=` | 18:31 |
| `root_component_cross_owner.honk` | 21:28 | `.=` | 21:31 |
| `inpool_cross_pool.honk` | 20:27 | `.=` | 20:30 |
| `inpool_readback_ambiguous.honk` | 28:22 | space before `.=` | 28:26 |

`docs/rules/review.md` requires a rejection's position to land on the token
its message names. `tests/errors_tc/relative_generic_pool_root.honk`
locates the same kind of failed relative-reference assignment at the RHS.
`docs/design/language/03.9-relative-references.md` defines the root constraint
but does not distinguish diagnostic targets for these assignments.

Reconcile the target with the owner: if the rejected source reference is the
target, use the RHS positions above; if the relative-store operator is the
target, make that convention explicit and correct the whitespace position.
The programs must still reject cross-pool or inexact-root stores.
