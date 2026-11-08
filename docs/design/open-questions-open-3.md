# Open questions (3)

Not yet answered. Each gives options and a recommended pick ★.

## Typecheck

- **QN14: where is an out-of-range `for` bound reported?**
  `for i in x..300`, with `x: i8`, is reported at the `for`. ★At `300`.
