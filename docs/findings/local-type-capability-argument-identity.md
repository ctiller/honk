# Capability arguments do not distinguish local type identity unconditionally

Language §3.2 (`docs/design/language/03.2-structs.md`) specifies that a local
struct or enum's nominal identity includes all type, capability (`G: Cap`),
and static-function arguments of every enclosing function unconditionally
(including unused ones), so `pair<Emit<bool>, Emit<i64>>()` and
`pair<Emit<i64>, Emit<bool>>()` return distinct `Box` types.

Currently `honk0`, `honkc`, and `honki` (`honki/check/localtypes.honk`) only
include capability-bounded parameters when the local declaration's own field
types name them. Implement unconditional capability-argument identity in
`honki` (and `honk0`/`honkc`) and add a reject case under `tests/errors_tc/`.
