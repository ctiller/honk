# honki verdicts from call-site classes and merged roots that no case pins

Each needs a case before it is evidence:

* `honki/check/growclass.honk` rejects growth during construction
  (language §4.2, §9.6, `docs/design/language/04.2-construction-contexts.md`)
  where the call passes the two reference parameters a `match` or block
  argument, or two fields of one local holder whose records name both
  arrays (`f(h.p, h.q)`, inexact by §9.5 rule 2), or forwards its own two
  parameters that some call of it passes one array. Pinned: `f(a, a)`, a read-back reference local, a holder's
  field and an `if` argument (`tests/errors_tc/construct_grow_class*.honk`,
  `construct_grow_contents_rebound`, `construct_grow_inexact_same_type`).
  An argument it cannot read (a global, a call's result, an element or
  field path of a local, a function value's call) still counts as distinct
  storage, as on main: an accept §4.2 does not give ("cannot be proven to
  target distinct arrays"), needing reject cases.
* `honki/check/roots.honk` (`merged_roots`): a `match` assigned to a view
  variable roots it at every arm's root (§9.2 merged values); only `if` is
  pinned (`tests/errors_tc/growshrink_slot_rebind_merged.honk`).
* `honki/check/cyclestore.honk` (`val_params`) judges a stored value at
  each parameter a reference local's bindings, a branch, or a call's
  result (its callee's returns, to a fixpoint) may be rooted at (§7.8,
  §9.2); pinned only through `id(pick)`, `pick` an `if` of two
  (`tests/errors_tc/cycle_merged_store_call.honk`,
  `cycle_store_before_join_merged`).
* `honki/check/gsclass.honk` words a grow-shrink store through a struct
  parameter by its calls (§9.5 rule 3): an argument that is not a local
  holder with one recorded root, a recursive callee, or a call forwarding
  such a parameter gives "reached through the caller's storage behind";
  an uncalled function keeps "into". Only wording changes; calls a
  generic instance makes, or made after another error, are not seen.
