# honki misses views of a struct holder's arrays at an excl lend of the holder

Language §5.1 rule 4 and §9.6
(`docs/design/language/05.1-grow-only-arrays.md`,
`docs/design/language/09.6-borrow-rights.md`): a call lending a holder
`excl` may shrink the arrays it owns or reaches through its `excl`
reference fields, so no view of them may be live across the call. honki
accepts these reject cases:

* `tests/errors_tc/class_field_whole_assign_view.honk`: `fill(excl s)`
  assigns `s.text` whole while `s.refs`, read after, holds `s.text[0]`.
* `cycle_binding_shrink_aliased.honk`: `run(ops, excl tape)`, `ops` a
  slice of a pool holding `Op.Loop { body: tape.ops[0..1] }`. honki
  accepts it without recursion in `run`, and with a plain array lent
  (`run(ops, excl text)`, `text: Op[>..]`, the pool holding `Op.Loop {
  body: text[0..1] }`) too; with `pool: Op[:][>..]` holding
  `tape.ops[0..1]` itself, `ops = pool[0]`, it rejects the call ("cannot
  lend tape exclusively: it is also lent to another argument"): the
  miss comes with the view held in a variant literal's payload.
* `held_ref_tail_path_view.honk`: `go(excl b)` stores `b.keys[0..1]`
  (`b.keys .= b.r`) into `b.vars.s`, then `run(excl b)` clears `b.r`.

No call into `s` is needed: with `fill(excl s)` replaced by `s.text =
['a', 'b'];`, or by `fill(excl s.text)` of a `fill(t: excl u8[>..]&)`
clearing `t`, honki still accepts; each form needs a reject case.
`honki/check/shrinks.honk` (`note_shrink`) removes from a shrink's
candidates any holder whose reference field it is made through, whatever
its other fields hold.

The calls' shrinks are made in `honki/check/lend.honk`
(`note_call_shrinks`); what each holder's own fields or a view of a
pool reach is not among the holders judged there. Fix: count, at such a
call, every value that may view what the holder owns or reaches,
including the holder's own fields and the pools holding its views.
