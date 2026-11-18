# honki binds a read of a self-relative element by reference, not by copy

Language §3.9 (`docs/design/language/03.9-relative-references.md`):
indexing relative storage yields a plain `T&`; §3.8
(`docs/design/language/03.8-references.md`, binding contexts): with an
inferred type (`let x = r;`) a fixed-size reference decays to a copy of the
pointee. `honki run` prints `99` here, reading v as a reference; honk0
prints `2`:

```honk
struct Box { vals: i64[6], idx: (i64&<u16>)[..8] }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var b = Box { vals: [5, 2, 4, 0, 3, 1], idx: [] };
    b.idx.push(b.vals[1]);
    let v = b.idx[0];
    b.vals[1] = 99;
    print(f"{v}");
}
import os;
```

honki decays a call's reference result the same way (`let r = f(...)`,
`docs/findings/honki-excl-element-result-lend.md`). Binding it as a copy
in the checker alone is not enough: `honki run` then prints `4`, the
element's offset read as the value (the interpreter's read of a relative
element). Fix: decay the read as §3.8 says in both the checker and the
interpreter; add the program above with `2` under `tests/lifetimes/`.
