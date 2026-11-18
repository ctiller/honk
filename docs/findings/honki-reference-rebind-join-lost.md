# honki loses a reference variable's rebinding in a nested if or a third match arm

`docs/design/language/09.2-roots-and-depth-check.md` (merged values: a
`.=` rebinding's roots join across paths) and
`docs/design/language/05.1-grow-only-arrays.md` rule 3 reject the clear in
both functions below, as honk0 does ("cannot clear q while r is still
used"). `honki run` accepts each and prints 99 through `r`:

```honk
enum E { A, B, C }
fn nested(q: excl i64[>..]&, o: i64[>..]&, c: bool) -> i64 {
    var r: i64& .= o[0];
    if c { if q.len > 1 { r .= q[0]; } }
    q.clear();
    q.push(99);
    return r;
}
fn arms(q: excl i64[>..]&, o: i64[>..]&, p: i64[>..]&, e: E) -> i64 {
    var r: i64& .= o[0];
    match e { A => { r .= q[0]; }, B => { r .= o[0]; }, C => { r .= p[0]; } }
    q.clear();
    q.push(99);
    return r;
}
```

(called with `true` and `E.A`). A single-level `if`, a two-arm `match` and
the `if`/`else if`/`else` chain are rejected. `honki/check/roots.honk`
`join_roots` keeps two roots for a reference scope and skips it when
recording the paths' second roots. Fix: keep every path's roots of a
reference variable; add both as cases under `tests/errors_tc/`.
