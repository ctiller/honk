# honki misses views of a struct holder's arrays at an excl lend of the holder

Language §5.1 rule 4 and §9.6
(`docs/design/language/05.1-grow-only-arrays.md`,
`docs/design/language/09.6-borrow-rights.md`): a call lending a holder
`excl` may shrink the arrays it owns or reaches through its `excl`
reference fields, so no view of them may be live across the call. honki
accepts these reject cases:

* `tests/errors_tc/class_field_whole_assign_view.honk`: `fill(excl s)`
  assigns `s.text` whole while `s.refs`, read after, holds `s.text[0]`.
  `honki/check/lend.honk` (`shrink_call_at`) drops the holder lent from
  the shrink's holders, and `s`'s records do not tell its `excl` field's
  borrow of `text` from the view stored into `s.refs`: the literal roots
  `s` at `text`, so `add_root` (`honki/check/roots.honk`) adds nothing
  for the push. Keeping `s` by type alone would reject a valid program honki
  accepts, `s.refs.push(other[0])` of another `u8[>..]&` parameter in
  place of `s.text[0]`; the records would have to keep a stored view
  apart from a field's borrow.
* `tests/errors_tc/held_ref_tail_path_view.honk`: `go(excl b)` stores
  `b.keys[0..1]` (`b.keys .= b.r`) into `b.vars.s`, then `run(excl b)`
  clears `b.r` on the next iteration. `param_holder`
  (`honki/check/roots.honk`) records no store through a reference field
  (`b.vars`), and `find_holders` (`honki/check/shrinks.honk`) never
  counts a reference parameter as a holder of its own storage.

No call into `s` is needed: with `fill(excl s)` replaced by `s.text =
['a', 'b'];`, or by `fill2(excl s.text)` of a `fill2(t: excl u8[>..]&)`
clearing `t`, honki still accepts; `note_shrink` removes from a shrink's
candidates any holder whose reference field it is made through,
whatever its other fields hold. Each form needs a reject case, and the
`other[0]` program an ok case, before a fix changes them.
