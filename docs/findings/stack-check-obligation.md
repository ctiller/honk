# Is Check::stack an obligation that takes evidence?

`docs/design/language/09.3-runtime-checks.md` lists `stack` among the six
`Check` kinds. `docs/design/04-proofs-and-lean-kernel.md` (Contracts and
obligations) lists the `Check` kinds that are obligations as `index`, `range`,
`capacity`, `overflow`, `divide`, `convert`, without `stack`, and language §10.5
(automation) does not mention it either.

Question: is a call's Check::stack an obligation (so an omitted `by` must be
proven, e.g. by a depth bound, or the build fails), or a check outside the
evidence system?
