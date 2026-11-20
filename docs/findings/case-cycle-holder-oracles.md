# Four cycle holder cases expect what the specification does not say

`docs/design/language/05.2-grow-shrink-arrays.md` says references or
slices "retrieved from fields, elements, or globals ... never point into
a grow-shrink array's elements and are disregarded by this check", and
`docs/design/language/09.5-writability.md` (read-back roots) makes no
grow-shrink array a read-back candidate. These `tests/errors_tc/` cases
contradict that or use a name no text defines:

* `cycle_holder_growshrink` and `cycle_holder_growshrink_store` expect
  22:15 "storing a reference (that may point) into doc, which holds a
  grow-shrink array". What `kept.push(child)` stores holds static data or
  what `doc.frag`, a field of `doc`, holds; `doc` is passed on unchanged
  (§7.8 forwarded parameters) and `doc` and `kept` are main's, in one
  block, so the store meets §9.2 Store and the §7.8 cycle store rule.
* `growshrink_slot_holder_rec_merge` expects 22:15 "storing a reference
  that may point into a grow-shrink array, as <recursive result> may".
  `m` is `frags[0]` (read out of an element) or `r`, viewing `local:
  u8[3]`: neither points into a grow-shrink array. The §7.8
  cycle store rule rejects the store (`r` may view `local`); `honki`
  accepts it, its cycle store rule judging stores into a parameter's or a
  global's storage only (`honki/check/cyclestore.honk`).
* `cycle_holder_static_param` expects 21:5 "returning a reference rooted
  in <recursive result>"; `tests/errors_tc/cycle_holder_local_view.honk`,
  the same body with another entry argument, expects "rooted in local".
  No text defines a `<recursive result>` root or makes the root a return
  error names depend on the entry call; `honki` reports "rooted in local"
  for both.

Options: (a) the first two become ok cases, the third expects the cycle
store rule's error, the fourth "rooted in local"; (b) §5.2 and §9.5 let
a holder read out of a struct view its grow-shrink field, and §7.8
defines the `<recursive result>` name and when it is used.
