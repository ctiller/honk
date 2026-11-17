# Acceptance cases pass an undeclared `Pool` argument

These cases name `Pool` as a value without declaring or importing that value:

* `tests/codegen/copy_slice_argument.honk:86`
* `tests/codegen/root_call_caches.honk:39`
* `tests/codegen/root_loaded_aliases.honk:24,47`
* `tests/codegen/root_parameter_identity.honk:34`
* `tests/coverage/tcc_cycle_fixpoint_many_rounds.honk:18,23`
* `tests/errors_tc/cycle_return_hides_parameter.honk:23`
* `tests/errors_tc/cycle_return_merged_unstorable.honk:21`
* `tests/errors_tc/cycle_threaded_destination.honk:32`

For example, `root_call_caches.honk` declares `state`, then calls
`pair(state, Pool, 3)`. `root_parameter_identity.honk` declares `walk(p, h, n)`
but recurses with `walk(p, Pool, n - 1)`. Neither file declares `Pool`.
Name resolution in `docs/design/language/11.1-modules-and-globals.md` does not
supply an implicit value of that name. Both compiler suites report an unknown
identifier, preventing the positive cases from reaching their output oracles
and the negative cases from exercising their intended rejection.

Replace each stray argument with the intended declared value and review the
resulting program against its oracle; do not teach the compilers an implicit
`Pool`. The examples above appear to intend `state` and `h`, respectively.
