# Does a whole assignment of a struct conflict with a live reference to its other fields?

```honk
struct S { n: i64, v: u8[>..] }
// in main:
var s = S { n: 7, v: [97] };
let q .= s.n;
s = S { n: 1, v: [] };
print(f"{q}");
```

honki accepts this and prints 1. honkc rejects it: "cannot assign s while q
is still used".

"A whole assignment is an excl use (§9.6)"
(`docs/design/language/04.4-assignability.md`), and at an excl use "no other
borrow whose target overlaps it (the target, an element, a field, ...) may be
live" (§9.6). `s.n` is a field of `s`, so if the use's target is the assigned
value `s`, honkc is right.

§9.6's table gives the right as: "| excl | `excl T&` | `append`, plus every
shrink of a resizable array (`pop`, `pop_n`, `clear`, `resize(n)`, and whole
assignment of a value holding one; §5.1, §5.2), exclusively |"
(`docs/design/language/09.6-borrow-rights.md`). That makes the assignment a
shrink of the array in the value. §4.4 names only "References and slices into
the cleared elements" as what "must not be live during the assignment", and
§5.1 rule 4 says exact references to sibling fields "do not refer into the
shrunk elements" (`docs/design/language/05.1-grow-only-arrays.md`). If the use's
target is the array `s.v`, honki is right.

Question (§4.4): is the excl use's target the whole value assigned or only
the resizable array in it?
