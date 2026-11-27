# Unsettled borrow-retargeting forms on linear moves

`docs/design/language/09.8-linear-resources.md` (§9.8) specifies that a
tracked value moved to an in-scope local destination whose live borrows
are all in exact slots updates those borrows to target the destination
(settled cases are pinned in
`tests/resources/borrow_local_move_retarget_forms_ok.honk`).

§9.8 leaves these four forms open, so `honki/run/linear.honk`
(`store_moved`)'s current output is not yet an oracle for them (each
needs the spec settled, then an ok or reject case):

* a borrow of a part (`let r = &t.value;`) or a slice
  (`let s = t.vals[1..3];`);
* a borrow of a field moved with its untracked aggregate
  (`let r = &p.first; let u = p;`);
* a fixed-array element source (`let u = arr[0];`) or destination
  (`arr[0] = t;`);
* a nested function or block argument moving a captured `t` into an
  outer `u` (`fn mv() { u = t; }`, `apply() { u = t; };`): whether that
  is an in-scope local destination.
