# Whether a by-value binding of an excl element result keeps the lend live

Language §3.8 (`docs/design/language/03.8-references.md`, binding
contexts): "When variable types are inferred (`let x = r;`), fixed-size
references decay to a copy of the pointee". §9.7
(`docs/design/language/09.7-inferred-and-declared-rights.md`, Returns)
keeps the caller's excl lend of each argument the result may be rooted in
live while the result is. `honki run` reads `r` below as a copy of `b[0]`
and prints `97`; honk0 rejects it (`cannot use b: it is lent exclusively
to r`):

```honk
fn f(a: excl i64[>..]&, b: excl u8[>..]&) -> excl u8& { return excl b[0]; }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var a: i64[>..] = [1, 2];
    var b: u8[>..] = [];
    b.append("abc");
    let r = f(excl a, excl b);
    b.clear();
    b.append("zzz");
    print(f"{r}");
}
import os;
```

Likewise `-> excl i64& { return excl b.s[0]; }` for `b: excl H&`,
`struct H { s: i64[>..] }` (honki prints `5`). Bound by reference
(`let r .= f(…)`, or `let r: excl u8& = …`), honki rejects it as honk0
does (`tests/errors_tc/excl_element_result_lend.honk`).

Open: whether §3.8's decay applies to a call's excl result, ending the lend
with the call (honki), or the binding keeps it (honk0). If the decay
applies, add the program above as an ok case and list it in honk0's
baseline; else freeze the lend for a by-value binding too.
