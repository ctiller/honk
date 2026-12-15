# honki accepts a whole assignment of a matched variable inside an in-place arm

What the spec says: `docs/design/language/08-adts-in-use.md` §8.1: a binder of a non-fixed payload "binds in place, never copying: matching a variable names that variable's storage, a borrow of it for the arm (so a whole assignment of the variable there conflicts with it, §9.6)".

What honki does: it runs this program and exits 1. The binder `p` is read after `e` is given another variant, and the read gives the old payload's `x`:

```honk
import os;
enum E { A { x: i64, zs: i64[>..] }, C { ys: i64[>..] } }
program main() -> i64 / { Stdio, Foreign } {
    var e: E.. = E.A { x: 1, zs: [2] };
    var t = 0;
    match e { A p => { e = E.C { ys: [9] }; print("in"); t = p.x; }, C => {} }
    return t;
}
```

The same holds when the payload holds an `F..` field in place of the array.

Effect on the correspondence demand (`verify/demand/correspond.honk`): honki's memory image at the `print` shows `p` as a reference into `e`, whose storage now holds `E.C`. So the image has `p` reaching a value that `p` does not read.

Question: is this program an error under §8.1 and §9.6, as the text reads? If it is accepted, what does `p` refer to after the assignment?
