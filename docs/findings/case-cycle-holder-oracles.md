# Four cycle-holder tests contradict §5.2/§9.5 or cite undefined `<recursive result>`

Language §5.2 (`docs/design/language/05.2-grow-shrink-arrays.md`) and §9.5
(`docs/design/language/09.5-writability.md`) specify that references/slices
read from fields, elements, or globals never point into a grow-shrink array,
and no `<recursive result>` root name exists.

Update these four `tests/errors_tc/` cases to match §5.2, §7.8, and §9.5:
* `cycle_holder_growshrink.honk` and `cycle_holder_growshrink_store.honk`:
  convert to ok cases;
* `growshrink_slot_holder_rec_merge.honk`: update oracle to the §7.8
  cycle-store rule error (and fix `honki/check/cyclestore.honk` to enforce
  cycle stores into locals as well as parameters/globals);
* `cycle_holder_static_param.honk`: update oracle from `<recursive result>` to
  `"rooted in local"` (matching `honki` and `cycle_holder_local_view.honk`).
