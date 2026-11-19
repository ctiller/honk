# No case covers a tracked move by assignment carrying its borrows

`docs/design/language/09.8-linear-resources.md` (§9.8): "When a tracked
value moves to an in-scope local destination (`let u = a;`, `u = a;`,
`pair.first = a;`) whose root outlives its live borrows (§9.2) and every
live borrow of the source is in a statically known exact slot (`r`,
`view.r`), the move updates those borrows to target the destination".

`tests/resources/borrow_local_move_update_ok.honk` covers only the `let`
form, and `tests/resources/move_into_shorter_scope_reject.honk` and
`move_into_shorter_scope_read_reject.honk` the destination that does not
outlive the borrow. honk0 (`typecheck/resources/bindings.rs`,
`local_move_follows`) and honkc (`tc_resource_slots.honk`) carry exact
borrows across `let u = t;` only; `u = t;` and `pair.first = t;` with `r`
still read afterwards are rejected ("cannot move tracked value t while
borrowed"), against the quoted text. Nor does any case cover a borrow held
in a struct slot (`view.r`) following the move.

Needed: ok cases for `u = t;` and `pair.first = t;` with an exact borrow
read after the move, and one with the borrow in `view.r`.
