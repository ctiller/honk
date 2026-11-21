# honki misses a nested shrink while a captured whole-array reference is used after it or in a loop

Language §5.1 rule 4 (`docs/design/language/05.1-grow-only-arrays.md`): a
live reference to the whole array is a borrow of it and conflicts with a
shrink; §7.5 and §9.7 make a nested function's call an excl use of what it
shrinks. honki accepts each of these (with `var gs: Cell[>..<]& = arr`,
`spare` another `Cell[>..<]`), and each needs a reject case:

* `fn fill() { spare.clear(); }`, `gs .= spare; fill();
  print(f"{gs[0].v}");`: with `spare.clear();` written in main, honki
  rejects ("it borrows it whole"); `nested_shrink`
  (`honki/check/nestsum.honk`) does not take a reference to the whole
  array as a borrow, as `whole_borrows` (`honki/check/shrinks.honk`) does
  for a direct shrink.
* In a loop, `for i in 0..2 { fill(); gs .= spare; }` with `fn fill() {
  spare = [Cell { v: peek() }]; }` and `peek` reading `gs[0]`: the second
  pass assigns spare while gs names it. The direct form, `for i in 0..2 {
  spare = [Cell { v: gs[0].v }]; gs .= spare; }`, is accepted too:
  neither judgment carries a rebinding into the next pass.

Fix: count a whole-array reference live after a nested call as a borrow
of the array it shrinks, and judge a loop's body with the roots its end
leaves.
