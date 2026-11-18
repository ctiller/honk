# Acceptance cases pass an undeclared `Pool` argument

These cases pass `Pool` as a value without declaring or importing it. The
arguments needed to exercise their stated claims are:

| Case and line | Declared argument replacing `Pool` |
| --- | --- |
| `tests/codegen/copy_slice_argument.honk:86` | `g` |
| `tests/codegen/root_call_caches.honk:39` | `state` |
| `tests/codegen/root_loaded_aliases.honk:24,47` | `h` |
| `tests/codegen/root_parameter_identity.honk:34` | `h` |
| `tests/coverage/tcc_cycle_fixpoint_many_rounds.honk:18,23` | `g`, then `h`, in each call |
| `tests/errors_tc/cycle_return_hides_parameter.honk:23` | `g` |
| `tests/errors_tc/cycle_return_merged_unstorable.honk:21` | `g` |
| `tests/errors_tc/cycle_threaded_destination.honk:32` | `h` |

For example, `root_call_caches.honk` declares `var state = State { .. }`,
but calls `pair(state, Pool, 3)` rather than `pair(state, state, 3)`.
`docs/design/language/11.1-modules-and-globals.md` §11.1 requires a value
name to resolve to a declaration; it supplies no implicit `Pool` value.
Both compiler suites report an unknown identifier, preventing the positive
cases from reaching their output oracles and the negative cases from
exercising their intended rejection.

Restore the declared arguments above, then review the corrected programs
against their oracles. Implementations must not infer an undeclared value
from a parameter's type or a handler installation.
