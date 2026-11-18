# A loop copying bytes out of a grow-shrink slice is a "stored reference"

`docs/design/language/05.2-grow-shrink-arrays.md` forbids storing a
reference into a grow-shrink array; it does not restrict copying element
values out through a slice bound to a local. This program must print `98 0`:

```honk
import os;
fn f(buf: u8[4]&, scratch: u8[>..<]&) {
    let base = scratch.len;
    scratch.append("ab");
    let name = scratch[base..];
    for q in name.len { buf[q] = name[q]; }
    scratch.resize(base);
}
program main() / { Stdio, Foreign } {
    var buf: u8[4] = [0; 4];
    var s: u8[>..<] = [];
    f(buf, s);
    print(f"{buf[1]} {s.len}");
}
```

The reference interpreter built from `1728c36a` rejects 6:34 with
`storing a reference into scratch, which holds a grow-shrink array`; both
compilers print `98 0`. `name[q]` is a `u8`, and the same assignment
outside the loop (`buf[0] = name[0];`) is accepted, so the check in
`honki/check/` appears to treat the loop-carried element read as a
reference. Judge stores by the stored value's type, so element values
copied from such a slice are accepted in and out of loops.
