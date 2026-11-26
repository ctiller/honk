# honki judges two pool links through a var reference short of the flow

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`,
"Rebinding and loops"; §7.8 cycles) and §3.9 (a pool-relative link
points into its pool). `honki/check/poolflow.honk` judges a link through
a `var` reference by the pools its bindings reaching the link give, but
two cases in `tests/errors_tc/` still fail:

* `inpool_null_nested_read_init`: the variable is a local of a global
  initializer whose block literal names it; `honki/check/globals.honk`
  (`init_capture_ok`) abstains at 26:60 ("a function written in a global
  initializer naming its local where a reference may be stored past
  it") before any link is judged; written in a function, the case is
  rejected at the expected place. Two conditions abstain: the block's
  result is not typed yet where it names `i` (`ref_free` of an untyped
  result is false), and the initializer holds a `with`.
  The first also holds back the initializer form of
  `captured_holder_loop_store`, whose function-body form honki accepts
  (`honki-nested-fn-loop-stores.md`): it can be lifted only after that.
* `cycle_outer_rebind_round`: honki reports, at the expected 28:45,
  "storing a reference rooted at cells, which does not outlive the
  destination" (the literal's store check) before the pool link is
  judged. Nor does the flow (`p_place`, which follows only a place in a
  pool member's result) give a class to `spare[0]` (an element of a
  local array, no pool) or to `cs[0]` through `let cs .=
  Cells::cells();`. Fix: give those values their classes as
  `honki/check/inpool.honk` `pool_of` does where the scopes are live,
  and judge such a link ahead of that store check, which names `cells`
  where `v` may also hold `spare`.
