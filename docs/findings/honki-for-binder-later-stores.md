# honki loses all but the first store of a reference array at a `for` binder rebinding

Language §6.5 (a reference element binds as the reference it is) and
§9.5 read-back (`docs/design/language/09.5-writability.md`: a reference
read out of a container may point where any store into it put one) make
`got` below point into `buf` or `buf2`, so the clear of `buf2` while
`got` is used is an error (§5.1 rule 3):

```honk
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var buf: i64[>..] = [];
    buf.push(7);
    var buf2: i64[>..] = [];
    buf2.push(5);
    var other: i64[1] = [0];
    var got: i64& = other[0];
    var refs: i64&[..4] = [];
    refs.push(buf[0]);
    refs.push(buf2[0]);
    for r in refs { got .= r; }
    buf2.clear();
    buf2.push(99);
    print(f"{got}");
}
import os;
```

honki accepts it and `honki run` prints `99`; so with `refs: i64&[>..]`.
Without `refs.push(buf[0]);` honki rejects at the clear (11:5). The
binder holds both roots (`honki/check/destroot.honk` `root_ref_elem`),
but `got .= r` takes `root()` of `r` (`honki/check/roots.honk`), which
for a reference variable reads its first recorded roots and not the
further ones in its store list (`xr`).

Fix: carry every root of the reference rebound from. Needs a reject case
under `tests/`.
