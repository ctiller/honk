# honki accepts a nested function rebinding a captured reference to its own local

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`,
Rebinding: only within the same root or to a root at the same scope
depth) and §7.5 (`docs/design/language/07.5-nested-functions.md`). With
`struct Cell { v: i64 }`, in `fn run(cells: Cell[>..]&)`:

```honk
var r .= cells[0];
fn set() { var loc = Cell { v: 1 }; r .= loc; }
set();
print(f"{r.v}");
```

`honki check` accepts, and `honki run` reports "honki: stuck" (exit 3):
`r` names `loc`, which died with `set`'s call.
`honki/check/rebind.honk` (`check_rebind`) passes a rebinding of a
captured variable to `rebind_slot` with no object, so no depth is
judged. The same program with `var r: Cell&;` is "does not define this
yet" at the `.=`.

The program needs a reject case under `tests/errors_tc/`.
