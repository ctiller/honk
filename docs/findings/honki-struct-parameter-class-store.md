# honki does not judge a callee's store between storages one struct parameter leads to

Language §9.2 Store (`docs/design/language/09.2-roots-and-depth-check.md`):
a store reached through an inexact reference must outlive every candidate
owner "capable of holding that pointee type (§9.5), including caller
storage behind a parameter". A callee storing, through a reference field
of its struct parameter, a view derived from another reference field of
the same parameter (`c.inputs.push(key(c.storage))`) needs the call to
judge the source storage against each storage the argument's fields may
lead to. `honki/check/storesum.honk` (`outlives_store`) skips a
parameter's store from itself (`s == d`), and
`honki/check/storeargs.honk` (`store_from_args`) records one only as a
view of the holder itself, so `honki check` accepts:

* `tests/errors_tc/class_store_view_outlived.honk`
* `tests/errors_tc/store_class_view_reached.honk`
* `tests/errors_tc/store_class_view_reached_call.honk`
* `tests/errors_tc/store_reached_alias.honk`
* `tests/errors_tc/store_reached_table.honk` (the same judged in the
  callee: `c.inputs` may be the `table` parameter)

The cases name the source differently by how it was reached (`storage`
through `c.storage`, `c` through `save(c, ...)`), so the summary must keep
which field path a stored view came from, not only the parameter.

Fix: record, per summary store, the source's field path and the stored
pointee type; at the call, collect the storages the argument's records
lead to, keep those whose type can hold (destination) or contain
(source) the pointee, and report the outermost destination the source
does not outlive in the cases' wording.
