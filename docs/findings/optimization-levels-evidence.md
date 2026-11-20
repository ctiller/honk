# Optimization levels and which evidence may drive optimization

`docs/design/05.3-compiled-code-and-lower.md` lets a pass remove a `Check`
"where an obligation, whatever its evidence, shows it cannot fire", and
judges `verified(abortfree)` and `verified(total)` before optimization.
`docs/design/07.1-commands.md` has no optimization option.

The owner (2026-11-20): `sorry` and `fuzz` evidence should be allowed to
drive optimization, "but maybe with an opt-out (or in... is this our
-O2)". Facts the backend can use: closed checks, value ranges from
refinement and index types and contracts, aliasing and memory effects from
borrow rights and rows, termination and abort-freedom, `ensures`
equalities, single ownership.

A shape to settle (a recommendation, not a decision):

| level | facts the backend may use |
|---|---|
| `-O0` | none; every check stays |
| `-O1` | facts with proven evidence |
| `-O2` | facts with any evidence, `sorry` and `fuzz` included |

Points to settle: the option names, which level is the default for
`build`, `run` and `test`, whether a fact kind (e.g. removing a bounds
check) may require a stronger tier than others, and how `--admit` (every
proof `by sorry`) combines with the levels. Levels change only what
compiled code owes after a hole, never which programs are accepted.

A second axis (owner, 2026-11-20): a verified output option, running
only passes that are proved or validated per compilation, and an
unverified one that may also run hard-to-prove passes; option names
and defaults to settle.

honkc records each fact's evidence tier and, until text exists, uses only
proven facts by default.
