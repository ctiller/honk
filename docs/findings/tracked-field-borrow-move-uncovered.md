# A borrow of a tracked value's scalar field neither follows nor blocks its move

`docs/design/language/09.8-linear-resources.md`: "When a tracked value
moves to an in-scope local destination (`let u = a;`, `u = a;`,
`pair.first = a;`) whose root outlives its live borrows (§9.2) and every
live borrow of the source is in a statically known exact slot (`r`,
`view.r`), the move updates those borrows to target the destination ... A
non-local by-value move (passing `a` to a consuming call `take(a)`, ...) ...
is a compile error if any borrow of `a` is used after the move."

No case covers a borrow of a place inside the tracked value whose type is
not linear, such as `let r = &t.value;` with
`tracked struct Ticket { value: i64, discharge requires true; }`:

* `let r = &t.value; let u = t; u.value = 9; print(f"{r}");` prints 7
  under both honk0 and honkc: the move does not retarget `r` (the
  `tests/resources/borrow_*_updates_ok.honk` cases cover only borrows of
  the whole value).
* `let r = &t.value; print(f"{take(t)}"); print(f"{r}");` is accepted
  by honk0 (prints 7 twice) and rejected by honkc ("cannot move tracked
  value t while borrowed").

Both compilers track reference slots by the linearity of the pointee
(honk0 `typecheck/resource_slots.rs` `shape`, honkc
`tc/tc_resource_slots.honk`), so an `i64&` into a tracked value is not
recorded as a borrow of it in honk0.

Options: (a) a borrow of any place inside `a` is a borrow of `a`: the
first program prints 9 and the second is a compile error; (b) only
borrows whose pointee holds the resource count, and the first program
prints 7 and the second is valid. Either way a case for each would pin it.
