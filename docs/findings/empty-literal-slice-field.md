# Acceptance cases for static `[]` in `const T[:]` slots need pinning

Language §4.2 (`docs/design/language/04.2-construction-contexts.md`) and §9.2
(`docs/design/language/09.2-roots-and-depth-check.md`) specify that an empty
array literal `[]` at a `const T[:]` destination is static data (an empty
slice view, like `""`), storable anywhere.

`tests/errors_tc/holder_param_forwarded_readback.honk` (line 19:
`var w = Walk { start: [], path: [] };`) and
`tests/errors_tc/trailing_block_sibling_view_shrink.honk` (line 13:
`v: const i64[:] = []`) rely on this; `honk0` and `honkc` currently reject
both at the literal as `<temporary>`. Add an ok acceptance case under
`tests/typing/` pinning `let s: const i64[:] = [];` and `const T[:]` struct
fields initialized to `[]`.
