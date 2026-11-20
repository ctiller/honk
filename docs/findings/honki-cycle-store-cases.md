# honki misses recursive-cycle store and back-edge root rules

Language §7.8 (`docs/design/language/07.8-recursion.md`, cycle store
rule, forwarded parameters, iterative return-root fixpoint) rejects these
`tests/errors_tc/` cases; `honki check` accepts:

* `cycle_holder_backedge_outlives`, `cycle_holder_growshrink`,
  `cycle_holder_growshrink_store` (a back edge's holder result holds what
  the return before it holds)
* `cycle_store_before_join_funval` (a store relying on a parameter the
  back edge passes a local for, made in a block apply runs)
* `cycle_read_through_target`, `cycle_read_through_two_pools`
* `growshrink_slot_holder_rec_merge` (a holder that may be a back edge's
  result, stored)

and rejects these at another position or naming another root:

* `cycle_holder_static_param` (21:5, "rooted in local"; expects
  `<recursive result>`). The same body in
  `cycle_holder_local_view`, whose entry call passes main's `word`
  rather than static data, expects (and gets) "rooted in local", so the
  name depends on what the entry call gives `h`, which honki's check of
  the body does not see; naming every self call's holder result
  `<recursive result>` fails that case.
* `cycle_read_through_global` (21:25, "rooted at nodes"; expects 25:13,
  `left_node`)
* `cycle_read_through_local` (22:5, "rooted in mine"; expects 25:55)

`honki/check/cyclestore.honk` (the cycle store rule) and
`honki/check/retroots.honk` (return-root rounds) give none of these the
judgment the cases expect.

Fix: judge each cycle member's stores under the union of the roots its
entry call and its back edges give each parameter (a back edge's local
making the parameter one no store may keep, §7.8), with back-edge results
taken from the previous round's return roots.
