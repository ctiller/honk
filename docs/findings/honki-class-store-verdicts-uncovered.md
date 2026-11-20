# honki struct-parameter store verdicts that no case pins

* `honki/check/clsstore.honk` (`self_stores`): a call of a function that
  stores, through a reference or slice field `p.f` of its struct
  reference parameter `p`, a value made from `p` (pushed, assigned, or
  given to a callee that does) is rejected where a storage the local
  argument's records lead to that can contain `f`'s pointee by value
  outlives a record that can contain what the value views by value (the
  value reading a view-holding field `p.g`), or the argument itself (the
  value using `p` other than so) (language §9.2 Store, §9.5). A use
  given only to a callee whose returns do not name it, by their syntax,
  does not count. Pinned: `tests/errors_tc/class_store_view_outlived.honk`,
  `store_class_view_reached`, `store_class_view_reached_call`,
  `store_reached_alias`, `cycle_read_through_two_pools`. Also rejected,
  unpinned (needs a reject case): `store_reached_alias` with `storage`
  declared before the block, the value rooted at `c` itself (§9.5 rule 3).
