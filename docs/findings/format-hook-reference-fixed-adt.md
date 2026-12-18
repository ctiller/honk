# Does a format hook taking `T&` get a fixed-mode value's storage or a snapshot?

`docs/design/language/03.7-strings.md` (§3.7) says both "An overload
taking `T` by reference receives the storage holding `T` (preserving
writability, §9.5)" and "fixed-mode ADT payloads render from a temporary
snapshot to avoid mutation during rendering (§3.5)". It also says "a
value of one renders through its enum's hook".

```honk
enum Shape {
    Circle { r: i64 },
    Square { s: i64 },
}
fn format(out: append u8[>..]&, v: Shape&) { v = Shape.Square { s: 5 }; out.push(65); }
program main() -> i64 / { Stdio, Foreign } {
    var c: Shape.Circle = Shape.Circle { r: 1 };
    print(f"{c}");
    print(f"{c.r}");
    return 0;
}
```

The hook takes a writable `Shape&`, and `c` is a variable of the variant
type `Shape.Circle` (§8.2). If the hook receives `c`'s storage, its store
gives `c` the variant `Square`, which `c`'s type does not allow. If it
receives a snapshot, the store is lost and `c.r` is still 1. honki
(69a620f00) accepts the program and prints `A` then `1`: it
renders from a snapshot.

No test under `tests/` renders a fixed-mode ADT value through a hook that
writes its value parameter.

Question: for a fixed-mode ADT value, does a format hook that takes `T&`
receive the storage holding the value, or a temporary snapshot of it?
