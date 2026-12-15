# honki orders a const for's copies by source position

Language §6.5 (`docs/design/language/06.5-for.md#6.5`): `const for`
"unrolls an AST fragment at compile time once per entry", and fragments
"expand as separate statement scopes ... before subsequent semantic checks".

This program runs under honki, printing 4:

```honk
var ys: i64[>..<] = [1, 2];
let s = ys[..];
var t = 0;
const for <N, A> in fields<Q> {   // Q has two fields
    t += with Get { fn get() { s.len } } { Get::get() };
    ys = [7];
}
```

The same two copies written out by hand are rejected: "cannot assign ys
while s ... is still used: it may refer into ys (§5.2)". The
second copy's member reads s after the first copy assigned ys.

honki's still-used judgments (`honki/check/shrinks.honk` judge_shrinks,
`honki/check/nestsum.honk` used_after) find later uses by source position
within the function's nodes. Every copy keeps its template's positions,
so no use in copy 2 is after a shrink in copy 1.

Question: under §6.5, is a use in a later copy a use after a shrink in an
earlier copy, for language §5.2's still-used rule
(`docs/design/language/05.2-grow-shrink-arrays.md`), so that this program
is rejected like its unrolled twin?
