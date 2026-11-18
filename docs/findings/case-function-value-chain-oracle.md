# Function-value chain case does not assert its trace

`tests/errors_tc/function_value_chain.honk` claims to distinguish the
`store` specialization for the second block in `pick`, reached through
`pick<G = wide>`. Its frontmatter checks only the first error's phase,
position and narrowing message. The expected instantiation contexts are
ordinary `// error:` comments, not oracles under `docs/rules/testing.md`.
Deleting those comments leaves every declared expectation unchanged; an
absent or incorrect instantiation trace therefore cannot refute this case.

The coordinates are also stale: the narrowing call `F()` starts at 23:51,
not the declared 23:49. The second block in `pick` starts at 24:74, not
15:72 as the comments claim. These positions follow from the source tokens.

`docs/design/language/07.7-generics-and-monomorphization.md` requires the
full compile-time instantiation trace. Add a reviewed observable oracle
for the intended specialization chain and correct the source coordinates.
The oracle must respect `docs/design/07.2-diagnostics.md`, which leaves
whitespace-prefixed diagnostic notes outside the contract; clarify the
trace's observable contract if it cannot distinguish the required contexts
without fixing that non-contract formatting.
