# Reference fields discard a const path

`docs/design/language/09.5-writability.md` explicitly makes const transitive:
a writable reference field read through a const path becomes read-only.
Both `94350de2` and `a541c8b4` nevertheless accept this program with exit 0:

```honk
struct Box { r: i32& }
fn f(b: const Box&) { fn inner() { b.r += 1; } inner(); }
program main(args: const u8[:][:]) / {} {
    var n: i32 = 3;
    let b = Box { r: n };
    f(b);
}
```

Replacing the nested function with a direct `b.r += 1;` is also accepted
by both reference checkers. `honk0 check` accepts both forms as well.

`honki/check/places.honk`'s `read_only_path` follows an ordinary reference
field's declared constness without preserving its containing path's
constness. `honki/check/constness.honk` likewise describes const as shallow,
contradicting the prose. Preserve transitive constness for reference and
slice loads and add direct and captured rejection cases with writable-path
counterparts.
