# Is a resizable array a loop traverses by value live when it holds references?

`docs/design/language/05.1-grow-only-arrays.md` (§5.1, emptied holders
and liveness): "An enclosing `for` loop's traversed slice, its element
under `for &x`, and any reference/slice on its access path remain live
across the loop body; a resizable array traversed by value does not".
Rule 4 of the same section: "No live value may hold a reference into the
array's elements (a struct with reference fields, an array of slices,
...)", and a variable "in an enclosing loop" is live.

```honk
struct H { r: i64& }
fn wrap(a: i64[>..]&) -> H[>..] { [H { r: a[2] }, H { r: a[2] }] }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var arr: i64[>..] = [1, 2, 3];
    for h in wrap(arr) { print(f"{h.r}"); arr.pop(); arr.push(99); }
}
import os;
```

The second iteration copies an element whose reference names the slot
the first iteration's pop freed and its push reused. honki rejects it at
the pop (5:43), as it rejects `let w = wrap(arr); for h in w { ... }`
(at the pop, naming `w`).

Candidate readings, not picked:

* the exemption covers only the array's own storage (its elements never
  move), so an array of holders traversed by value is still a live
  holder: both forms rejected;
* the exemption covers the traversed array whole, the binder carrying
  what each iteration reads: both forms accepted, and the later
  iteration reads freed storage;
* the exemption applies to arrays whose elements hold no references or
  slices only.

`tests/errors_tc/shrink_temporary_for_copy.honk` ("The loop holds
nothing of a resizable result ... the binding is what refers into arr")
takes the second reading.
