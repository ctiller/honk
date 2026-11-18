# Whole field assignment: may the value read a flat field inside a sibling that can lead back?

Language §4.4 (`docs/design/language/04.4-assignability.md`): assigning
`t.chars`, the value "may only access sibling fields that cannot lead back
to the array (flat fields, or references whose types cannot alias the
assigned array)". It does not say whether reading `t.p.n` (an `i64`)
accesses the sibling `t.p` when `t.p` also holds a `const u8[:]`.
`honki/check/wholeassign.honk` rejects it ("t.p.n may refer to t.chars");
main's honki accepted it:

```honk
struct P { a: const u8[:], n: i64 }
struct T { p: P, chars: u8[>..] }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var t = T { p: P { a: "", n: 2 }, chars: [] };
    t.chars.push(5);
    t.chars = [t.p.n as u8];
    print(f"{t.chars[0]}");
}
import os;
```

Options: the sibling is the direct field (reject), or the path read is
(accept, as for `t.r.len` of a non-aliasing reference). Add the case once
decided.
