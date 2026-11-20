# Tracked moves leave exact borrows pointing at old storage

`docs/design/language/09.8-linear-resources.md` requires a tracked move to
an in-scope destination that outlives its exact borrows to retarget those
borrows, including a borrow in a struct slot.

`tests/resources/borrow_local_move_update_ok.honk` now changes the moved
value from 7 to 9 before reading its borrow and consuming its new owner.
The expected sum is 18; all three implementations print 16, exposing a
borrow still reading the old storage. The old sum of 14 could not
observe whether the borrow moved.

The same observation occurs with a borrow in a struct slot in
`tests/resources/borrow_move_held_slot_updates_ok.honk`. The assignment
and field-assignment neighbors (`borrow_move_assignment_updates_ok.honk`
and `borrow_move_field_assignment_updates_ok.honk` in that directory)
print 16 in honki; the compilers reject their moves while borrowed.

Scalar-field borrows also need retargeting:
`tests/resources/scalar_borrow_local_move_ok.honk` and its assignment,
field, and held-slot neighbors borrow `t.value`, move `t`, and change
the destination's value to 9.
Each expects 18; honki prints 16. The adjacent
`tests/resources/scalar_borrow_consume_reject.honk` and
`tests/resources/scalar_borrow_consume_after_last_use_ok.honk` distinguish
a surviving scalar borrow from one whose last use precedes consumption.

Retarget the reference interpreter's stored references when resource
storage moves (`honki/run/linear.honk`, `honki/run/stmt.honk`). Preserve
the checker restrictions on destinations that die before a borrow and on
inexact borrows; all four accepted forms must make later destination
mutations visible through the known exact slots.
