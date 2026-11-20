# honki's run retargets borrows on moves no case pins

`docs/design/language/09.8-linear-resources.md`: a tracked value moved to
an in-scope local destination (`let u = a;`, `u = a;`, `pair.first = a;`)
whose live borrows of the source are all in exact slots (`r`, `view.r`)
updates them to target the destination. At such a `let` or `=`,
`honki/run/linear.honk` (`store_moved`) now redirects each reference or
slice naming the moved cells in the source's storage or a newer one.

With `Ticket`, `read` and `take` as in
`tests/resources/borrow_local_move_update_ok.honk`, `let r = &t;`, a move,
then `u.value = 9;` and reading `r`, honki's output changed from main's
in these forms, which no case pins.

§9.8's text settles these (each needs an ok case): `let u = (t);` and
`let u: Ticket = t;` (18, was 16); a second move, `let r2 = &u; let w =
u;` (27, was 23); `t` reinitialized after the move, `r` reading 9 (was
3); a by-value parameter as the source; the move in a `for`, `while` or
`loop` body, a block argument run twice or a recursive function, each
`r` following its own `u`; a holder copied after the move, `view2.r` (18,
was 16); `u = t;` where the dropped `u`'s `discharge requires` calls a
function that moves a value (18, was 16).

Its text leaves these open, so honki's new output is no oracle for them
(each needs the spec settled, then an ok or a reject case):

* a borrow of a part, `let r = &t.value;` (18, was 16), or a slice,
  `let s = t.vals[1..3];` (`2 3` became `20 30`);
* a borrow of a field moved with its untracked aggregate, `let r =
  &p.first; let u = p;` (18, was 16);
* a fixed-array element source, `let u = arr[0];` (18, was 16), or
  destination, `arr[0] = t;` (19, was 17);
* a nested function or block argument moving a captured `t` into an
  outer `u` (`fn mv() { u = t; }`, `apply() { u = t; };`): whether that is
  an in-scope local destination (18, was 16).
