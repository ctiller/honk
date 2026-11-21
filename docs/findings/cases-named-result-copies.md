# The reference checker misses a block literal's return among a function's returned locals

`docs/design/language/07.3-returns-and-placement.md` counts a `return` in
a block literal (§7.6) as one of the function's, and checks different
locals returned from distinct branches as copies made before deferred
actions run (§6.6). `honki/check/nrvo.honk` (`returned_locals`) finds the
locals by declaration among the function body's returns and its tail;
the run copies those (`honki/run/array.honk`, `copy_returned`). A return
inside a block literal is not among them.

With `fn each<{F: fn(i64)}>(n: i64) { for i in 0..n { F(i); } }`:

```honk
fn pick(first: bool) -> i64[>..] {
    var a: i64[>..] = [1];
    var b: i64[>..] = [2];
    defer a[0] = 99;
    each(if first { 1 } else { 0 }) { x => { if x == 0 { return a; } } }
    return b;
}
```

`print(f"{pick(true)[0]} {pick(false)[0]}")` prints `99 2` with the
reference interpreter; the copy rule gives `1 2`. The same shape with
`Cell[>..]` locals (`struct Cell { id: i64, neighbors: (Cell&<u32>)[..4] }`)
is accepted, where copying either is forbidden by §3.9.

Each needs an acceptance case (an `ok` case printing `1 2`, a reject at
the block literal's `return a`) before a fix can land. Candidate fix:
count a block literal's returns of the enclosing function's locals in
`returned_locals`, by declaration, where the literal's body is checked.
