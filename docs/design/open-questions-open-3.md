# Decided, not yet in the specification (3)

Each was answered with its ★ pick. The specification does not yet say these; writing them in is a reviewed change.

## Typecheck

- **QN14: where is an out-of-range `for` bound reported?**
  `for i in x..300`, with `x: i8`, is reported at the `for`. ★At `300`.
